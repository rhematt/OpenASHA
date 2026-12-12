"""Connect enrolled ASHA pairs using the exclusive Bluetooth controller."""
# SPDX-License-Identifier: MIT
import asyncio
from collections import Counter
from contextlib import AsyncExitStack, asynccontextmanager, suppress
import os
from pathlib import Path

from bumble import att, core, device, hci, l2cap, pairing, smp
from exclusive_bond import AidBond
from exclusive_stream import Ear
from bumble.profiles.asha import AshaServiceProxy
from bumble.transport import open_transport

ROOT = Path(__file__).resolve().parents[1]
TRANSPORT = "usb:0489:e0f5"  # Omit +sco so Bumble claims only the HCI/ACL interface.


class SavedScanner:
    """Watch both saved identities, including advertisements with no name or ASHA data."""
    def __init__(self, left, right=None, *, background=False):
        self.background = background
        self.bonds = {"left": left}
        if right is not None:
            left.check_partner(right)
            self.bonds["right"] = right
        self.recent = {}
        self.started = asyncio.get_running_loop().time()

    async def find(self, central, side, *, retry=False):
        loop = asyncio.get_running_loop()
        # The radio initiates one connection at a time. Use a right advertisement
        # captured while finding left only if it is still fresh in this session.
        prior = self.recent.pop(side, None)
        if not retry and prior and loop.time() - prior[1] <= 5:
            return prior[0]
        seen = asyncio.Event()
        reports = Counter()
        matched = {}
        announced = set()

        def report(ad):
            reports["all"] += 1
            if not ad.is_connectable:
                return
            reports["connectable"] += 1
            # Check each distinct address once per scan, including private addresses.
            if ad.address not in matched:
                hits = [ear for ear, bond in self.bonds.items() if bond.matches(ad.address)]
                matched[ad.address] = hits[0] if len(hits) == 1 else None
            ear = matched[ad.address]
            if not ear:
                return
            self.recent[ear] = (ad.address, loop.time())
            if ear not in announced:
                announced.add(ear)
                print(f"Found saved {ear} aid after {loop.time() - self.started:.1f} s.", flush=True)
            if side == ear:
                seen.set()

        def hint():
            print(f"Still looking for the {side} aid. Leave both aids on. If a phone or tablet "
                  "is using them, disconnect it temporarily without forgetting the aids.", flush=True)

        print("Looking for your saved aids. Keep wearing them.", flush=True)
        central.on("advertisement", report)
        try:
            await central.start_scanning(active=False, scan_interval=60, scan_window=15 if self.background else 60,
                                         scanning_phys=[hci.Phy.LE_1M])
            reminder = loop.call_later(7, hint)
            try:
                budget = min(10 if retry else 30, 48 - (loop.time() - self.started))
                await asyncio.wait_for(seen.wait(), max(0, budget))
            except TimeoutError as exc:
                print(f"Scan saw {reports['all']} reports, {reports['connectable']} connectable.", flush=True)
                raise TimeoutError(f"No connectable advertisement from the saved {side} aid. "
                                   "Both saved pairings are unchanged.") from exc
            finally:
                reminder.cancel()
                await asyncio.wait_for(central.stop_scanning(), 3)
        finally:
            central.remove_listener("advertisement", report)
        return self.recent.pop(side)[0]


class HostSession(smp.Session):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        # Core 6.0 Vol 3 H 3.5.1. Bumble implements h7 but defaults CT2 to zero.
        # The host never requests BR/EDR link key derivation.
        self.ct2 = True

    def on_smp_pairing_request_command(self, command):
        # OpenASHA is always the LE central. Only the selected local pairing path
        # may initiate SMP. An incoming request must never replace a saved key.
        self.send_pairing_failed(smp.ErrorCode.PAIRING_NOT_SUPPORTED)


def make_central(source, sink, *, bonding=False, bond=None):
    # Keep the same private address for this entire session, including a rescan.
    config = device.DeviceConfiguration(name="OpenASHA",
                                        address=bond.local if bond else hci.Address.generate_static_address(),
                                        irk=bond.irk if bond else os.urandom(16), classic_enabled=False,
                                        le_privacy_enabled=True, le_rpa_timeout=0)
    host = device.Device.from_config_with_hci(config, source, sink)
    host.smp_session_proxy = HostSession
    distribution = (pairing.PairingDelegate.DEFAULT_KEY_DISTRIBUTION if bonding
                    else pairing.PairingDelegate.KeyDistribution(0))
    host.pairing_config_factory = lambda _: pairing.PairingConfig(
        sc=True, mitm=False, bonding=bonding, identity_address_type=pairing.PairingConfig.AddressType.RANDOM,
        delegate=pairing.PairingDelegate(local_initiator_key_distribution=distribution,
                                         local_responder_key_distribution=distribution))
    return host


class UnverifiedCandidate(RuntimeError):
    pass


class ChannelBusy(RuntimeError):
    """A verified peer refused a channel because it has no free resources."""


class EarlyDisconnect(ConnectionError):
    """The link ended before the player initiated pairing or service discovery."""


async def get_properties(conn, set_id, *, right=False, allow_locked=False):
    side = "right" if right else "left"
    profile = await device.Peer(conn).discover_service_and_create_proxy(AshaServiceProxy)
    if profile is None:
        raise UnverifiedCandidate("The selected device did not expose ASHA")
    try:
        props = await profile.read_only_properties_characteristic.read_value()
    except att.ATT_Error as exc:
        if not allow_locked or exc.error_code not in (att.ErrorCode.INSUFFICIENT_AUTHENTICATION,
                                                       att.ErrorCode.INSUFFICIENT_ENCRYPTION):
            raise
        print("ASHA service found. The aid requires link security to read the side.", flush=True)
        return profile, None
    if (len(props) != 17 or props[0] != 1 or props[1] & 3 != (3 if right else 2) or not any(props[2:10]) or (props[6:10] != set_id if len(set_id) == 4 else props[2:10] != set_id)
            or not props[10] & 1 or not props[15] & 2):
        raise UnverifiedCandidate(f"The peer did not identify as the selected {side} binaural G.722 ASHA aid")
    return profile, props


@asynccontextmanager
async def open_ear(central, address, set_id, *, save_to=None, bond=None, partner=None,
                   left=None, link_up=None, pending_left=None):
    right = partner is not None
    side = "right" if right else "left"
    if bond is not None and save_to is not None:
        raise ValueError("Cannot replace an existing pairing")
    if save_to is not None and save_to.exists():
        raise FileExistsError("A pairing already exists. Reconnect instead.")
    if pending_left is not None and (not right or bond is None or left is not None):
        raise ValueError("Overlapping setup requires an existing right bond")
    if right and ((left is None and pending_left is None) or partner.matches(address) or (bond is None and save_to is None)):
        raise UnverifiedCandidate("Missing a distinct right aid or right pairing approval")
    prefs = device.ConnectionParametersPreferences(connection_interval_min=20, connection_interval_max=20,
                                                   max_latency=0, min_ce_length=5, max_ce_length=5)
    print(f"Connecting to the selected {side} aid over Bluetooth LE.", flush=True)
    try:
        conn = await central.connect(address, connection_parameters_preferences={hci.Phy.LE_1M: prefs},
                                     own_address_type=hci.OwnAddressType.RANDOM, timeout=12)
    except (core.TimeoutError, TimeoutError, core.ConnectionError) as exc:
        if bond is not None:
            raise EarlyDisconnect(f"Could not establish the saved {side} link ({type(exc).__name__})") from exc
        raise UnverifiedCandidate(f"LE connection failed: {type(exc).__name__}") from exc
    except Exception as exc:
        raise UnverifiedCandidate(f"LE connection failed: {type(exc).__name__} {exc}") from exc
    lost = []
    ear = None
    def disconnected(reason):
        if ear is not None:
            ear.disconnected = True
            ear.disconnect_reason = int(reason)
            ear.disconnected_at = asyncio.get_running_loop().time()
        lost.append(int(reason))
        print(f"{side.capitalize()} LE link closed, controller reason 0x{int(reason):02x}.", flush=True)

    conn.on(conn.EVENT_DISCONNECTION, disconnected)
    conn.on(conn.EVENT_SECURITY_REQUEST, lambda flags: print(f"Aid requested security (flags 0x{int(flags):02x}).", flush=True))
    print(f"LE connection established at {conn.parameters.connection_interval:g} ms.", flush=True)
    stage = "initial link observation"
    try:
        if conn.peer_address != address or conn.role != hci.Role.CENTRAL:
            raise RuntimeError("Bluetooth peer identity changed")
        if link_up is not None:
            link_up.set()
        # The first physical disconnect coincided with the host queuing SMP at
        # 32 ms. Leave several connection events free of player requests.
        # A reconnect restores an existing key. No SMP pairing is requested.
        settle = .08 if bond is not None and (link_up is not None or pending_left is not None) else .35
        await asyncio.sleep(settle)
        if lost or central.connections.get(conn.handle) is not conn:
            raise EarlyDisconnect("LE link closed before the player requested pairing or discovery")
        print(f"Link stayed open for {settle*1000:.0f} ms before the first player request.", flush=True)
        if save_to is not None:
            stage = "ASHA identity check before bonding"
            async with asyncio.timeout(8):
                _, identity = await get_properties(conn, set_id, right=right, allow_locked=True)
            if identity is not None:
                print(f"Full {side}-ear identity matched before bonding.", flush=True)
        if bond is not None:
            if not bond.matches(conn.peer_address):
                raise UnverifiedCandidate("Saved OpenASHA identity mismatch")
            stage = "encryption with the saved OpenASHA pairing"
            print("Restoring encryption using the saved OpenASHA pairing.", flush=True)
            # The scanner has already resolved the live address. Index the in-memory
            # key by the current connection address for Bumble's encrypt() lookup.
            await central.keystore.update(str(conn.peer_address), bond.keys)
            async with asyncio.timeout(10):
                await conn.encrypt()
        else:
            if right:
                left.check_link()
                if central.connections.get(left.conn.handle) is not left.conn:
                    raise ConnectionError("Left aid disconnected before right pairing")
            stage = "OpenASHA bonding" if save_to is not None else "session-only pairing"
            print(f"Requesting {stage}.", flush=True)
            async with asyncio.timeout(30):
                await conn.pair()
        if not conn.is_encrypted:
            raise RuntimeError(f"The {side} link is not encrypted")
        print("Encrypted LE link established.", flush=True)
        stage = "encrypted ASHA service discovery"
        async with asyncio.timeout(10):
            profile, props = await get_properties(conn, set_id, right=right)
            if save_to is not None:
                if len(set_id) == 4:
                    set_id = props[2:10]
                session = central.smp_manager.sessions.get(conn.handle)
                if session is None or not session.bonding:
                    raise RuntimeError("The aid did not agree to store a bond")
                peer_keys = await central.keystore.get(str(conn.peer_address))
                if peer_keys is None:
                    raise RuntimeError("OpenASHA did not receive pairing keys")
                saved = AidBond(central.static_address, central.irk, conn.peer_address, peer_keys)
                if partner is not None:
                    partner.check_partner(saved)
                saved.save(set_id, save_to, right=right)
                print(f"Verified the {side} aid and saved the Windows-protected OpenASHA bond.", flush=True)
            raw = await profile.psm_characteristic.read_value()
            if len(raw) != 2 or not 0x80 <= (psm := int.from_bytes(raw, "little")) <= 0xff:
                raise RuntimeError("Invalid ASHA audio port")
            print(f"{side.capitalize()} properties verified. Opening LE credit-based channel on 0x{psm:04x}.", flush=True)
            stage = "ASHA channel open"
            try:
                channel = await conn.create_l2cap_channel(l2cap.LeCreditBasedChannelSpec(
                    psm=psm, mtu=167, mps=167, max_credits=8))
            except l2cap.L2capError as exc:
                if exc.error_code == 4:
                    raise ChannelBusy(f"{side.capitalize()} aid has no free audio channel (0x04).") from exc
                raise
        try:
            if channel.peer_mtu < 167 or channel.peer_mps < 167:
                raise RuntimeError("Peer channel parameters are below the ASHA minimum")
            print(f"{side.capitalize()} channel accepted. Peer MTU {channel.peer_mtu}, MPS {channel.peer_mps}, "
                  f"credits {channel.credits}.", flush=True)
            if channel.credits < 8:
                raise RuntimeError("The aid granted fewer than eight initial ASHA credits")
            if pending_left is not None:
                left = await asyncio.shield(pending_left)
            stage = "audio link parameter update"
            async with asyncio.timeout(6):
                if left is not None:
                    left.check_link()
                    await left.other_changed(1)
                await prepare_audio_link(conn)
            stage = None
            ear = Ear(side, conn, channel, profile, int.from_bytes(props[11:13], "little"))
            yield ear
        finally:
            if not lost and channel.state == channel.State.CONNECTED:
                with suppress(Exception):
                    await asyncio.wait_for(channel.disconnect(), 2)
    except asyncio.CancelledError as exc:
        if not lost or stage is None:
            raise
        raise ConnectionError(f"Link ended during {stage}, controller reason 0x{lost[-1]:02x}") from exc
    except TimeoutError as exc:
        if stage is None:
            raise
        raise TimeoutError(f"Timed out during {side} {stage}") from exc
    finally:
        if not lost and central.connections.get(conn.handle) is conn:
            with suppress(Exception):
                await asyncio.wait_for(conn.disconnect(), 3)


async def prepare_audio_link(conn):
    # 160 G.722 bytes + sequence + SDU length + L2CAP header.
    if conn.data_length.max_tx_octets < 167:
        changed = asyncio.Event()
        conn.on(conn.EVENT_CONNECTION_DATA_LENGTH_CHANGE, changed.set)
        try:
            await conn.set_data_length(167, 2120)
            if conn.data_length.max_tx_octets < 167:
                await asyncio.wait_for(changed.wait(), 2)
        finally:
            conn.remove_listener(conn.EVENT_CONNECTION_DATA_LENGTH_CHANGE, changed.set)
    if conn.data_length.max_tx_octets < 167:
        raise RuntimeError(f"LE transmit length is only {conn.data_length.max_tx_octets} bytes")
    # Bumble waits for LE Connection Update Complete before returning.
    await conn.update_parameters(20, 20, 0, conn.parameters.supervision_timeout,
                                 min_ce_length=5, max_ce_length=5)
    if conn.parameters.connection_interval != 20 or not conn.is_encrypted:
        raise RuntimeError("The encrypted 20 ms audio link was not established")
    print(f"Audio link updated. 20 ms, transmit length {conn.data_length.max_tx_octets} bytes.", flush=True)


async def connect_saved(stack, central, set_id, bond, *, scanner, partner=None, left=None):
    side = "right" if partner else "left"
    for attempt in range(2):
        address = await scanner.find(central, side, retry=bool(attempt))
        if not bond.matches(address):
            raise UnverifiedCandidate(f"Live address does not match the saved {side} identity")
        if left is not None:
            left.check_link()
            if address == left.conn.peer_address:
                raise UnverifiedCandidate("The selected address belongs to the active aid")
        try:
            return await stack.enter_async_context(open_ear(
                central, address, set_id, bond=bond, partner=partner, left=left))
        except EarlyDisconnect:
            if attempt:
                raise
            print(f"{side.capitalize()} disconnected during setup. Retrying after three seconds.", flush=True)
            await asyncio.sleep(3)


async def reconnect_together(central, scanner, slots, set_id, bonds):
    """One LE initiation at a time, with independent encryption and GATT work."""
    up = asyncio.Event()
    async def connect(index, pending=None):
        if pending is not None:
            await up.wait()
        side = ("left", "right")[index]
        address = await scanner.find(central, side)
        if not bonds[index].matches(address) or bonds[1-index].matches(address):
            raise UnverifiedCandidate("Ambiguous saved aid identity")
        return await slots[index].enter_async_context(open_ear(
            central, address, set_id, bond=bonds[index], partner=bonds[0] if index else None,
            link_up=up if not index else None, pending_left=pending))

    # No shared pairing trace for overlapping encrypted reconnects. Initial
    # enrollment uses the sequential path.
    first = asyncio.create_task(connect(0))
    second = asyncio.create_task(connect(1, first))
    try:
        return await asyncio.gather(first, second)
    finally:
        for task in (first, second):
            if not task.done():
                task.cancel()
        await asyncio.gather(first, second, return_exceptions=True)


async def hardware(selected, listen, *, fast=False):
    set_id, left_bond, right_bond = selected
    left_bond.check_partner(right_bond)
    async with radio_host(bond=left_bond, cold=fast) as central:
        scanner = SavedScanner(left_bond, right_bond)
        async with AsyncExitStack() as first:
            left = None
            try:
                async with AsyncExitStack() as second:
                    if fast:
                        left, right = await reconnect_together(
                            central, scanner, (first, second), set_id, (left_bond, right_bond))
                    else:
                        left = await connect_saved(first, central, set_id, left_bond, scanner=scanner)
                        right = await connect_saved(second, central, set_id, right_bond, scanner=scanner,
                                                    partner=left_bond, left=left)
                    await left.other_changed(2)
                    slots = (first, second)
                    bonds = (left_bond, right_bond)

                    async def rejoin(index, survivor):
                        nonlocal left
                        survivor.check_link()
                        slot = slots[index]
                        await slot.aclose()
                        try:
                            replacement = await connect_saved(
                                slot, central, set_id, bonds[index],
                                partner=left_bond if index == 1 else None, left=survivor,
                                scanner=SavedScanner(left_bond, right_bond, background=True))
                            survivor.check_link()
                            await survivor.other_changed(2)
                            if index == 0:
                                left = replacement
                            return replacement
                        except BaseException:
                            await slot.aclose()
                            with suppress(Exception):
                                survivor.check_link()
                                await survivor.other_changed(0)
                            raise

                    await listen(left, right, rejoin)
            finally:
                if left is not None:
                    with suppress(Exception):
                        left.check_link()
                        await left.other_changed(0)


@asynccontextmanager
async def radio_host(*, bonding=False, bond=None, cold=False):
    from exclusive_usb import CommandRoute, ready_controller
    print("Opening the radio's HCI/ACL USB interface.", flush=True)
    async with await open_transport(TRANSPORT) as transport:
        layout = (transport.acl_interface.getNumber(), transport.source.interrupt_in.getAddress(),
                  transport.source.bulk_in.getAddress(), transport.sink.bulk_out.getAddress())
        print(f"Claimed USB interface and endpoints: {layout}.", flush=True)
        if layout != (0, 0x81, 0x82, 2):
            raise RuntimeError("USB function does not match the supported radio layout")
        recipient = await ready_controller(transport, cold)
        route = CommandRoute(transport, recipient)
        central = make_central(transport.source, route, bonding=bonding, bond=bond)
        try:
            async with asyncio.timeout(12):
                await central.power_on()
        except TimeoutError as exc:
            raise TimeoutError(f"Radio initialization timed out, last HCI opcode {route.last_opcode!r}") from exc
        try:
            yield central
        finally:
            with suppress(Exception):
                await asyncio.wait_for(central.power_off(), 3)
