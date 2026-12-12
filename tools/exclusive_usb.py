"""Select a working HCI command recipient on the exclusive USB function."""
# SPDX-License-Identifier: MIT
import asyncio
import struct
import time

import usb1


class CommandReply:
    def __init__(self, opcode):
        self.opcode = opcode
        self.reply = asyncio.get_running_loop().create_future()

    def on_packet(self, packet):
        if (not self.reply.done() and len(packet) >= 7 and packet[:2] == b"\x04\x0e"
                and packet[2] == len(packet) - 3 and int.from_bytes(packet[4:6], "little") == self.opcode):
            self.reply.set_result(packet[6:])


async def read_controller(transport):
    # Distinct standard read opcodes distinguish a late response to the first
    # request from a successful second route. No bond or peer traffic here.
    for recipient, opcode, reply_size in ((0x21, 0x1001, 9), (0x20, 0x1002, 65)):
        probe = CommandReply(opcode)
        transport.source.set_packet_sink(probe)
        try:
            command = struct.pack("<HB", opcode, 0)
            count = await asyncio.to_thread(transport.device.controlWrite, recipient, 0, 0, 0, command, 1200)
            print(f"USB 0x{recipient:02x} accepted {count}/3 bytes for HCI 0x{opcode:04x}.", flush=True)
            if count != 3:
                continue
            reply = await asyncio.wait_for(probe.reply, 1.5)
            print(f"HCI 0x{opcode:04x} returned status 0x{reply[0]:02x}, {len(reply)} bytes.", flush=True)
            if reply[0] == 0 and len(reply) == reply_size:
                return recipient
        except (usb1.USBError, TimeoutError) as exc:
            print(f"HCI 0x{opcode:04x} on USB 0x{recipient:02x}: {type(exc).__name__} {exc}", flush=True)
    return None


async def ready_controller(transport, cold=False):
    """After switching away from BTHUSB, the controller can report WMT 0400."""
    start = time.perf_counter()
    checked = False
    if cold:
        # Check exact silicon and firmware first. Enable only on a confirmed
        # off status. Do not wait out two HCI reads on an idle function.
        try:
            await asyncio.to_thread(start_mediatek, transport.device)
            checked = True
        except (usb1.USBError, TimeoutError) as exc:
            print(f"Power status unavailable ({type(exc).__name__}). Checking HCI.", flush=True)
    recipient = await read_controller(transport)
    if recipient is None and not checked:
        await asyncio.to_thread(start_mediatek, transport.device)
        recipient = await read_controller(transport)
    if recipient is None:
        raise RuntimeError("No valid HCI reply from the MT7922 after power check")
    print(f"Controller ready in {(time.perf_counter()-start)*1000:.0f} ms.", flush=True)
    return recipient


def start_mediatek(device):
    # These are the fixed USB chip-ID and firmware-version reads used during
    # Linux btmtk USB setup. Return only identity/status, never register access.
    def read_identity(address):
        value = device.controlRead(0xc0, 0x63, address >> 16, address & 0xffff, 4, 1000)
        if len(value) != 4:
            raise RuntimeError("Short MediaTek identity reply")
        return int.from_bytes(value, "little")

    chip = read_identity(0x70010200)
    revision = read_identity(0x80021004)
    print(f"MediaTek silicon ID 0x{chip:08x}, firmware revision register 0x{revision:08x}.", flush=True)
    if (chip, revision) != (0x7922, 0x8a00):
        raise RuntimeError("Controller identity differs from the supported MT7922 revision")

    def function(enable=False):
        # MediaTek WMT function control. Flag 4/data 0 queries status, flag
        # 0/data 1 enables Bluetooth. No patch download, reset or register write.
        command = bytes.fromhex("6f fc 06 01 06 02 00") + (b"\x00\x01" if enable else b"\x04\x00")
        if device.controlWrite(0x20, 0, 0, 0, command, 1000) != len(command):
            raise RuntimeError("MediaTek function command was not accepted")
        for _ in range(10):
            time.sleep(0.03)
            result = bytes(device.controlRead(0xc0, 1, 48, 0, 64, 400))
            if not result:
                continue
            if (len(result) in (7, 9) and result[:1] == b"\xe4" and result[1] == len(result)-2
                    and result[2:4] == b"\x02\x06" and int.from_bytes(result[4:6], "little") == len(result)-6
                    and result[6] == 0):
                print(f"MediaTek function {'enable reply' if enable else 'status'}: {result[6:].hex()}.", flush=True)
                return int.from_bytes(result[7:], "big") if len(result) == 9 else None
            raise RuntimeError(f"Unexpected MediaTek function reply ({len(result)} bytes)")
        raise TimeoutError("No MediaTek function reply")

    state = function()
    if state == 0x0404:
        return
    if state == 0x0400:
        print("Enabling the MT7922 Bluetooth function for this session.", flush=True)
        function(enable=True)
    elif state != 0x0420:
        raise RuntimeError(f"Unknown MediaTek initial function state {state!r}")
    for _ in range(8):
        time.sleep(0.1)
        state = function()
        if state == 0x0404:
            return
        if state not in (0x0400, 0x0420):
            break
    raise RuntimeError(f"MediaTek did not confirm the Bluetooth function is on (state {state!r})")


class CommandRoute:
    def __init__(self, transport, recipient):
        self.transport = transport
        self.recipient = recipient
        self.last_opcode = None
        self.metadata = transport.source.metadata

    def on_packet(self, packet):
        if packet[0] != 1:
            self.transport.sink.on_packet(packet)
            return
        self.last_opcode = int.from_bytes(packet[1:3], "little")
        if self.recipient == 0x20:
            self.transport.sink.on_packet(packet)
            return
        # One command at a time under Bumble's HCI command-credit serialization.
        # USB events and ACL submissions continue via Bumble's native event thread.
        n = self.transport.device.controlWrite(0x21, 0, 0, 0, packet[1:], 800)
        if n != len(packet)-1:
            raise OSError("Short USB HCI command transfer")
