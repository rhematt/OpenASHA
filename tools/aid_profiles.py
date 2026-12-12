"""Explicit enrollment for discoverable binaural ASHA sets. No name-based pairing."""
# SPDX-License-Identifier: MIT
import asyncio
from contextlib import AsyncExitStack
from dataclasses import dataclass
import json
from pathlib import Path
import re

from bumble import core, hci
from exclusive_bond import AidBond, BOND_FILE, RIGHT_FILE, crypt, check_storage, load_pair
from exclusive_playback import open_ear, radio_host

PAIRS = BOND_FILE.parent / "pairs"


def protected_id(path):
    record = json.loads(crypt(path.read_bytes(), protect=False))
    value = bytes.fromhex(record["left_set"])
    if len(value) != 8 or not any(value):
        raise ValueError("Invalid protected set ID")
    return value


def pair_files(key):
    if key == "default":
        return BOND_FILE, RIGHT_FILE
    if not re.fullmatch("[0-9a-f]{8}", key):
        raise ValueError("Invalid profile")
    path = PAIRS / key
    return path / "left.dpapi", path / "right.dpapi"


def selected_pair(key="default"):
    left, right = pair_files(key)
    identity = protected_id(left)
    return (identity, *load_pair(identity, new_right=False, left_path=left, right_path=right))


def clean_name(name):
    return "".join(ch for ch in name if ch.isprintable() and ch not in "<>|").strip()[:40] or "ASHA hearing aids"


@dataclass
class Candidate:
    key: str
    name: str
    left: object
    right: object


def observe(report, groups):
    if not report.is_connectable or report.is_directed:
        return
    ad = core.AdvertisingData
    for raw in report.data.get_all(ad.SERVICE_DATA_16_BIT_UUID, raw=True):
        if len(raw) < 8 or raw[:3] != b"\xf0\xfd\x01" or not raw[3] & 2 or not any(raw[4:8]):
            continue
        key = raw[4:8].hex()
        data = groups.setdefault(key, [{}, {}])
        label = report.data.get(ad.COMPLETE_LOCAL_NAME, raw=True) or report.data.get(ad.SHORTENED_LOCAL_NAME, raw=True)
        side = data[raw[3] & 1]
        side[report.address] = clean_name(label.decode("utf-8", "replace")) if label else side.get(report.address, "")


def candidates(groups):
    for key, sides in groups.items():
        if any(len(side) != 1 for side in sides):
            continue
        (left, first), (right, second) = [next(iter(side.items())) for side in sides]
        if left != right:
            yield Candidate(key, clean_name(first or second), left, right)


async def scan(central, seconds=10):
    groups = {}
    def report(ad):
        observe(ad, groups)
    central.on("advertisement", report)
    try:
        await central.start_scanning(scanning_phys=[hci.Phy.LE_1M])
        try:
            await asyncio.sleep(seconds)
        finally:
            await central.stop_scanning()
    finally:
        central.remove_listener("advertisement", report)
    return list(candidates(groups))


async def enroll(central, found, existing):
    left, right = pair_files(found.key)
    if right.exists() or (BOND_FILE.exists() and protected_id(BOND_FILE)[4:].hex() == found.key):
        raise ValueError("This pair is already saved.")
    left.parent.mkdir(parents=True, exist_ok=True)
    check_storage(left)
    if left.exists() != (existing is not None):
        raise ValueError("Saved left identity changed.")
    if existing and not existing.matches(found.left):
        raise ValueError("The saved left aid does not match.")
    # No audio Start command during enrollment. Check the advertised prefix
    # against the full encrypted HiSyncId before accepting a partner.
    async with AsyncExitStack() as stack:
        first = await stack.enter_async_context(open_ear(
            central, found.left, protected_id(left) if existing else bytes.fromhex(found.key),
            bond=existing, save_to=None if existing else left))
        identity = protected_id(left)
        partner = AidBond.load(identity, left)
        if identity[4:].hex() != found.key or partner.matches(found.right):
            raise ValueError("Invalid partner identity.")
        await stack.enter_async_context(open_ear(central, found.right, identity, left=first,
                                                 partner=partner, save_to=right))
        await first.other_changed(2)
    selected_pair(found.key)
    left.with_name("name.txt").write_text(found.name, encoding="utf-8")


async def discover_or_add(key, ui):
    prior = None
    if key is not None:
        if key == "default":
            raise ValueError("Cannot replace an existing pair.")
        left, right = pair_files(key)
        if right.exists():
            raise ValueError("This pair is already saved.")
        if left.exists():
            prior = AidBond.load(protected_id(left), left)
    async with radio_host(bonding=key is not None, bond=prior) as central:
        ui("Looking for ASHA pairs...")
        pairs = await scan(central)
        if key is None:
            for pair in pairs:
                ui(f"FOUND {pair.key} {pair.name}")
            return
        match = next((pair for pair in pairs if pair.key == key), None)
        if match is None:
            raise ValueError("Both selected aids must be discoverable.")
        ui("Verifying left and right...")
        await enroll(central, match, prior)
        ui(f"SAVED {key} {match.name}")
