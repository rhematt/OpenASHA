// SPDX-License-Identifier: MIT
//! Optional paired media remotes. Only the playback state and the dedicated Pause
//! command are used. Never toggle, start playback or handle calls.
use crate::store::{save, Res};
use crate::handoff::{choose, playback, Decision, Intent, Playback, ReturnGate};
use std::{
    fs,
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{Error, Result, GUID, HSTRING},
    Devices::{
        Bluetooth::{BluetoothCacheMode, BluetoothLEDevice, GenericAttributeProfile::*},
        Enumeration::DeviceInformation,
    },
    Foundation::{EventRegistrationToken, TypedEventHandler},
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSession as MediaSession,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as State,
    },
    Storage::Streams::{DataReader, DataWriter, IBuffer},
};
#[path = "gmcs.rs"]
mod gmcs;
const SERVICE: GUID = GUID::from_u128(0x89D3502B_0F36_433A_8EF4_C502AD55F8DC);
const REMOTE: GUID = GUID::from_u128(0x9B3C81D8_57B1_4A8A_B8DF_0E56F7CA51C2);
const UPDATE: GUID = GUID::from_u128(0x2F7CABCE_808D_411F_9A0C_BB92BA96C102);
extern "C" {
    fn oa_protect(p: i32, data: *const u8, n: u32, out: *mut u8, m: u32) -> i32;
}
fn crypt(p: bool, data: &[u8]) -> Res<Vec<u8>> {
    if data.is_empty() || data.len() > 8192 {
        return Err("Invalid remote record.".into());
    }
    let mut out = vec![0; 8192];
    let n = unsafe {
        oa_protect(
            p as i32,
            data.as_ptr(),
            data.len() as u32,
            out.as_mut_ptr(),
            8192,
        )
    };
    if n == 0 {
        return Err("Windows could not access this remote record.".into());
    }
    out.truncate(n as usize);
    Ok(out)
}
fn err(text: &str) -> Error {
    Error::new(windows::Win32::Foundation::E_FAIL, text)
}
fn unreachable(text: &str) -> Error {
    Error::new(windows::Win32::Foundation::ERROR_DEVICE_NOT_CONNECTED.to_hresult(), text)
}
// Keep both WinRT objects alive until notifications and the pause transaction
// finish. Closing the device and reopening the service loses the live link.
struct Service(GattDeviceService);
impl Drop for Service {
    fn drop(&mut self) { let _ = self.0.Close(); }
}
struct Device(BluetoothLEDevice);
impl Drop for Device {
    fn drop(&mut self) { let _ = self.0.Close(); }
}
fn with_phone<T>(
    expected: Option<&[u8]>,
    action: impl FnOnce(&GattDeviceService, &BluetoothLEDevice, String) -> Result<T>,
) -> Result<T> {
    // Enumeration can be empty while Windows rebuilds its Bluetooth device
    // list at sign-in. A saved selection already contains the service path.
    let pin = expected.ok_or_else(|| err("Choose a paired remote."))?;
    let saved = std::str::from_utf8(pin).map_err(|_| err("Invalid remote record."))?;
    if saved.is_empty() || saved.contains('\0') {
        return Err(err("Invalid remote record."));
    }
    let id = HSTRING::from(saved);
    let svc = Service(GattDeviceService::FromIdAsync(&id).and_then(|op| op.get()).map_err(|e| {
        use windows::Win32::Foundation::{E_POINTER, ERROR_FILE_NOT_FOUND, ERROR_NOT_FOUND};
        if e.code() == E_POINTER || e.code() == ERROR_FILE_NOT_FOUND.to_hresult()
            || e.code() == ERROR_NOT_FOUND.to_hresult() {
            unreachable("Windows has not found the saved remote yet.")
        } else { e }
    })?);
    if !supported(svc.0.Uuid()?) || svc.0.DeviceId()? != id {
        return Err(err("The saved remote service changed. Open Audio sources."));
    }
    let dev = Device(BluetoothLEDevice::FromIdAsync(&svc.0.Session()?.DeviceId()?.Id()?)?.get()?);
    if !dev.0.DeviceInformation()?.Pairing()?.IsPaired()? {
        return Err(err("The remote is not paired in Windows."));
    }
    action(&svc.0, &dev.0, id.to_string())
}
fn supported(uuid: GUID) -> bool { uuid == SERVICE || uuid == gmcs::SERVICE }
fn display_name(svc: &GattDeviceService, dev: &BluetoothLEDevice) -> Result<String> {
    let service = if svc.Uuid()? == SERVICE { "Apple Media Service" } else { "Bluetooth GMCS" };
    let name: String = dev.Name()?.to_string().chars().filter(|c| !c.is_control()
        && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')).take(64).collect();
    if name.trim().is_empty() { return Err(err("Give the device a name in Windows first.")); }
    Ok(format!("{} · {service}", name.trim()))
}
pub fn candidates(cancel: &dyn Fn() -> bool) -> Res<Vec<(String, String)>> {
    let mut choices = Vec::new();
    for provider in [gmcs::SERVICE, SERVICE] {
        let list = GattDeviceService::GetDeviceSelectorFromUuid(provider)
            .and_then(|filter| DeviceInformation::FindAllAsyncAqsFilter(&filter)?.get());
        let Ok(list) = list else { continue };
        for i in 0..list.Size().map_err(|e| e.to_string())? {
            if cancel() { return Err("Stopped.".into()); }
            let Ok(path) = list.GetAt(i).and_then(|item| item.Id()) else { continue };
            let id = path.to_string();
            if let Ok(pair) = with_phone(Some(id.as_bytes()), |svc,dev,actual| {
                Ok((actual, display_name(svc,dev)?))
            }) { choices.push(pair) }
        }
    }
    choices.sort_by_key(|(id,label)| (label.to_lowercase(),id.clone()));
    choices.dedup();
    if choices.is_empty() {
        return Err("No compatible paired remote found. Direct playback is available.".into());
    }
    if choices.windows(2).any(|pair| pair[0].1.to_lowercase() == pair[1].1.to_lowercase()) {
        return Err("Multiple remotes have the same name. Give them distinct names in Windows.".into());
    }
    Ok(choices)
}
// Read capabilities before saving. No playback command is sent during setup.
fn validate(pin: &[u8]) -> Res<String> {
    with_phone(Some(pin), |svc, dev, _| {
        if svc.Uuid()? == gmcs::SERVICE {
            gmcs::check(svc)?;
            return display_name(svc,dev);
        }
        let list = svc.GetCharacteristicsWithCacheModeAsync(BluetoothCacheMode::Uncached)?.get()?;
        success(list.Status()?, "remote check")?;
        let chars = list.Characteristics()?;
        let (mut remote, mut update) = (false, false);
        for i in 0..chars.Size()? {
            let uuid = chars.GetAt(i)?.Uuid()?;
            remote |= uuid == REMOTE;
            update |= uuid == UPDATE;
        }
        if !remote || !update {
            return Err(err("The remote did not expose both media controls."));
        }
        display_name(svc,dev)
    }).map_err(|e| e.to_string())
}
pub fn check(path: &Path) -> Res<String> {
    validate(&crypt(false, &fs::read(path).map_err(|e| e.to_string())?)?)
}
pub fn pin(path: &Path, id: &str, expected: &str, cancel: &dyn Fn() -> bool) -> Res<()> {
    if validate(id.as_bytes())? != expected || cancel() {
        return Err("Remote changed. Select it again.".into());
    }
    save(path, &crypt(true, id.as_bytes())?)
}
fn char_for(s: &GattDeviceService, id: GUID) -> Result<GattCharacteristic> {
    let list = s
        .GetCharacteristicsForUuidWithCacheModeAsync(id, BluetoothCacheMode::Cached)?
        .get()?;
    success(list.Status()?, "Media controls")?;
    if list.Characteristics()?.Size()? != 1 {
        return Err(err("The remote did not expose media controls."));
    }
    list.Characteristics()?.GetAt(0)
}
fn buffer(b: &[u8]) -> Result<IBuffer> {
    let w = DataWriter::new()?;
    w.WriteBytes(b)?;
    w.DetachBuffer()
}
fn success(s: GattCommunicationStatus, step: &str) -> Result<()> {
    let reason = match s {
        GattCommunicationStatus::Success => return Ok(()),
        GattCommunicationStatus::Unreachable => {
            return Err(unreachable(&format!("{step} – remote unreachable")));
        }
        GattCommunicationStatus::ProtocolError => "Bluetooth protocol error",
        GattCommunicationStatus::AccessDenied => "access denied",
        _ => "Bluetooth request failed",
    };
    Err(err(&format!("{step} – {reason}")))
}
struct Watch(GattCharacteristic, EventRegistrationToken);
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.0.RemoveValueChanged(self.1);
    }
}
fn observe(
    c: &GattCharacteristic,
    commands: bool,
    sender: mpsc::Sender<(bool, Vec<u8>)>,
) -> Result<Watch> {
    let token = c.ValueChanged(&TypedEventHandler::<
        GattCharacteristic,
        GattValueChangedEventArgs,
    >::new(move |_, args| {
        if let Some(args) = args {
            let reader = DataReader::FromBuffer(&args.CharacteristicValue()?)?;
            let mut data = vec![0; reader.UnconsumedBufferLength()?.min(512) as usize];
            reader.ReadBytes(&mut data)?;
            let _ = sender.send((commands, data));
        }
        Ok(())
    }))?;
    let watch = Watch(c.clone(), token);
    success(
        c.WriteClientCharacteristicConfigurationDescriptorAsync(
            GattClientCharacteristicConfigurationDescriptorValue::Notify,
        )?
        .get()?,
        if commands { "Remote controls" } else { "Playback notifications" },
    )?;
    Ok(watch)
}
fn request(
    s: &GattDeviceService, intent: Intent, live: &dyn Fn() -> bool,
    cancel: &dyn Fn() -> bool, attempted: &mut bool,
) -> Result<bool> {
    if cancel() { return Err(err("Stopped.")); }
    let (tx, rx) = mpsc::channel();
    let remote = char_for(s, REMOTE)?;
    let update = char_for(s, UPDATE)?;
    let _commands = observe(&remote, true, tx.clone())?;
    if cancel() { return Err(err("Stopped.")); }
    let _updates = observe(&update, false, tx)?;
    if cancel() { return Err(err("Stopped.")); }
    success(
        update.WriteValueWithOptionAsync(&buffer(&[0, 1])?, GattWriteOption::WriteWithResponse)?.get()?,
        "Playback state",
    )?;
    exchange(rx, intent, live, cancel, attempted, || {
        success(
            remote.WriteValueWithOptionAsync(&buffer(&[1])?, GattWriteOption::WriteWithResponse)?.get()?,
            "Pause",
        )
    })
}
fn exchange(
    rx: mpsc::Receiver<(bool, Vec<u8>)>, intent: Intent, live: &dyn Fn() -> bool,
    cancel: &dyn Fn() -> bool, attempted: &mut bool, pause: impl Fn() -> Result<()>,
) -> Result<bool> {
    let mut can_pause = None;
    let mut end = Instant::now() + Duration::from_millis(2300);
    while !cancel() && Instant::now() < end {
        let (command, data) = match rx.recv_timeout(Duration::from_millis(35)) {
            Ok(event) => event,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        if command {
            can_pause = Some(data.contains(&1));
            continue;
        }
        let Some(mut state) = playback(&data) else { continue };
        let mut saw_paused = state == Playback::Paused;
        // The last notification wins. Never use a stale playing state
        // after checking Windows media or receiving a newer phone event.
        let active = !*attempted && live();
        while let Ok((cmd, bytes)) = rx.try_recv() {
            if cmd {
                can_pause = Some(bytes.contains(&1));
            } else if bytes.starts_with(&[0, 1]) {
                state = playback(&bytes).ok_or_else(|| err("Remote playback changed."))?;
                saw_paused |= state == Playback::Paused;
            }
        }
        if cancel() { return Err(err("Stopped.")); }
        if *attempted {
            if state == Playback::Paused { return Ok(true); }
            // The user pressed Play again while the Pause write completed.
            if saw_paused { return Ok(false); }
            continue;
        }
        match choose(intent, state, can_pause, active) {
            Decision::Take => return Ok(true),
            Decision::Yield => return Ok(false),
            Decision::Unavailable => return Err(err("The remote player does not support Pause.")),
            Decision::Pause => {}
        }
        *attempted = true;
        pause()?;
        end = Instant::now() + Duration::from_millis(2300);
    }
    if cancel() { return Err(err("Stopped.")); }
    Err(err(if *attempted { "The remote did not confirm Pause." } else { "No remote playback state received." }))
}

/// True transfers priority to the PC. False keeps a playing phone in control.
pub fn pause(
    path: &Path, intent: Intent, live: &dyn Fn() -> bool,
    cancel: &dyn Fn() -> bool,
) -> Res<bool> {
    let startup = intent == Intent::SignIn;
    let expected = crypt(false, &fs::read(path).map_err(|e| e.to_string())?)?;
    let mut attempted = false;
    let access = |issued: &mut bool| with_phone(Some(&expected), |svc, _, _| {
        if svc.Uuid()? == gmcs::SERVICE { gmcs::request(svc, intent, live, cancel, issued) }
        else { request(svc, intent, live, cancel, issued) }
    });
    let delays: &[u64] = if startup { &[600, 1200, 2400, 4000, 5000, 6000] } else { &[600, 1200] };
    let started = Instant::now();
    let mut retry = 0;
    loop {
        if cancel() { return Err("Stopped.".into()); }
        let error = match access(&mut attempted) {
            Ok(true) => break,
            Ok(false) => return Ok(false),
            Err(e) => e,
        };
        // Never repeat a Pause, even if its acknowledgement went missing.
        if !retryable(&error, attempted, cancel()) {
            return Err(error.to_string());
        }
        if retry == delays.len() || started.elapsed() >= Duration::from_secs(if startup { 20 } else { 4 }) {
            return Err("Windows couldn’t reach the saved remote. Check its Bluetooth connection.".into());
        }
        for _ in 0..delays[retry]/50 {
            if cancel() { return Err("Stopped.".into()); }
            thread::sleep(Duration::from_millis(50));
        }
        retry += 1;
    }
    Ok(true)
}
fn retryable(error: &Error, attempted: bool, stopped: bool) -> bool {
    !attempted && !stopped
        && error.code() == windows::Win32::Foundation::ERROR_DEVICE_NOT_CONNECTED.to_hresult()
}
fn manager() -> Result<Manager> {
    Manager::RequestAsync()?.get()
}
// The shell's current session can still be a paused app. Inspect every
// player, but send a command only to a single unambiguous playing session.
fn playing(m: &Manager) -> Result<Vec<MediaSession>> {
    let sessions = m.GetSessions()?;
    let mut active = Vec::new();
    for index in 0..sessions.Size()? {
        let item = sessions.GetAt(index)?;
        let status = item.GetPlaybackInfo()?.PlaybackStatus()?;
        if status == State::Playing {
            active.push(item);
        } else if !matches!(status, State::Paused | State::Stopped | State::Closed | State::Opened) {
            return Err(err("A Windows player is changing state."));
        }
    }
    Ok(active)
}
pub fn pc_playing() -> bool {
    manager().and_then(|m| playing(&m)).is_ok_and(|active| !active.is_empty())
}
pub fn pc_idle() -> bool {
    manager().and_then(|m| playing(&m)).is_ok_and(|active| active.is_empty())
}
pub fn pause_pc() -> bool {
    (|| -> Result<bool> {
        let m = manager()?;
        let active = playing(&m)?;
        let [current] = active.as_slice() else { return Ok(false) };
        let info = current.GetPlaybackInfo()?;
        if info.PlaybackStatus()? != State::Playing || !info.Controls()?.IsPauseEnabled()?
            || !current.TryPauseAsync()?.get()? {
            return Ok(false);
        }
        for _ in 0..15 {
            thread::sleep(Duration::from_millis(60));
            if matches!(current.GetPlaybackInfo()?.PlaybackStatus()?,
                State::Paused | State::Stopped | State::Closed) {
                return Ok(true);
            }
        }
        Ok(false)
    })().unwrap_or(false)
}

pub struct Player {
    manager: Option<Manager>,
    gate: ReturnGate,
    next: Instant,
    reopen: Instant,
}
impl Player {
    pub fn watch(confirmed: bool, initial_wait: bool) -> Self {
        let now = Instant::now();
        let manager = manager().ok();
        let idle = manager.as_ref().and_then(|m| playing(m).ok()).is_some_and(|v| v.is_empty());
        Self {
            manager, gate: ReturnGate::new(confirmed || idle, initial_wait),
            next: now, reopen: now + Duration::from_secs(2),
        }
    }
    pub fn requested(&mut self, sound: bool, non_system: impl FnOnce() -> bool) -> Option<Intent> {
        let now = Instant::now();
        if now < self.next { return None; }
        self.next = now + Duration::from_millis(60);
        if self.manager.is_none() && now >= self.reopen {
            self.manager = manager().ok();
            self.reopen = now + Duration::from_secs(2);
        }
        let active = self.manager.as_ref().and_then(|m| playing(m).ok()).map(|v| !v.is_empty());
        if active.is_none() && now >= self.reopen {
            self.manager = None;
        }
        let intent = self.gate.sample(active, sound)?;
        if intent == Intent::AppAudio && !non_system() {
            self.gate.retry_app();
            return None;
        }
        Some(intent)
    }
}
