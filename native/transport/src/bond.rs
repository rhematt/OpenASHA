// SPDX-License-Identifier: MIT
//! Compatible with the protected version 1 OpenASHA record format.
//! Bluetooth octet arrays in this module are in wire order.
use crate::Result;
use aes::{
    cipher::{BlockEncrypt, KeyInit},
    Aes128,
};
use rand_core::{OsRng, RngCore};
use serde_json::{json, Value};
use std::{
    ffi::c_void,
    fs,
    io::{self, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

#[repr(C)]
struct Blob {
    size: u32,
    data: *mut u8,
}
#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        src: &Blob,
        desc: *const u16,
        entropy: *const Blob,
        reserved: *mut c_void,
        prompt: *const c_void,
        flags: u32,
        dest: &mut Blob,
    ) -> i32;
    fn CryptUnprotectData(
        src: &Blob,
        desc: *mut *mut u16,
        entropy: *const Blob,
        reserved: *mut c_void,
        prompt: *const c_void,
        flags: u32,
        dest: &mut Blob,
    ) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(p: *mut c_void) -> *mut c_void;
}
fn crypt(input: &[u8], protect: bool) -> Result<Zeroizing<Vec<u8>>> {
    let src = Blob {
        size: input
            .len()
            .try_into()
            .map_err(|_| "Invalid protected record")?,
        data: input.as_ptr().cast_mut(),
    };
    let mut dst = Blob {
        size: 0,
        data: null_mut(),
    };
    // No machine scope, no UI and no plaintext temporary files.
    unsafe {
        let ok = if protect {
            CryptProtectData(&src, null(), null(), null_mut(), null(), 1, &mut dst)
        } else {
            CryptUnprotectData(&src, null_mut(), null(), null_mut(), null(), 1, &mut dst)
        };
        if ok == 0 {
            return Err(format!(
                "OpenASHA pairing protection: {}",
                io::Error::last_os_error()
            ));
        }
        if dst.data.is_null() {
            return Err("Empty DPAPI result".into());
        }
        let buf = std::slice::from_raw_parts_mut(dst.data, dst.size as usize);
        let out = Zeroizing::new(buf.to_vec());
        buf.zeroize();
        LocalFree(dst.data.cast());
        Ok(out)
    }
}
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub(crate) fn bytes<const N: usize>(s: &str) -> Result<[u8; N]> {
    if !s.is_ascii() || s.len() != N * 2 {
        return Err("Invalid saved pairing length".into());
    }
    let mut out = [0; N];
    for (n, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[n * 2..n * 2 + 2], 16).map_err(|_| "Invalid saved pairing")?
    }
    Ok(out)
}
pub(crate) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut data = [0; N];
    OsRng
        .try_fill_bytes(&mut data)
        .map_err(|_| "Windows random source unavailable")?;
    Ok(data)
}
// Vol 3 Part H 2.2.2. RustCrypto AES takes most significant octet first.
pub(crate) fn ah(mut irk: [u8; 16], prand: [u8; 3]) -> [u8; 3] {
    irk.reverse();
    let cipher = Aes128::new((&irk).into());
    let mut block = [0; 16];
    block[13..].copy_from_slice(&[prand[2], prand[1], prand[0]]);
    cipher.encrypt_block((&mut block).into());
    irk.zeroize();
    [block[15], block[14], block[13]]
}
#[derive(Default, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Address {
    pub ty: u8,
    pub bytes: [u8; 6],
}
impl Address {
    fn parse(s: &str) -> Result<Self> {
        let public = s.ends_with("/P");
        let s = s.strip_suffix("/P").unwrap_or(s);
        if s.len() != 17 || !s.split(':').all(|part| part.len() == 2) {
            return Err("Invalid saved Bluetooth address".into());
        }
        let mut addr = bytes::<6>(&s.replace(':', ""))?;
        addr.reverse();
        Ok(Self {
            ty: (!public) as u8,
            bytes: addr,
        })
    }
    fn label(self) -> String {
        let mut s = self
            .bytes
            .iter()
            .rev()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(":");
        if self.ty == 0 {
            s.push_str("/P")
        }
        s
    }
    pub fn is_private(self) -> bool {
        self.ty == 1 && self.bytes[5] & 0xc0 == 0x40
    }
    pub fn resolved(self, irk: [u8; 16]) -> bool {
        self.is_private()
            && bool::from(
                self.bytes[..3].ct_eq(&ah(irk, [self.bytes[3], self.bytes[4], self.bytes[5]])),
            )
    }
    pub fn wire(self) -> [u8; 7] {
        let mut v = [0; 7];
        v[..6].copy_from_slice(&self.bytes);
        v[6] = self.ty;
        v
    }
}
#[derive(Clone)]
pub struct Identity {
    pub local: Address,
    pub irk: [u8; 16],
}
impl Drop for Identity {
    fn drop(&mut self) {
        self.irk.zeroize()
    }
}
impl Identity {
    pub fn new() -> Result<Self> {
        let mut addr = random::<6>()?;
        addr[5] |= 0xc0;
        Ok(Self {
            local: Address { ty: 1, bytes: addr },
            irk: random()?,
        })
    }
    pub fn rpa(&self) -> Result<Address> {
        let mut addr = random::<6>()?;
        addr[5] = (addr[5] & 0x3f) | 0x40;
        if addr[3..] == [0, 0, 64] || addr[3..] == [255, 255, 127] {
            addr[3] ^= 1
        }
        let hash = ah(self.irk, [addr[3], addr[4], addr[5]]);
        addr[..3].copy_from_slice(&hash);
        Ok(Address { ty: 1, bytes: addr })
    }
}

pub struct Bond {
    pub id: Identity,
    pub peer: Address,
    pub peer_irk: Option<[u8; 16]>,
    pub ltk: [u8; 16],
    pub rand: [u8; 8],
    pub ediv: u16,
    pub set: [u8; 8],
}
impl Drop for Bond {
    fn drop(&mut self) {
        self.ltk.zeroize();
        self.peer_irk.zeroize();
    }
}
fn safe(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_attributes() & 0x400 != 0 => {
            Err("Linked pairing paths are unsupported".into())
        }
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err("Cannot inspect pairing folder".into())
        }
        _ => Ok(()),
    }
}
pub fn paths(store: &Path, key: &str) -> Result<[PathBuf; 2]> {
    safe(store)?;
    let files = if key == "default" {
        [
            store.join("left-bond.dpapi"),
            store.join("right-bond.dpapi"),
        ]
    } else {
        if key.len() != 8
            || !key
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err("Invalid hearing aid set".into());
        }
        let pairs = store.join("pairs");
        safe(&pairs)?;
        let dir = pairs.join(key);
        safe(&dir)?;
        [dir.join("left.dpapi"), dir.join("right.dpapi")]
    };
    for path in &files {
        safe(path)?
    }
    Ok(files)
}
const FIELD: [&str; 2] = ["left_set", "right_set"];
fn text(v: &Value) -> Result<&str> {
    v.as_str()
        .ok_or_else(|| "Invalid saved pairing field".into())
}
fn wipe(value: &mut Value) {
    match value {
        Value::Object(map) => map.values_mut().for_each(wipe),
        Value::Array(vals) => vals.iter_mut().for_each(wipe),
        Value::String(s) => s.zeroize(),
        _ => (),
    }
}
impl Bond {
    fn parse(v: &Value, side: usize) -> Result<Self> {
        if v["version"] != 1 || !v[FIELD[1 - side]].is_null() {
            return Err("Invalid hearing aid record version or side".into());
        }
        let k = &v["keys"];
        let (ltk, rand, ediv) = if !k["ltk"].is_null() {
            (bytes(text(&k["ltk"]["value"])?)?, [0; 8], 0)
        } else {
            let key = &k["ltk_central"];
            (
                bytes(text(&key["value"])?)?,
                bytes(text(&key["rand"])?)?,
                u16::try_from(key["ediv"].as_u64().ok_or("Missing key diversifier")?)
                    .map_err(|_| "Invalid key diversifier")?,
            )
        };
        let peer_irk = if k["irk"].is_null() {
            None
        } else {
            Some(bytes(text(&k["irk"]["value"])?)?)
        };
        let out = Self {
            id: Identity {
                local: Address::parse(text(&v["local"])?)?,
                irk: bytes(text(&v["irk"])?)?,
            },
            peer: Address::parse(text(&v["peer"])?)?,
            set: bytes(text(&v[FIELD[side]])?)?,
            peer_irk,
            ltk,
            rand,
            ediv,
        };
        out.check()?;
        Ok(out)
    }
    pub fn load(path: &Path, side: usize) -> Result<Self> {
        safe(path)?;
        let size = fs::metadata(path)
            .map_err(|_| "Missing saved pairing")?
            .len();
        if !(1..=32768).contains(&size) {
            return Err("Invalid saved pairing size".into());
        }
        let data = fs::read(path).map_err(|_| "Cannot read saved pairing")?;
        let raw = crypt(&data, false)?;
        let mut v: Value =
            serde_json::from_slice(&raw).map_err(|_| "Invalid saved pairing format")?;
        let parsed = Self::parse(&v, side);
        wipe(&mut v);
        parsed
    }
    pub fn check(&self) -> Result<()> {
        if self.id.local.ty != 1
            || self.id.local.bytes[5] & 0xc0 != 0xc0
            || self.id.irk == [0; 16]
            || self.ltk == [0; 16]
            || self.peer_irk == Some([0; 16])
            || self.set == [0; 8]
            || self.peer.is_private() && self.peer_irk.is_none()
        {
            return Err("Invalid saved hearing aid identity".into());
        }
        Ok(())
    }
    pub fn matches(&self, peer: Address) -> bool {
        peer == self.peer || self.peer_irk.is_some_and(|key| peer.resolved(key))
    }
    pub fn partner(&self, other: &Bond) -> Result<()> {
        if self.set != other.set
            || self.id.irk != other.id.irk
            || self.id.local != other.id.local
            || self.matches(other.peer)
            || other.matches(self.peer)
            || (self.peer_irk.is_some() && self.peer_irk == other.peer_irk)
        {
            return Err("These records do not identify a matching left and right pair".into());
        }
        Ok(())
    }
    // New enrollment only creates Secure Connections bonds. Never overwrite
    // any existing file, even if another process is enrolling concurrently.
    pub fn save(&self, path: &Path, side: usize) -> Result<()> {
        self.check()?;
        let mut record = json!({"version":1,"local":self.id.local.label(),"irk":hex(&self.id.irk),
            "peer":self.peer.label(),"keys":{"ltk":{"value":hex(&self.ltk),"authenticated":false}}});
        if let Some(key) = self.peer_irk {
            record["keys"]["irk"] = json!({"value":hex(&key),"authenticated":false});
        }
        record[FIELD[side]] = json!(hex(&self.set));
        let bytes =
            Zeroizing::new(serde_json::to_vec(&record).map_err(|_| "Cannot serialize pairing")?);
        wipe(&mut record);
        let encrypted = crypt(&bytes, true)?;
        if *crypt(&encrypted, false)? != *bytes {
            return Err("Pairing protection failed".into());
        }
        let tmp = path.with_extension(format!("{}.tmp", hex(&random::<8>()?)));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|_| "Cannot save pairing")?;
        let write = file.write_all(&encrypted).and_then(|_| file.sync_all());
        drop(file);
        // MoveFileW fails if the destination exists. fs::rename can replace it.
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileW(from: *const u16, to: *const u16) -> i32;
        }
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        if write.is_err() || unsafe { MoveFileW(wide(&tmp).as_ptr(), wide(path).as_ptr()) } == 0 {
            let _ = fs::remove_file(&tmp);
            return Err("Cannot save a new pairing without replacing an existing record".into());
        }
        Ok(())
    }
}
