"""ASHA connection membership and optional Bluetooth Battery Service."""
# SPDX-License-Identifier: MIT
import asyncio
from contextlib import suppress

from bumble import core, device, gatt
from bumble.profiles.battery_service import BatteryServiceProxy


class PairReleased(RuntimeError):
    """Both aids ended their links together. The new route is unknown."""


def connected(ear):
    if ear is None:
        return False
    try:
        ear.check_link()
        return True
    except ConnectionError:
        return False


# These UUIDs were seen in an Oticon Real ASHA service inventory. Pico-ASHA's
# asha_uuid.hpp and guide identify the second as a level in tenths.
MFI_SERVICE = core.UUID("7d74f4bd-c74a-4431-862c-cce884371592")
MFI_BATTERY = core.UUID("24e1dff3-ae90-41bf-bfbd-2cf8df42bf87")


async def battery(ear, report):
    """Read only battery data from the verified peer. Audio never requires it."""
    def update(value):
        if connected(ear):
            report(ear.side, str(value) if type(value) is int and 0 <= value <= 100 else "unknown")

    def tenths(raw):
        if isinstance(raw, bytes) and len(raw) == 1 and raw[0] <= 10:
            print(f"{ear.side} MFi battery {raw[0]}/10.", flush=True)
            update(raw[0] * 10)
        else:
            print(f"{ear.side} unrecognised MFi battery format.", flush=True)
            update(None)

    ear.check_link()
    peer = device.Peer(ear.conn)
    try:
        async with asyncio.timeout(4):
            service = await peer.discover_service_and_create_proxy(BatteryServiceProxy)
            if service is not None:
                level, receive = service.battery_level, update
            else:
                # Restrict the lookup to Apple's hearing-aid service and one
                # characteristic. Do not read serials, settings or controls.
                services = await peer.discover_service(MFI_SERVICE)
                matches = await services[0].discover_characteristics([MFI_BATTERY]) if len(services) == 1 else []
                if len(matches) != 1 or not matches[0].properties & gatt.Characteristic.Properties.READ:
                    print(f"{ear.side} has no readable battery field.", flush=True)
                    update(None)
                    return
                level, receive = matches[0], tenths
            ear.check_link()
            receive(await level.read_value())
    except Exception as exc:
        print(f"{ear.side} battery discovery failed: {type(exc).__name__} {exc}", flush=True)
        update(None)
        return

    # A notification subscription only changes this link's descriptor.
    # Preserve a good reading when notifications are unavailable.
    if level.properties & gatt.Characteristic.Properties.NOTIFY:
        try:
            async with asyncio.timeout(2):
                await level.subscribe(receive)
            return
        except Exception as exc:
            print(f"{ear.side} battery notifications unavailable: {type(exc).__name__}.", flush=True)
    while True:
        await asyncio.sleep(300)
        if not connected(ear):
            return
        try:
            async with asyncio.timeout(2):
                receive(await level.read_value())
        except Exception as exc:
            print(f"{ear.side} battery refresh failed: {type(exc).__name__}.", flush=True)
            update(None)


async def telemetry(ear, ui):
    # Optional metadata only. Never request serial numbers or write clinical values.
    await asyncio.sleep(3)
    with suppress(Exception):
        peer = device.Peer(ear.conn)
        async with asyncio.timeout(4):
            for uuid, label in [(0x2A29, "Maker"), (0x2A24, "Model"), (0x2A26, "Firmware")]:
                ear.check_link()
                values = await peer.read_characteristics_by_uuid(core.UUID.from_16_bits(uuid))
                if len(values) == 1:
                    value = "".join(c for c in values[0].decode("utf-8", "replace") if c.isprintable())[:32]
                    ui(f"DETAIL {ear.side} {label} {value}")
            for uuid,label in [(0x1850,"PACS"),(0x184E,"ASCS"),(0x1854,"HAS")]:
                if await peer.discover_service(core.UUID.from_16_bits(uuid)):
                    ui(f"DETAIL {ear.side} {label} advertised")
    while connected(ear):
        with suppress(Exception):
            async with asyncio.timeout(1):
                rssi = await ear.conn.get_rssi()
                if -127 <= rssi <= 20:
                    ui(f"SIGNAL {ear.side} {rssi}")
        await asyncio.sleep(12)


class LivePair:
    """Keep streaming on the surviving side while reconnecting only the lost peer."""
    def __init__(self, left, right, rejoin, ui, report):
        self.ears = [left, right]
        self.last_links = [left, right]
        self.rejoin = rejoin
        self.ui, self.report = ui, report
        self.recovery = None
        self.monitors = [None, None]
        self.stats = [None, None]
        self.revision = 0

    async def prepare(self, index, ear):
        ear.check_link()
        await asyncio.wait_for(ear.status.subscribe(ear.notified), 4)
        ear.check_link()
        print(f"{ear.side} reported ASHA render delay {ear.render_delay} ms.", flush=True)
        self.report(ear.side, "reading")
        self.monitors[index] = asyncio.create_task(battery(ear, self.report))
        self.ui(f"DETAIL {ear.side} Delay {ear.render_delay} ms")
        self.stats[index] = asyncio.create_task(telemetry(ear, self.ui))

    async def open(self):
        results = await asyncio.gather(*(self.prepare(i, ear) for i, ear in enumerate(self.ears)),
                                       return_exceptions=True)
        for result in results:
            if isinstance(result, BaseException):
                raise result

    async def restore(self, index, survivor):
        await survivor.other_changed(0)
        # The Oticons can close one side a few frames before the other.
        # Continue mono immediately, but give the pair time to finish leaving.
        if getattr(self.last_links[index], "disconnect_reason", None) == 0x13:
            await asyncio.sleep(.5)
        while True:
            survivor.check_link()
            try:
                new = await self.rejoin(index, survivor)
                await self.prepare(index, new)
                return index, new
            except (TimeoutError, ConnectionError) as exc:
                print(f"Waiting for saved partner: {exc}", flush=True)
                survivor.check_link()
                await asyncio.sleep(2)

    def check_release(self):
        if not all(getattr(ear, "disconnect_reason", None) == 0x13 for ear in self.last_links):
            return
        a, b = (ear.disconnected_at for ear in self.last_links)
        # A policy for this app, not an ASHA or MFi ownership signal.
        if a is not None and b is not None and abs(a-b) <= 2.0:
            raise PairReleased("Both aids ended their PC links (0x13).")

    def poll(self):
        if self.recovery is not None and self.recovery.done():
            task, self.recovery = self.recovery, None
            try:
                index, new = task.result()
            except (ConnectionError, TimeoutError):
                self.check_release()
                raise
            self.ears[index] = new
            self.last_links[index] = new
            self.revision += 1
            self.ui("Both aids reconnected. Synchronising audio.")
        live = [ear for ear in self.ears if connected(ear)]
        if not live:
            self.check_release()
            raise ConnectionError("Both hearing aid links closed")
        if len(live) == 1 and self.recovery is None:
            index = 1 if self.ears[0] is live[0] else 0
            missing = self.ears[index]
            self.ears[index] = None
            if self.monitors[index]:
                self.monitors[index].cancel()
            if self.stats[index]:
                self.stats[index].cancel()
            self.report(missing.side, "offline")
            self.ui(f"{live[0].side.capitalize()} aid only. Reconnecting {missing.side}...")
            self.recovery = asyncio.create_task(self.restore(index, live[0]))
        return self.ears

    async def close(self):
        tasks = [task for task in [self.recovery, *self.monitors, *self.stats] if task is not None]
        for task in tasks:
            task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)
        async def unsubscribe(ear):
            if connected(ear):
                with suppress(Exception):
                    await asyncio.wait_for(ear.status.unsubscribe(ear.notified), 1)
        await asyncio.gather(*(unsubscribe(ear) for ear in self.ears))
