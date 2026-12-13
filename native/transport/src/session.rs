// SPDX-License-Identifier: MIT
use crate::{
    bond::{bytes, hex, paths, Address, Bond, Identity},
    host::{Advertisement, Host, ATT, SIDES},
    Result,
};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::Path,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Group {
    peer: [Option<Address>; 2],
    name: String,
    ambiguous: bool,
}
impl Group {
    fn valid(&self) -> bool {
        !self.ambiguous && self.peer.iter().all(Option::is_some) && self.peer[0] != self.peer[1]
    }
}
fn observe(
    groups: &mut BTreeMap<String, Group>,
    recent: &mut HashMap<Address, Instant>,
    adv: Advertisement,
) {
    if groups.len() >= 128 {
        return;
    }
    // A SCAN_RSP can carry the service data or the user-visible name.
    // Require a recent connectable ADV_IND from the same address.
    match adv.kind {
        0 => {
            if recent.len() >= 256 {
                recent.retain(|_, at| at.elapsed() < Duration::from_secs(2))
            }
            if recent.len() < 256 {
                recent.insert(adv.peer, Instant::now());
            }
        }
        4 if recent
            .get(&adv.peer)
            .is_some_and(|at| at.elapsed() < Duration::from_secs(2)) =>
        {
            ()
        }
        _ => return,
    }
    let mut raw = adv.data.as_slice();
    let mut name = String::new();
    let mut service = None;
    while !raw.is_empty() {
        let len = raw[0] as usize;
        if len == 0 {
            break;
        }
        if len >= raw.len() {
            return;
        }
        let value = &raw[2..1 + len];
        match raw[1] {
            8 | 9 => {
                name = String::from_utf8_lossy(value)
                    .chars()
                    .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | '|'))
                    .take(40)
                    .collect()
            }
            0x16 if value.len() >= 8
                && value[..3] == [0xf0, 0xfd, 1]
                && value[3] & 2 != 0
                && value[4..8] != [0; 4] =>
            {
                if service.is_some() {
                    return;
                }
                service = Some((hex(&value[4..8]), (value[3] & 1) as usize));
            }
            _ => (),
        }
        raw = &raw[len + 1..];
    }
    if let Some((key, side)) = service {
        let group = groups.entry(key).or_default();
        if group.peer[side].is_some_and(|address| address != adv.peer) {
            group.ambiguous = true
        }
        group.peer[side] = Some(adv.peer);
        if group.name.is_empty() {
            group.name = name.trim().to_owned()
        }
    } else if !name.is_empty() {
        for group in groups
            .values_mut()
            .filter(|g| g.peer.contains(&Some(adv.peer)) && g.name.is_empty())
        {
            group.name = name.trim().to_owned();
        }
    }
}
fn audio_sdu(sequence: u8, data: &[u8; 160]) -> [u8; 163] {
    let mut sdu = [0; 163];
    sdu[0] = 161;
    sdu[2] = sequence;
    sdu[3..].copy_from_slice(data);
    sdu
}

struct Recovery {
    side: usize,
    retry_at: Instant,
}

const BOTH_GONE: &str = "Both aids disconnected";

/// One instance per exclusive radio lease, owned by the audio worker thread.
/// Drop this object before releasing the Windows helper's lease.
pub struct Session {
    host: Host,
    streaming: bool,
    current: i8,
    reported: [Option<u8>; 2],
    initialized: bool,
    saved: Option<[Bond; 2]>,
    recovering: Option<Recovery>,
    revision: u64,
    sent: [u64; 2],
    missed: [u64; 2],
    signal_at: Instant,
    battery_at: Instant,
}
impl Session {
    /// The broker must already have switched the exact supported device.
    pub fn open() -> Result<Self> {
        Ok(Self {
            host: Host::new()?,
            streaming: false,
            current: -128,
            reported: [None, None],
            initialized: false,
            saved: None,
            recovering: None,
            revision: 0,
            sent: [0; 2],
            missed: [0; 2],
            signal_at: Instant::now() + Duration::from_secs(12),
            battery_at: Instant::now() + Duration::from_secs(300),
        })
    }
    fn identify(&mut self, id: &Identity) -> Result<()> {
        if self.initialized {
            return Err("Use a fresh session for this operation".into());
        }
        self.initialized = true;
        let local = id.rpa()?;
        self.host.command(0x2005, &local.bytes)?;
        self.host.local = local;
        Ok(())
    }
    fn discover(
        &mut self,
        notify: &mut dyn FnMut(&str),
        stop: &dyn Fn() -> bool,
    ) -> Result<BTreeMap<String, Group>> {
        notify("Looking for ASHA pairs...");
        let mut groups = BTreeMap::new();
        let mut recent = HashMap::new();
        self.host.begin_scan(true)?;
        let end = Instant::now() + Duration::from_secs(10);
        let result = self.host.until(11000, stop, "ASHA discovery", |h| {
            while let Some(report) = h.reports.pop_front() {
                observe(&mut groups, &mut recent, report)
            }
            Instant::now() >= end
        });
        self.host.end_scan()?;
        result?;
        groups.retain(|_, g| g.valid());
        Ok(groups)
    }
    /// Scan only. The caller must separately request enrollment with a
    /// candidate key returned by this method.
    pub fn scan(&mut self, notify: &mut dyn FnMut(&str), stop: &dyn Fn() -> bool) -> Result<()> {
        self.identify(&Identity::new()?)?;
        for (key, group) in self.discover(notify, stop)? {
            let name = if group.name.is_empty() {
                "ASHA hearing aids"
            } else {
                group.name.as_str()
            };
            notify(&format!("FOUND {key} {name}"))
        }
        Ok(())
    }
    /// Only create records for the chosen set. Save the first verified
    /// bond independently so interrupted enrollment can resume on the right.
    pub fn enroll(
        &mut self,
        store: &Path,
        key: &str,
        notify: &mut dyn FnMut(&str),
        stop: &dyn Fn() -> bool,
    ) -> Result<()> {
        if key == "default" {
            return Err("Cannot replace an existing pair".into());
        }
        let suffix = bytes::<4>(key)?;
        let files = paths(store, key)?;
        if files[1].exists() {
            return Err("This pair is already saved".into());
        }
        let original = paths(store, "default")?;
        if original[0].exists() && Bond::load(&original[0], 0)?.set[4..] == suffix {
            return Err("This pair is already saved".into());
        }
        let existing = if files[0].exists() {
            Some(Bond::load(&files[0], 0)?)
        } else {
            None
        };
        let id = match &existing {
            Some(left) => left.id.clone(),
            None => Identity::new()?,
        };
        self.identify(&id)?;
        let candidate = self
            .discover(notify, stop)?
            .remove(key)
            .ok_or("Both selected aids must be discoverable")?;
        fs::create_dir_all(files[0].parent().ok_or("Missing pairing folder")?)
            .map_err(|_| "Cannot create pairing folder")?;
        paths(store, key)?;
        notify("Verifying left and right...");
        let mut first: Option<Bond> = None;
        for i in 0..2 {
            let peer = candidate.peer[i].ok_or("Missing selected hearing aid")?;
            if stop() {
                return Err("Cancelled".into());
            }
            if i == 0 {
                if let Some(saved) = existing.as_ref() {
                    if saved.set[4..] != suffix || !saved.matches(peer) {
                        return Err("Saved left identity does not match".into());
                    }
                    self.authenticate(i, peer, saved, notify, stop)?;
                    self.host.verify_bond(i, &saved.set, stop)?;
                    first = Some(Bond::load(&files[0], 0)?);
                    continue;
                }
            } else if first.as_ref().is_none_or(|left| left.matches(peer))
                || !self.host.links[0].encrypted
            {
                return Err("Confirm the left aid before adding the right".into());
            }
            let expected: &[u8] = if let Some(left) = &first {
                &left.set
            } else {
                &suffix
            };
            self.host.connect(i, peer, stop)?;
            self.host.precheck(i, expected, stop)?;
            notify(&format!("Pairing {} hearing aid...", SIDES[i]));
            let mut bond = self.host.pair(i, &id, stop)?;
            bond.set = self.host.verify_bond(i, expected, stop)?;
            if let Some(left) = &first {
                left.partner(&bond)?
            }
            bond.save(&files[i], i)?;
            if i == 0 {
                first = Some(bond)
            }
        }
        Bond::load(&files[0], 0)?.partner(&Bond::load(&files[1], 1)?)?;
        notify(&format!("SAVED {key} {}", candidate.name));
        Ok(())
    }
    fn authenticate(
        &mut self,
        i: usize,
        peer: Address,
        bond: &Bond,
        notify: &mut dyn FnMut(&str),
        stop: &dyn Fn() -> bool,
    ) -> Result<()> {
        if !bond.matches(peer) {
            return Err("Saved hearing aid identity changed".into());
        }
        notify(&format!("Connecting to {} hearing aid...", SIDES[i]));
        self.host.connect(i, peer, stop)?;
        if self.host.links[i].peer != peer {
            return Err("Unexpected hearing aid address".into());
        }
        self.host
            .encrypt(i, bond.rand, bond.ediv, &bond.ltk, stop)?;
        Ok(())
    }
    fn restore(
        &mut self,
        i: usize,
        peer: Address,
        bond: &Bond,
        notify: &mut dyn FnMut(&str),
        stop: &dyn Fn() -> bool,
    ) -> Result<()> {
        self.authenticate(i, peer, bond, notify, stop)?;
        self.host.prepare(i, &bond.set, stop, notify)?;
        Ok(())
    }
    /// Check the selected hearing aids before muting speakers, pausing a
    /// phone or leasing the radio. This operation requires no USB access.
    pub fn validate_pair(store: &Path, key: &str) -> Result<()> {
        Self::selected(store, key).map(drop)
    }
    fn selected(store: &Path, key: &str) -> Result<[Bond; 2]> {
        let files = paths(store, key)?;
        let bonds = [Bond::load(&files[0], 0)?, Bond::load(&files[1], 1)?];
        bonds[0].partner(&bonds[1])?;
        if key != "default" && hex(&bonds[0].set[4..]) != key {
            return Err("The selected pair does not match its directory".into());
        }
        Ok(bonds)
    }
    /// Reconnect with the saved LTKs only. Authentication failure never
    /// starts enrollment or replaces either local record.
    pub fn connect(
        &mut self,
        store: &Path,
        key: &str,
        notify: &mut dyn FnMut(&str),
        stop: &dyn Fn() -> bool,
    ) -> Result<()> {
        let bonds = Self::selected(store, key)?;
        self.identify(&bonds[0].id)?;
        let mut seen: [Option<(Address, Instant)>; 2] = [None, None];
        for i in 0..2 {
            if stop() {
                return Err("Cancelled".into());
            }
            if seen[i].is_none_or(|(_, at)| at.elapsed() > Duration::from_secs(5)) {
                notify(&format!("Looking for {} hearing aid...", SIDES[i]));
                self.host.begin_scan(false)?;
                let result = self.host.until(24000, stop, SIDES[i], |h| {
                    while let Some(report) = h.reports.pop_front() {
                        if !matches!(report.kind, 0 | 1) {
                            continue;
                        }
                        let peer = report.peer;
                        let side = match (bonds[0].matches(peer), bonds[1].matches(peer)) {
                            (true, false) => 0,
                            (false, true) => 1,
                            _ => continue,
                        };
                        seen[side] = Some((peer, Instant::now()))
                    }
                    seen[i].is_some_and(|(_, at)| at.elapsed() < Duration::from_secs(5))
                });
                self.host.end_scan()?;
                result?;
            }
            let peer = seen[i].ok_or("Missing saved hearing aid")?.0;
            if bonds[1 - i].matches(peer) {
                return Err("Ambiguous hearing aid identity".into());
            }
            self.restore(i, peer, &bonds[i], notify, stop)?;
        }
        for i in 0..2 {
            if stop() {
                return Err("Cancelled".into());
            }
            self.host.telemetry(i, stop, notify);
            self.report(notify);
        }
        if !self.host.links.iter().all(|l| l.ready()) {
            self.check()?;
            return Err("A hearing aid disconnected during setup".into());
        }
        self.saved = Some(bonds);
        Ok(())
    }
    fn check(&self) -> Result<()> {
        if self.host.links.iter().any(|l| l.ready()) {
            Ok(())
        } else {
            Err(BOTH_GONE.into())
        }
    }
    fn report(&mut self, notify: &mut dyn FnMut(&str)) {
        for (i, l) in self.host.links.iter().enumerate() {
            if l.battery != self.reported[i] {
                self.reported[i] = l.battery;
                if let Some(pct) = l.battery {
                    notify(&format!("BATTERY {} {pct}", SIDES[i]))
                } else {
                    notify(&format!("BATTERY {} offline", SIDES[i]))
                }
            }
        }
    }
    /// Call regularly even while waiting for Windows media.
    pub fn pump(&mut self, notify: &mut dyn FnMut(&str)) -> Result<()> {
        self.pump_until(notify, &|| false)
    }
    /// The encoder should mix the stereo source down when true.
    pub fn mono(&self) -> bool {
        self.host.links.iter().filter(|l| l.ready()).count() == 1
    }
    /// A change means the previous stream stopped. Reset the encoders
    /// and sequence number before starting a fresh synchronized stream.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn pump_until(
        &mut self,
        notify: &mut dyn FnMut(&str),
        cancel: &dyn Fn() -> bool,
    ) -> Result<()> {
        if cancel() {
            return Err("Cancelled".into());
        }
        self.drain()?;
        self.report(notify);
        self.check()?;
        if self.mono() {
            self.recover(notify, cancel)?
        }
        let now = Instant::now();
        // RSSI commands are synchronous controller round trips. Defer them
        // to connected idle time. Link handling and battery refresh continue.
        if !self.streaming && now >= self.signal_at {
            for i in 0..2 {
                if self.host.links[i].ready() {
                    self.host.report_signal(i, notify)
                }
            }
            self.signal_at = now + Duration::from_secs(12);
        }
        if now >= self.battery_at {
            for i in 0..2 {
                if self.host.links[i].ready() {
                    self.host.refresh_battery(i)?
                }
            }
            self.battery_at = now + Duration::from_secs(300);
        }
        self.check()
    }
    fn recover(&mut self, notify: &mut dyn FnMut(&str), cancel: &dyn Fn() -> bool) -> Result<()> {
        // Keep the surviving ear streaming while the partner is away.
        // Delay radio scanning briefly because a phone takeover often
        // closes the two links a few hundred milliseconds apart.
        let i = if self.host.links[0].ready() { 1 } else { 0 };
        if self.recovering.is_none() {
            self.host.other(1 - i, 0)?;
            if self.host.links[i].handle.is_some() {
                self.host.disconnect(i)?
            }
            notify(&format!("Streaming to one aid · looking for {}", SIDES[i]));
            self.recovering = Some(Recovery {
                side: i,
                retry_at: Instant::now() + Duration::from_millis(500),
            });
        }
        let Some(job) = &self.recovering else {
            return Ok(());
        };
        if job.side != i {
            return Err(BOTH_GONE.into());
        }
        if Instant::now() < job.retry_at {
            return Ok(());
        }
        if !self.host.scanning {
            self.host.begin_scan(false)?
        }
        let bonds = self.saved.as_ref().ok_or("Missing saved pair")?;
        let Some(peer) = self
            .host
            .reports
            .drain(..)
            .find(|adv| {
                matches!(adv.kind, 0 | 1)
                    && bonds[i].matches(adv.peer)
                    && !bonds[1 - i].matches(adv.peer)
            })
            .map(|adv| adv.peer)
        else {
            return Ok(());
        };
        // Only pause once the missing identity is advertising. Establish
        // both links with the same epoch and reset the caller's predictors.
        self.host.end_scan()?;
        self.stop()?;
        self.revision = self.revision.wrapping_add(1);
        let saved = self.saved.take().ok_or("No saved pair")?;
        self.host.deadline = Some(Instant::now() + Duration::from_secs(6));
        let result = self.restore(i, peer, &saved[i], notify, cancel);
        self.host.deadline = None;
        self.saved = Some(saved);
        if cancel() {
            return Err("Cancelled".into());
        }
        if !self.host.links[1 - i].ready() {
            return Err(BOTH_GONE.into());
        }
        match result {
            Ok(()) => {
                self.host.telemetry(i, cancel, notify);
                self.report(notify);
                self.recovering = None;
                notify("Both aids reconnected. Synchronising audio.");
            }
            Err(error) => {
                self.host.disconnect(i)?;
                if error.starts_with("Aids busy")
                    || error.contains("encryption failed")
                    || error.contains("ASHA identity")
                {
                    return Err(error);
                }
                self.host.other(1 - i, 0)?;
                self.recovering = Some(Recovery {
                    side: i,
                    retry_at: Instant::now() + Duration::from_secs(3),
                });
                notify(&format!("Streaming to one aid · waiting for {}", SIDES[i]));
            }
        }
        Ok(())
    }
    fn drain(&mut self) -> Result<()> {
        for _ in 0..32 {
            if !self.host.poll(0)? {
                break;
            }
        }
        Ok(())
    }
    pub fn start(&mut self, volume: u8) -> Result<()> {
        if self.streaming || volume > 100 {
            return Err("Invalid audio start".into());
        }
        self.check()?;
        self.current = if volume == 0 { -128 } else { -32 };
        let both = !self.mono();
        if let Err(error) = self
            .host
            .control(&[1, 1, 3, self.current as u8, both as u8])
        {
            // The other ear may have accepted its own Start. A failed
            // acknowledgement must never advance to sending audio data.
            let _ = self.host.control(&[2]);
            self.check()?;
            return Err(error);
        }
        self.streaming = true;
        Ok(())
    }
    pub fn attenuation(&mut self, db_steps: i8) -> Result<()> {
        if !self.streaming || db_steps > 0 {
            return Err("Invalid streaming volume".into());
        }
        if self.current == db_steps {
            return Ok(());
        }
        self.check()?;
        for i in 0..2 {
            if !self.host.links[i].ready() {
                continue;
            }
            let [a, b] = self.host.links[i].volume.to_le_bytes();
            self.host.write(i, ATT, &[0x52, a, b, db_steps as u8])?;
        }
        self.current = db_steps;
        Ok(())
    }
    /// Complete ASHA SDUs submitted to WinUSB during this lease, left then right.
    /// These counts do not imply reception or acoustic output at the ear.
    pub fn sent(&self) -> [u64; 2] {
        self.sent
    }
    /// Frames skipped solely because the corresponding open LE channel
    /// lacked credits. An absent ear in mono mode does not count as a miss.
    pub fn missed(&self) -> [u64; 2] {
        self.missed
    }
    /// One 20 ms stereo frame. Do not queue stale speech when the peer
    /// runs out of credits. Both channels use the caller's sequence byte.
    pub fn send(&mut self, sequence: u8, left: &[u8; 160], right: &[u8; 160]) -> Result<()> {
        if !self.streaming {
            return Err("ASHA is stopped".into());
        }
        self.drain()?;
        self.check()?;
        for (i, frame) in [left, right].into_iter().enumerate() {
            let l = &mut self.host.links[i];
            if !l.ready() {
                continue;
            }
            if l.credits == 0 {
                self.missed[i] += 1;
                l.stalled += 1;
                if l.stalled >= 12 {
                    self.host.disconnect(i)?;
                    self.check()?;
                }
                continue;
            }
            l.stalled = 0;
            l.credits -= 1;
            let cid = l.remote;
            self.host.write(i, cid, &audio_sdu(sequence, frame))?;
            self.sent[i] += 1;
        }
        Ok(())
    }
    pub fn stop(&mut self) -> Result<()> {
        if !self.streaming {
            return Ok(());
        }
        self.streaming = false;
        let result = self.host.control(&[2]);
        self.check()?;
        result
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.stop();
        if self.host.links.iter().all(|l| l.ready()) {
            let _ = self.host.other(0, 0);
        }
        self.host.close_channel(1);
        self.host.close_channel(0);
    }
}
