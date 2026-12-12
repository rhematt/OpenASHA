"""Per-ear current-user storage for OpenASHA bonds."""
# SPDX-License-Identifier: MIT
import ctypes as ct
from ctypes import wintypes as wt
from dataclasses import dataclass
import json
import os
from pathlib import Path
import tempfile

from bumble import hci, keys, smp


BOND_FILE = Path(__file__).resolve().parents[1] / "build/exclusive/left-bond.dpapi"
RIGHT_FILE = BOND_FILE.with_name("right-bond.dpapi")


class Blob(ct.Structure):
    _fields_ = [("size", wt.DWORD), ("data", ct.c_void_p)]


def crypt(data, *, protect):
    # No machine-wide flag. Only the Windows user that created this bond can open it.
    crypt32 = ct.WinDLL("crypt32", use_last_error=True)
    kernel = ct.WinDLL("kernel32", use_last_error=True)
    kernel.LocalFree.argtypes = [ct.c_void_p]
    kernel.LocalFree.restype = ct.c_void_p
    transform = crypt32.CryptProtectData if protect else crypt32.CryptUnprotectData
    transform.argtypes = [ct.POINTER(Blob), ct.c_void_p, ct.POINTER(Blob), ct.c_void_p,
                          ct.c_void_p, wt.DWORD, ct.POINTER(Blob)]
    transform.restype = wt.BOOL
    buf = ct.create_string_buffer(data)
    source = Blob(len(data), ct.cast(buf, ct.c_void_p))
    result = Blob()
    # CRYPTPROTECT_UI_FORBIDDEN prevents a credential prompt while the radio is paused.
    if not transform(ct.byref(source), None, None, None, None, 1, ct.byref(result)):
        raise ct.WinError(ct.get_last_error())
    try:
        return ct.string_at(result.data, result.size)
    finally:
        ct.memset(result.data, 0, result.size)
        kernel.LocalFree(result.data)


def check_storage(path=BOND_FILE):
    sample = os.urandom(16)
    with tempfile.TemporaryFile(dir=path.parent) as test:
        test.write(crypt(sample, protect=True))
        test.seek(0)
        if crypt(test.read(), protect=False) != sample:
            raise RuntimeError("Windows could not protect and recover the test value")


@dataclass(repr=False)
class AidBond:
    local: hci.Address
    irk: bytes
    peer: hci.Address
    keys: keys.PairingKeys

    def __post_init__(self):
        ltk = self.keys.ltk or self.keys.ltk_central
        if not self.local.is_static or len(self.irk) != 16 or not any(self.irk):
            raise ValueError("Invalid OpenASHA identity")
        if not ltk or len(ltk.value) != 16 or not any(ltk.value):
            raise ValueError("Pairing did not supply a reusable encryption key")
        if self.keys.irk and (len(self.keys.irk.value) != 16 or not any(self.keys.irk.value)):
            raise ValueError("Invalid peer identity key")
        if self.peer.is_resolvable and not self.keys.irk:
            raise ValueError("The aid supplied a private address without a resolving key")
        self.resolver = smp.AddressResolver([(self.keys.irk.value, self.peer)] if self.keys.irk else [])

    def matches(self, address):
        return address == self.peer or (address.is_resolvable and self.resolver.resolve(address) == self.peer)

    def save(self, set_id, path=BOND_FILE, *, right=False):
        # Preserve the original left record format. Side is protected along with the keys.
        record = dict(version=1, local=str(self.local), irk=self.irk.hex(),
                      peer=str(self.peer), keys=self.keys.to_dict())
        record["right_set" if right else "left_set"] = set_id.hex()
        payload = json.dumps(record).encode()
        encrypted = crypt(payload, protect=True)
        if crypt(encrypted, protect=False) != payload:
            raise RuntimeError("Windows bond storage verification failed")
        # Only ciphertext reaches disk. On Windows rename fails if another run saved first.
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as output:
            temp = Path(output.name)
            try:
                output.write(encrypted)
                output.flush()
                os.fsync(output.fileno())
            except BaseException:
                output.close()
                temp.unlink(missing_ok=True)
                raise
        try:
            temp.rename(path)
        finally:
            temp.unlink(missing_ok=True)

    @classmethod
    def load(cls, set_id, path=BOND_FILE, *, right=False):
        record = json.loads(crypt(path.read_bytes(), protect=False))
        if record["version"] != 1 or record.get("right_set" if right else "left_set") != set_id.hex():
            raise ValueError("Saved bond does not match the selected hearing aid set and side")
        return cls(hci.Address(record["local"]), bytes.fromhex(record["irk"]),
                   hci.Address(record["peer"]), keys.PairingKeys.from_dict(record["keys"]))

    def check_partner(self, other):
        if self.local != other.local or self.irk != other.irk:
            raise ValueError("The two records use different OpenASHA host identities")
        if self.matches(other.peer) or other.matches(self.peer) or (
            self.keys.irk and other.keys.irk and self.keys.irk.value == other.keys.irk.value
        ):
            raise ValueError("The two records do not identify distinct aids")


def load_pair(set_id, *, new_right, left_path=BOND_FILE, right_path=RIGHT_FILE):
    left = AidBond.load(set_id, left_path)
    if new_right:
        if right_path.exists():
            raise RuntimeError("A saved right pairing already exists. Reconnect instead.")
        check_storage(right_path)
        return left, None
    right = AidBond.load(set_id, right_path, right=True)
    left.check_partner(right)
    return left, right
