// SPDX-License-Identifier: MIT
//! ATT client and ASHA control plane. Keep the default 23-octet ATT MTU.
//! All UUID discovery is scoped to the service that owns the characteristic.
use crate::{
    host::{Host, ATT, LOCAL_CID, SIDES, SIG},
    u16le, Result,
};

const ASHA: u128 = 0xfdf0;
const PROPERTIES: u128 = 0x6333651e_c481_4a3e_9169_7c902aad37bb;
const CONTROL: u128 = 0xf0d4de7e_4a88_476c_9d9f_1937b0996cc0;
const STATUS: u128 = 0x38663f1a_e711_4cac_b641_326b56404837;
const VOLUME: u128 = 0x00e4ca9e_ab14_41e4_8823_f9e70c7e91df;
const PSM: u128 = 0x2d410339_82b6_42aa_b34e_e2e01df8cc1a;
const MFI_SERVICE: u128 = 0x7d74f4bd_c74a_4431_862c_cce884371592;
const MFI_BATTERY: u128 = 0x24e1dff3_ae90_41bf_bfbd_2cf8df42bf87;

#[derive(Clone, Copy)]
struct Characteristic {
    uuid: u128,
    flags: u8,
    handle: u16,
    end: u16,
}
fn lookup(chars: &[Characteristic], id: u128, flags: u8) -> Result<Characteristic> {
    let mut matches = chars.iter().filter(|c| c.uuid == id);
    let first = *matches
        .next()
        .ok_or("Required GATT characteristic not found")?;
    if matches.next().is_some() || first.flags & flags != flags {
        return Err("Invalid GATT characteristic".into());
    }
    Ok(first)
}
pub fn verify(raw: &[u8], i: usize, expected: &[u8]) -> Result<[u8; 8]> {
    if raw.len() != 17
        || raw[0] != 1
        || raw[1] & 3 != 2 + i as u8
        || raw[10] & 1 == 0
        || raw[15] & 2 == 0
    {
        return Err(format!(
            "Unexpected {} ASHA properties or unsupported codec",
            SIDES[i]
        ));
    }
    let set: [u8; 8] = raw[2..10].try_into().unwrap();
    if set == [0; 8] || !matches!(expected.len(), 4 | 8) || !set.ends_with(expected) {
        return Err("Selected hearing aid set does not match the ASHA identity".into());
    }
    Ok(set)
}
pub(crate) fn validate_channel(p: &[u8], id: u8) -> Result<(u16, u16)> {
    if p.len() != 14 || p[..4] != [0x15, id, 10, 0] {
        return Err("Invalid ASHA channel response".into());
    }
    let result = u16le(&p[12..]);
    if result == 4 {
        return Err("Aids busy · no free ASHA channel".into());
    }
    if result != 0 {
        return Err(format!("ASHA channel rejected ({result:04x})"));
    }
    let cid = u16le(&p[4..]);
    let credits = u16le(&p[10..]);
    if !(LOCAL_CID..=0x7f).contains(&cid)
        || u16le(&p[6..]) < 167
        || u16le(&p[8..]) < 167
        || credits < 8
    {
        return Err("Insufficient ASHA channel MTU, MPS or credits".into());
    }
    Ok((cid, credits))
}
struct Gatt<'a> {
    h: &'a mut Host,
    i: usize,
    cancel: &'a dyn Fn() -> bool,
}
impl Gatt<'_> {
    // Not-found terminates enumeration. During explicit enrollment only,
    // locked properties may be read again after bonding.
    fn request(&mut self, request: &[u8], locked: bool) -> Result<Option<Vec<u8>>> {
        if (self.cancel)() {
            return Err("Cancelled".into());
        }
        self.h.write(self.i, ATT, request)?;
        let reply = self.h.receive(self.i, ATT, 3000, self.cancel)?;
        if reply.len() == 5 && reply[0] == 1 && reply[1] == request[0] {
            if (!locked && reply[4] == 0x0a) || (locked && matches!(reply[4], 5 | 15)) {
                return Ok(None);
            }
            return Err(format!(
                "GATT request {:02x} returned {:02x}",
                request[0], reply[4]
            ));
        }
        if reply[0] != request[0] + 1 {
            return Err("Unexpected GATT response".into());
        }
        Ok(Some(reply))
    }
    fn service(&mut self, uuid: u128) -> Result<Option<(u16, u16)>> {
        let mut q = vec![6, 1, 0, 0xff, 0xff, 0, 0x28];
        if uuid <= 65535 {
            q.extend((uuid as u16).to_le_bytes())
        } else {
            q.extend(uuid.to_le_bytes())
        }
        let Some(v) = self.request(&q, false)? else {
            return Ok(None);
        };
        if v.len() != 5 {
            return Err("Expected one primary GATT service".into());
        }
        let start = u16le(&v[1..]);
        let end = u16le(&v[3..]);
        if start == 0 || start >= end {
            return Err("Invalid GATT service range".into());
        }
        Ok(Some((start, end)))
    }
    fn chars(&mut self, range: (u16, u16)) -> Result<Vec<Characteristic>> {
        let (mut pos, end) = range;
        let mut out: Vec<Characteristic> = Vec::new();
        while pos < end {
            let mut q = vec![8];
            q.extend(pos.to_le_bytes());
            q.extend(end.to_le_bytes());
            q.extend([3, 0x28]);
            let Some(v) = self.request(&q, false)? else {
                break;
            };
            if v.len() < 3
                || !matches!(v[1], 7 | 21)
                || !(v.len() - 2).is_multiple_of(v[1] as usize)
            {
                return Err("Malformed GATT declarations".into());
            }
            for info in v[2..].chunks_exact(v[1] as usize) {
                let declaration = u16le(info);
                let handle = u16le(&info[3..]);
                if declaration < pos || handle <= declaration || handle > end || out.len() >= 128 {
                    return Err("Invalid GATT handles".into());
                }
                if let Some(previous) = out.last_mut() {
                    previous.end = declaration - 1
                }
                let uuid = if info.len() == 7 {
                    u16le(&info[5..]) as u128
                } else {
                    u128::from_le_bytes(info[5..].try_into().unwrap())
                };
                out.push(Characteristic {
                    uuid,
                    handle,
                    flags: info[2],
                    end,
                });
                pos = handle.saturating_add(1);
            }
        }
        Ok(out)
    }
    fn read(&mut self, handle: u16) -> Result<Vec<u8>> {
        let [a, b] = handle.to_le_bytes();
        let mut v = self
            .request(&[10, a, b], false)?
            .ok_or("GATT value missing")?;
        v.remove(0);
        Ok(v)
    }
    fn subscribe(&mut self, c: Characteristic) -> Result<()> {
        let mut pos = c.handle;
        while pos < c.end {
            let mut q = vec![4];
            q.extend((pos + 1).to_le_bytes());
            q.extend(c.end.to_le_bytes());
            let Some(v) = self.request(&q, false)? else {
                break;
            };
            if v.len() < 3 || !matches!(v[1], 1 | 2) {
                return Err("Invalid descriptor list".into());
            }
            let width = if v[1] == 1 { 4 } else { 18 };
            if !(v.len() - 2).is_multiple_of(width) {
                return Err("Malformed GATT descriptors".into());
            }
            for d in v[2..].chunks_exact(width) {
                let h = u16le(d);
                if h <= pos || h > c.end {
                    return Err("Invalid descriptor handle".into());
                }
                pos = h;
                if width == 4 && u16le(&d[2..]) == 0x2902 {
                    let [a, b] = h.to_le_bytes();
                    if self.request(&[0x12, a, b, 1, 0], false)? != Some(vec![0x13]) {
                        return Err("Notifications declined".into());
                    }
                    return Ok(());
                }
            }
        }
        Err("Missing notification descriptor".into())
    }
    fn properties(
        &mut self,
        expected: &[u8],
        locked: bool,
    ) -> Result<Option<([u8; 8], Vec<Characteristic>)>> {
        let range = self
            .service(ASHA)?
            .ok_or("Selected hearing aid does not expose ASHA")?;
        let chars = self.chars(range)?;
        let [a, b] = lookup(&chars, PROPERTIES, 2)?.handle.to_le_bytes();
        let Some(v) = self.request(&[10, a, b], locked)? else {
            if locked {
                return Ok(None);
            }
            return Err("Missing ASHA identity".into());
        };
        let set = verify(&v[1..], self.i, expected)?;
        self.h.links[self.i].delay = u16le(&v[12..]);
        Ok(Some((set, chars)))
    }
    fn battery(&mut self) -> Result<()> {
        for (service, uuid, tenths) in [(0x180f, 0x2a19, false), (MFI_SERVICE, MFI_BATTERY, true)] {
            let Some(range) = self.service(service)? else {
                continue;
            };
            let Ok(c) = lookup(&self.chars(range)?, uuid, 2) else {
                continue;
            };
            let v = self.read(c.handle)?;
            if v.len() != 1 {
                continue;
            }
            let l = &mut self.h.links[self.i];
            l.battery_handle = c.handle;
            l.tenths = tenths;
            l.set_battery(v[0]);
            if c.flags & 16 != 0 {
                self.subscribe(c)?
            }
            return Ok(());
        }
        Ok(())
    }
    fn info(&mut self, notify: &mut dyn FnMut(&str)) -> Result<()> {
        let side = SIDES[self.i];
        if let Some(range) = self.service(0x180a)? {
            let chars = self.chars(range)?;
            for (uuid, name) in [(0x2a29, "Maker"), (0x2a24, "Model"), (0x2a26, "Firmware")] {
                if let Ok(c) = lookup(&chars, uuid, 2) {
                    let raw = self.read(c.handle)?;
                    let value: String = String::from_utf8_lossy(&raw)
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(32)
                        .collect();
                    if !value.is_empty() {
                        notify(&format!("DETAIL {side} {name} {value}"))
                    }
                }
            }
        }
        for (uuid, name) in [(0x1850, "PACS"), (0x184e, "ASCS"), (0x1854, "HAS")] {
            if self.service(uuid)?.is_some() {
                notify(&format!("DETAIL {side} {name} advertised"))
            }
        }
        Ok(())
    }
}

impl Host {
    pub fn precheck(&mut self, i: usize, set: &[u8], cancel: &dyn Fn() -> bool) -> Result<()> {
        Gatt { h: self, i, cancel }.properties(set, true)?;
        Ok(())
    }
    /// Enrollment ends after full encrypted identity verification. Never
    /// discard a successful bond because the audio port is temporarily busy.
    pub fn verify_bond(
        &mut self,
        i: usize,
        set: &[u8],
        cancel: &dyn Fn() -> bool,
    ) -> Result<[u8; 8]> {
        if !self.links[i].encrypted {
            return Err("LE encryption required".into());
        }
        let mut g = Gatt { h: self, i, cancel };
        let (verified, _) = g.properties(set, false)?.ok_or("Missing ASHA identity")?;
        Ok(verified)
    }
    pub fn prepare(
        &mut self,
        i: usize,
        set: &[u8],
        cancel: &dyn Fn() -> bool,
        notify: &mut dyn FnMut(&str),
    ) -> Result<[u8; 8]> {
        if !self.links[i].encrypted {
            return Err("LE encryption required".into());
        }
        let mut g = Gatt { h: self, i, cancel };
        let (verified, chars) = g.properties(set, false)?.ok_or("Missing ASHA identity")?;
        let control = lookup(&chars, CONTROL, 12)?;
        let status = lookup(&chars, STATUS, 16)?;
        let volume = lookup(&chars, VOLUME, 4)?;
        let raw = g.read(lookup(&chars, PSM, 2)?.handle)?;
        if raw.len() != 2 || !(0x80..=0xff).contains(&u16le(&raw)) {
            return Err("Invalid ASHA audio port".into());
        }
        let l = &mut g.h.links[i];
        l.control = control.handle;
        l.status_handle = status.handle;
        l.volume = volume.handle;
        notify(&format!("DETAIL {} Delay {} ms", SIDES[i], l.delay));
        g.subscribe(status)?;
        self.signal_id = self.signal_id.wrapping_add(1).max(1);
        let id = self.signal_id;
        self.write(
            i,
            SIG,
            &[
                0x14,
                id,
                10,
                0,
                raw[0],
                raw[1],
                LOCAL_CID as u8,
                0,
                167,
                0,
                167,
                0,
                8,
                0,
            ],
        )?;
        let reply = self.receive(i, SIG, 5000, cancel)?;
        let (remote, credits) = validate_channel(&reply, id)?;
        self.links[i].remote = remote;
        self.links[i].credits = credits;
        let partner = self.links[1 - i].ready();
        if partner {
            self.other(1 - i, 1)?
        }
        self.timing(i, cancel)?;
        if partner {
            self.other(1 - i, 2)?
        }
        Ok(verified)
    }
    pub fn telemetry(&mut self, i: usize, cancel: &dyn Fn() -> bool, notify: &mut dyn FnMut(&str)) {
        let mut g = Gatt { h: self, i, cancel };
        let _ = g.battery();
        let _ = g.info(notify);
        if !cancel() {
            self.report_signal(i, notify)
        }
    }
    pub fn report_signal(&mut self, i: usize, notify: &mut dyn FnMut(&str)) {
        if let Ok(id) = self.links[i].id() {
            if let Ok(v) = self.command(0x1405, &id.to_le_bytes()) {
                if v.len() == 3 && u16le(&v) == id && (v[2] as i8) <= 20 && v[2] != 128 {
                    notify(&format!("SIGNAL {} {} dBm", SIDES[i], v[2] as i8))
                }
            }
        }
    }
    pub fn refresh_battery(&mut self, i: usize) -> Result<()> {
        let l = &mut self.links[i];
        if l.battery_handle != 0 && l.battery_pending.is_none() {
            let [a, b] = l.battery_handle.to_le_bytes();
            l.battery_pending = Some(std::time::Instant::now());
            self.write(i, ATT, &[10, a, b])?;
        }
        Ok(())
    }
    pub fn other(&mut self, i: usize, state: u8) -> Result<()> {
        let [a, b] = self.links[i].control.to_le_bytes();
        self.write(i, ATT, &[0x52, a, b, 3, state])
    }
    pub fn control(&mut self, op: &[u8]) -> Result<()> {
        // Post requests together, then require a Write Response and an
        // AudioStatusPoint notification from every participating ear.
        let active = [self.links[0].ready(), self.links[1].ready()];
        if !active[0] && !active[1] {
            return Err("Both aids disconnected".into());
        }
        self.until(3000, &|| false, "pending battery read", |h| {
            h.links.iter().all(|l| l.battery_pending.is_none())
        })?;
        for i in 0..2 {
            if !active[i] {
                continue;
            }
            if !self.links[i].ready() {
                return Err("An encrypted ASHA link changed".into());
            }
            let [a, b] = self.links[i].control.to_le_bytes();
            let mut req = vec![0x12, a, b];
            req.extend_from_slice(op);
            self.links[i].status = None;
            self.write(i, ATT, &req)?;
        }
        for i in 0..2 {
            if !active[i] {
                continue;
            }
            if self.receive(i, ATT, 3000, &|| false)? != [0x13] {
                return Err(format!("{} ASHA control request declined", SIDES[i]));
            }
        }
        self.until(3000, &|| false, "ASHA acknowledgement", |h| {
            h.links
                .iter()
                .enumerate()
                .all(|(i, l)| !active[i] || l.status.is_some() || !l.ready())
        })?;
        for (i, l) in self.links.iter().enumerate() {
            if !active[i] {
                continue;
            }
            if !l.ready() || l.status != Some(0) {
                return Err(format!("{} did not acknowledge ASHA control", SIDES[i]));
            }
        }
        Ok(())
    }
    pub fn close_channel(&mut self, i: usize) {
        let l = &self.links[i];
        if l.handle.is_none() || l.remote == 0 {
            return;
        }
        let [a, b] = l.remote.to_le_bytes();
        self.signal_id = self.signal_id.wrapping_add(1).max(1);
        let _ = self.write(i, SIG, &[6, self.signal_id, 4, 0, a, b, LOCAL_CID as u8, 0]);
        self.links[i].remote = 0;
    }
}
