// SPDX-License-Identifier: MIT
//! Minimal Bluetooth LE central. HCI packets have no H4 prefix over USB.
//! Controller completions and LE CoC credits are independent flow controls.
use crate::{
    bond::Address,
    u16le,
    usb::{Packet, Usb},
    Result,
};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

pub const ATT: u16 = 4;
pub const SIG: u16 = 5;
pub const SMP: u16 = 6;
pub const LOCAL_CID: u16 = 0x40;
pub const SIDES: [&str; 2] = ["left", "right"];
const NEVER: &dyn Fn() -> bool = &|| false;
pub struct Advertisement {
    pub kind: u8,
    pub peer: Address,
    pub data: Vec<u8>,
}

#[derive(Default)]
pub struct Link {
    pub handle: Option<u16>,
    pub peer: Address,
    pub encrypted: bool,
    pub interval: u16,
    pub length: u16,
    pub updated: bool,
    pub remote: u16,
    pub credits: u16,
    pub battery: Option<u8>,
    pub status_handle: u16,
    pub status: Option<u8>,
    pub battery_handle: u16,
    pub tenths: bool,
    pub control: u16,
    pub volume: u16,
    pub delay: u16,
    pub stalled: u8,
    pub battery_pending: Option<Instant>,
    outstanding: u16,
    rx: Vec<u8>,
    inbox: VecDeque<(u16, Vec<u8>)>,
}
impl Link {
    pub fn id(&self) -> Result<u16> {
        self.handle.ok_or_else(|| "Hearing aid disconnected".into())
    }
    pub fn ready(&self) -> bool {
        self.handle.is_some()
            && self.encrypted
            && self.interval == 16
            && self.length >= 167
            && self.remote >= LOCAL_CID
    }
    fn append(&mut self, pb: u16, part: &[u8]) -> Result<Option<(u16, Vec<u8>)>> {
        match pb {
            0 | 2 if self.rx.is_empty() => (),
            1 if !self.rx.is_empty() => (),
            _ => return Err("Invalid ACL fragment order".into()),
        }
        self.rx.extend_from_slice(part);
        if self.rx.len() < 4 {
            return Ok(None);
        }
        let size = 4 + u16le(&self.rx) as usize;
        if self.rx.len() > size || size > 1024 {
            return Err("Invalid L2CAP length".into());
        }
        if self.rx.len() < size {
            return Ok(None);
        }
        let packet = std::mem::take(&mut self.rx);
        Ok(Some((u16le(&packet[2..]), packet[4..].to_vec())))
    }
    pub fn set_battery(&mut self, value: u8) {
        if let Some(v) = value
            .checked_mul(if self.tenths { 10 } else { 1 })
            .filter(|v| *v <= 100)
        {
            self.battery = Some(v)
        }
    }
}

pub struct Host {
    io: Usb,
    pub links: [Link; 2],
    pub local: Address,
    pub reports: VecDeque<Advertisement>,
    pub scanning: bool,
    max_acl: u16,
    buffers: u16,
    command_credit: u8,
    command_reply: Option<(u16, Vec<u8>)>,
    connecting: Option<(usize, Address)>,
    connection_status: Option<u8>,
    responses: VecDeque<(usize, u16, Vec<u8>)>,
    pub signal_id: u8,
    pub deadline: Option<Instant>,
}
impl Host {
    pub fn new() -> Result<Self> {
        let mut h = Self {
            io: Usb::open()?,
            links: Default::default(),
            local: Default::default(),
            reports: VecDeque::new(),
            scanning: false,
            max_acl: 27,
            buffers: 1,
            command_credit: 1,
            command_reply: None,
            connecting: None,
            connection_status: None,
            responses: VecDeque::new(),
            signal_id: 0,
            deadline: None,
        };
        if !matches!(h.command(0x1001,&[]),Ok(v) if v.len()==8) {
            // A rejected USB recipient never submitted a controller command.
            h.io.route = 0x20;
            h.command_credit = 1;
            if h.command(0x1002, &[])?.len() != 64 {
                return Err("Invalid HCI reply".into());
            }
        }
        h.command(0x0c03, &[])?;
        // Disconnection, encryption, hardware error, key refresh and LE Meta.
        h.command(0x0c01, &[0x90, 0x80, 0, 0, 0, 0x80, 0, 0x20])?;
        // Legacy connection/advertisement reports, updates, length changes.
        h.command(0x2001, &[0x4f, 0, 0, 0, 0, 0, 0, 0])?;
        let le = h.command(0x2002, &[])?;
        if le.len() != 3 {
            return Err("Invalid LE buffer size response".into());
        }
        if le[2] != 0 {
            h.max_acl = u16le(&le);
            h.buffers = le[2] as u16;
        } else {
            let shared = h.command(0x1005, &[])?;
            if shared.len() != 7 {
                return Err("Invalid shared buffer size response".into());
            }
            h.max_acl = u16le(&shared);
            h.buffers = u16le(&shared[3..]);
        }
        if h.buffers < 2 || h.max_acl < 27 {
            return Err("Insufficient controller buffers".into());
        }
        Ok(h)
    }
    pub fn command(&mut self, op: u16, args: &[u8]) -> Result<Vec<u8>> {
        if self.command_credit == 0 {
            self.until(1200, NEVER, "HCI command credit", |h| h.command_credit > 0)?
        }
        self.command_reply = None;
        self.io.command(op, args)?;
        self.command_credit -= 1;
        self.until(
            1800,
            NEVER,
            "controller command",
            |h| matches!(h.command_reply,Some((n,_)) if n==op),
        )?;
        let (_, mut b) = self
            .command_reply
            .take()
            .ok_or("Missing command acknowledgement")?;
        if b.is_empty() {
            return Err("Empty controller reply".into());
        }
        let status = b.remove(0);
        if status != 0 {
            return Err(format!("Bluetooth command {op:04x} returned {status:02x}"));
        }
        Ok(b)
    }
    pub fn until(
        &mut self,
        ms: u64,
        cancel: &dyn Fn() -> bool,
        what: &str,
        mut ready: impl FnMut(&mut Self) -> bool,
    ) -> Result<()> {
        let end = Instant::now() + Duration::from_millis(ms);
        let end = self.deadline.map_or(end, |limit| end.min(limit));
        loop {
            if cancel() {
                return Err("Cancelled".into());
            }
            if ready(self) {
                return Ok(());
            }
            if Instant::now() >= end {
                return Err(format!("Timed out waiting for {what}"));
            }
            self.poll(10)?;
        }
    }
    pub fn poll(&mut self, ms: u32) -> Result<bool> {
        let read = match self.io.poll(ms)? {
            Some(Packet::Event(v)) => {
                self.event(&v)?;
                true
            }
            Some(Packet::Acl(v)) => {
                self.acl_in(&v)?;
                true
            }
            None => false,
        };
        while self.free() > 0 && !self.responses.is_empty() {
            let (idx, cid, b) = self.responses.pop_front().unwrap();
            if self.links[idx].handle.is_some() {
                self.write(idx, cid, &b)?
            }
        }
        Ok(read)
    }
    fn index(&self, handle: u16) -> Option<usize> {
        self.links.iter().position(|l| l.handle == Some(handle))
    }
    fn event(&mut self, b: &[u8]) -> Result<()> {
        if b.len() < 2 || b.len() != 2 + b[1] as usize {
            return Err("Invalid HCI event length".into());
        }
        let p = &b[2..];
        match b[0] {
            0x0e if p.len() >= 3 => {
                self.command_credit = p[0];
                let op = u16le(&p[1..]);
                if op != 0 {
                    self.command_reply = Some((op, p[3..].to_vec()))
                }
            }
            0x0f if p.len() == 4 => {
                self.command_credit = p[1];
                self.command_reply = Some((u16le(&p[2..]), vec![p[0]]));
            }
            0x10 => return Err("Bluetooth hardware error".into()),
            0x13 if !p.is_empty() && p.len() == 1 + p[0] as usize * 4 => {
                for report in p[1..].chunks_exact(4) {
                    if let Some(i) = self.index(u16le(report)) {
                        let l = &mut self.links[i];
                        l.outstanding = l.outstanding.saturating_sub(u16le(&report[2..]));
                    }
                }
            }
            5 | 8 | 0x30 if p.len() >= 3 => {
                if let Some(i) = self.index(u16le(&p[1..])) {
                    if b[0] == 5 {
                        self.links[i] = Link::default();
                        self.responses.retain(|(side, _, _)| *side != i);
                    } else {
                        self.links[i].encrypted =
                            p[0] == 0 && (b[0] == 0x30 || p.get(3) == Some(&1));
                        if !self.links[i].encrypted {
                            return Err(format!("{} encryption failed ({:02x})", SIDES[i], p[0]));
                        }
                    }
                }
            }
            0x3e if !p.is_empty() => match p[0] {
                1 if p.len() >= 19 => {
                    if let Some((i, peer)) = self.connecting.take() {
                        self.connection_status = Some(p[1]);
                        if p[1] == 0 {
                            let handle = u16le(&p[2..]);
                            if p[4] != 0
                                || p[5] != peer.ty
                                || p[6..12] != peer.bytes
                                || self.index(handle).is_some()
                            {
                                return Err("Unexpected LE connection identity".into());
                            }
                            self.links[i] = Link {
                                handle: Some(handle),
                                peer,
                                interval: u16le(&p[12..]),
                                length: 27,
                                ..Default::default()
                            };
                        }
                    }
                }
                2 if p.len() >= 2 && self.scanning => {
                    let mut data = &p[2..];
                    for _ in 0..p[1] {
                        if data.len() < 10 {
                            break;
                        }
                        let len = data[8] as usize;
                        if data.len() < 10 + len {
                            break;
                        }
                        if data[1] < 2 && self.reports.len() < 128 {
                            self.reports.push_back(Advertisement {
                                kind: data[0],
                                peer: Address {
                                    ty: data[1],
                                    bytes: data[2..8].try_into().unwrap(),
                                },
                                data: data[9..9 + len].to_vec(),
                            });
                        }
                        data = &data[10 + len..];
                    }
                }
                3 if p.len() == 10 => {
                    if let Some(i) = self.index(u16le(&p[2..])) {
                        if p[1] != 0 {
                            return Err(format!("LE timing rejected ({:02x})", p[1]));
                        }
                        self.links[i].interval = u16le(&p[4..]);
                        self.links[i].updated = true;
                    }
                }
                7 if p.len() == 11 => {
                    if let Some(i) = self.index(u16le(&p[1..])) {
                        self.links[i].length = u16le(&p[3..])
                    }
                }
                _ => (),
            },
            _ => (),
        }
        Ok(())
    }
    fn reply(&mut self, i: usize, cid: u16, data: Vec<u8>) -> Result<()> {
        if self.responses.len() >= 16 {
            return Err("Too many pending LE requests".into());
        }
        self.responses.push_back((i, cid, data));
        Ok(())
    }
    fn acl_in(&mut self, b: &[u8]) -> Result<()> {
        if b.len() < 4 || b.len() != 4 + u16le(&b[2..]) as usize {
            return Err("Invalid HCI ACL length".into());
        }
        let word = u16le(b);
        let Some(i) = self.index(word & 0xfff) else {
            return Ok(());
        };
        let l = &mut self.links[i];
        let Some((cid, p)) = l.append((word >> 12) & 3, &b[4..])? else {
            return Ok(());
        };
        if p.is_empty() {
            return Err("Empty peer message".into());
        }
        match cid {
            SIG => {
                if p.len() < 4 || p.len() != 4 + u16le(&p[2..]) as usize || p[1] == 0 {
                    return Err("Invalid LE signaling message".into());
                }
                let id = p[1];
                match p[0] {
                    0x16 if p.len() == 8 && l.remote != 0 && u16le(&p[4..]) == l.remote => {
                        l.credits = l
                            .credits
                            .checked_add(u16le(&p[6..]))
                            .ok_or("Excess LE channel credits")?;
                        return Ok(());
                    }
                    0x12 if p.len() == 12 => {
                        // The host explicitly negotiates its required 20 ms interval.
                        return self.reply(i, SIG, vec![0x13, id, 2, 0, 1, 0]);
                    }
                    6 if p.len() == 8
                        && u16le(&p[4..]) == LOCAL_CID
                        && u16le(&p[6..]) == l.remote =>
                    {
                        l.remote = 0;
                        let mut reply = p;
                        reply[0] = 7;
                        return self.reply(i, SIG, reply);
                    }
                    1 | 7 | 0x15 => (),
                    _ => return self.reply(i, SIG, vec![1, id, 2, 0, 0, 0]),
                }
            }
            ATT => match p[0] {
                11 if l.battery_pending.is_some() => {
                    l.battery_pending = None;
                    if p.len() == 2 {
                        l.set_battery(p[1])
                    }
                    return Ok(());
                }
                1 if p.get(1) == Some(&10) && l.battery_pending.is_some() => {
                    l.battery_pending = None;
                    return Ok(());
                }
                0x1b | 0x1d => {
                    if p.len() == 4 {
                        let attr = u16le(&p[1..]);
                        if attr != 0 && attr == l.status_handle {
                            l.status = Some(p[3])
                        }
                        if attr != 0 && attr == l.battery_handle {
                            l.set_battery(p[3])
                        }
                    }
                    if p[0] == 0x1d {
                        return self.reply(i, ATT, vec![0x1e]);
                    }
                    return Ok(());
                }
                2 => return self.reply(i, ATT, vec![3, 23, 0]),
                0x52 | 0xd2 => return Ok(()),
                op if op & 1 == 0 && op != 0x1e => {
                    return self.reply(i, ATT, vec![1, op, 0, 0, 0x0a])
                }
                _ => (),
            },
            SMP => match p[0] {
                0x0b => return Ok(()), // No peer-initiated pairing.
                1 => return self.reply(i, SMP, vec![5, 5]),
                _ => (),
            },
            _ => return Ok(()),
        }
        if l.inbox.len() >= 24 {
            return Err("Too many pending LE messages".into());
        }
        l.inbox.push_back((cid, p));
        Ok(())
    }
    pub fn receive(
        &mut self,
        idx: usize,
        cid: u16,
        ms: u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>> {
        self.until(
            ms,
            cancel,
            match cid {
                ATT => "GATT",
                SMP => "pairing",
                _ => "audio channel",
            },
            |h| {
                let l = &h.links[idx];
                l.handle.is_none() || l.inbox.iter().any(|(c, _)| *c == cid)
            },
        )?;
        self.links[idx].id()?;
        let q = &mut self.links[idx].inbox;
        let at = q
            .iter()
            .position(|(c, _)| *c == cid)
            .ok_or("Missing LE reply")?;
        Ok(q.remove(at).unwrap().1)
    }
    fn free(&self) -> u16 {
        self.buffers
            .saturating_sub(self.links[0].outstanding)
            .saturating_sub(self.links[1].outstanding)
    }
    pub fn write(&mut self, i: usize, cid: u16, p: &[u8]) -> Result<()> {
        let handle = self.links[i].id()?;
        let mut payload = Zeroizing::new(Vec::with_capacity(p.len() + 4));
        payload.extend((p.len() as u16).to_le_bytes());
        payload.extend(cid.to_le_bytes());
        payload.extend_from_slice(p);
        for (n, chunk) in payload.chunks(self.max_acl as usize).enumerate() {
            if self.free() == 0 {
                self.until(400, NEVER, "ACL completion", |h| {
                    h.free() > 0 || h.links[i].handle.is_none()
                })?
            }
            if self.links[i].id()? != handle {
                return Err("Changed LE connection".into());
            }
            let mut b = Zeroizing::new(Vec::with_capacity(4 + chunk.len()));
            b.extend((handle | if n == 0 { 0 } else { 0x1000 }).to_le_bytes());
            b.extend((chunk.len() as u16).to_le_bytes());
            b.extend_from_slice(chunk);
            self.io.acl(&b)?;
            self.links[i].outstanding += 1;
        }
        Ok(())
    }
    pub fn begin_scan(&mut self, active: bool) -> Result<()> {
        self.reports.clear();
        let window = if self.links.iter().any(Link::ready) {
            24
        } else {
            96
        };
        self.command(0x200b, &[active as u8, 96, 0, window, 0, 1, 0])?;
        self.scanning = true;
        self.command(0x200c, &[1, 0])?;
        Ok(())
    }
    pub fn end_scan(&mut self) -> Result<()> {
        if self.scanning {
            self.command(0x200c, &[0, 0])?;
            self.scanning = false;
        }
        Ok(())
    }
    pub fn disconnect(&mut self, i: usize) -> Result<()> {
        if self.connecting.is_some_and(|(side, _)| side == i) {
            let _ = self.command(0x200e, &[]);
            self.until(1200, NEVER, "cancel LE connection", |h| {
                h.connecting.is_none()
            })?;
        }
        if let Some(id) = self.links[i].handle {
            self.command(0x0406, &[id as u8, (id >> 8) as u8, 0x13])?;
            self.until(1500, NEVER, "disconnect LE peer", |h| {
                h.links[i].handle.is_none()
            })?;
        }
        Ok(())
    }
    pub fn connect(&mut self, i: usize, peer: Address, cancel: &dyn Fn() -> bool) -> Result<()> {
        if self.links[i].handle.is_some() || self.connecting.is_some() {
            return Err("Connection already in use".into());
        }
        let mut args = vec![96, 0, 96, 0, 0, peer.ty];
        args.extend(peer.bytes);
        // Random local address, 16 x 1.25 ms, zero latency, 4 s supervision,
        // two 5 ms connection event reservations.
        args.extend([1, 16, 0, 16, 0, 0, 0, 0x90, 1, 8, 0, 8, 0]);
        self.connecting = Some((i, peer));
        self.connection_status = None;
        if let Err(e) = self.command(0x200d, &args) {
            self.connecting = None;
            return Err(e);
        }
        self.until(12000, cancel, "LE connection", |h| {
            h.connection_status.is_some()
        })?;
        if let Some(status) = self.connection_status.take().filter(|s| *s != 0) {
            return Err(format!("{} connection failed ({status:02x})", SIDES[i]));
        }
        let end = Instant::now() + Duration::from_millis(120);
        self.until(500, cancel, "link stabilization", |_| Instant::now() >= end)?;
        self.links[i].id()?;
        Ok(())
    }
    pub fn encrypt(
        &mut self,
        i: usize,
        rand: [u8; 8],
        ediv: u16,
        ltk: &[u8; 16],
        cancel: &dyn Fn() -> bool,
    ) -> Result<()> {
        let mut cmd = Zeroizing::new(self.links[i].id()?.to_le_bytes().to_vec());
        cmd.extend(rand);
        cmd.extend(ediv.to_le_bytes());
        cmd.extend(ltk);
        self.command(0x2019, &cmd)?;
        self.until(10000, cancel, "encrypted LE link", |h| {
            h.links[i].encrypted || h.links[i].handle.is_none()
        })?;
        self.links[i].id()?;
        Ok(())
    }
    pub fn timing(&mut self, i: usize, cancel: &dyn Fn() -> bool) -> Result<()> {
        let id = self.links[i].id()?.to_le_bytes();
        if self.links[i].length < 167 {
            self.command(0x2022, &[id[0], id[1], 167, 0, 0x48, 8])?;
            self.until(2400, cancel, "167-byte data length", |h| {
                h.links[i].length >= 167 || h.links[i].handle.is_none()
            })?;
        }
        self.links[i].id()?;
        self.links[i].updated = false;
        self.command(
            0x2013,
            &[id[0], id[1], 16, 0, 16, 0, 0, 0, 0x90, 1, 8, 0, 8, 0],
        )?;
        self.until(4000, cancel, "20 ms connection interval", |h| {
            h.links[i].updated || h.links[i].handle.is_none()
        })?;
        if !self.links[i].ready() {
            return Err("The 20 ms ASHA channel was not established".into());
        }
        Ok(())
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        self.deadline = None;
        let _ = self.end_scan();
        if let Some((i, _)) = self.connecting {
            let _ = self.disconnect(i);
        }
        for i in 0..2 {
            if let Some(id) = self.links[i].handle {
                let _ = self.command(0x0406, &[id as u8, (id >> 8) as u8, 0x13]);
            }
        }
        let _ = self.until(1000, NEVER, "disconnect", |h| {
            h.links.iter().all(|l| l.handle.is_none())
        });
    }
}
