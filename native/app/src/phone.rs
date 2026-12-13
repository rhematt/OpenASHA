// SPDX-License-Identifier: MIT
//! Apple Media Service. Only the playback state and the dedicated Pause
//! command are used. Never toggle, start playback or handle calls.
use crate::store::{save, Res};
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
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as State,
    },
    Storage::Streams::{DataReader, DataWriter, IBuffer},
};
const SERVICE: GUID = GUID::from_u128(0x89D3502B_0F36_433A_8EF4_C502AD55F8DC);
const REMOTE: GUID = GUID::from_u128(0x9B3C81D8_57B1_4A8A_B8DF_0E56F7CA51C2);
const UPDATE: GUID = GUID::from_u128(0x2F7CABCE_808D_411F_9A0C_BB92BA96C102);
extern "C" {
    fn oa_protect(p: i32, data: *const u8, n: u32, out: *mut u8, m: u32) -> i32;
}
fn crypt(p: bool, data: &[u8]) -> Res<Vec<u8>> {
    if data.is_empty() || data.len() > 8192 {
        return Err("Invalid phone record.".into());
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
        return Err("Windows could not access this phone record.".into());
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
    let id = if let Some(pin) = expected {
        let saved = std::str::from_utf8(pin).map_err(|_| err("Invalid iPhone record."))?;
        if saved.is_empty() || saved.contains('\0') {
            return Err(err("Invalid iPhone record."));
        }
        HSTRING::from(saved)
    } else {
        let found = DeviceInformation::FindAllAsyncAqsFilter(
            &GattDeviceService::GetDeviceSelectorFromUuid(SERVICE)?,
        )?.get()?;
        match found.Size()? {
            0 => return Err(unreachable("Windows has not found Apple Media Service yet.")),
            1 => found.GetAt(0)?.Id()?,
            _ => return Err(err("Expected one paired iPhone with Apple Media Service.")),
        }
    };
    let svc = Service(GattDeviceService::FromIdAsync(&id).and_then(|op| op.get()).map_err(|e| {
        use windows::Win32::Foundation::{E_POINTER, ERROR_FILE_NOT_FOUND, ERROR_NOT_FOUND};
        if e.code() == E_POINTER || e.code() == ERROR_FILE_NOT_FOUND.to_hresult()
            || e.code() == ERROR_NOT_FOUND.to_hresult() {
            unreachable("Windows has not found the saved iPhone yet.")
        } else { e }
    })?);
    if svc.0.Uuid()? != SERVICE || svc.0.DeviceId()? != id {
        return Err(err("The saved iPhone service changed. Check iPhone priority."));
    }
    let dev = Device(BluetoothLEDevice::FromIdAsync(&svc.0.Session()?.DeviceId()?.Id()?)?.get()?);
    if !dev.0.DeviceInformation()?.Pairing()?.IsPaired()? {
        return Err(err("The phone is not paired in Windows."));
    }
    action(&svc.0, &dev.0, id.to_string())
}
pub fn candidate() -> Res<(String, String)> {
    with_phone(None, |_, dev, id| Ok((id, dev.Name()?.to_string()))).map_err(|e| e.to_string())
}
// Read only. Do not subscribe to updates, change playback, or touch the radio lease.
pub fn check(path: &Path) -> Res<()> {
    let pin = crypt(false, &fs::read(path).map_err(|e| e.to_string())?)?;
    with_phone(Some(&pin), |svc, _, _| {
        let list = svc.GetCharacteristicsWithCacheModeAsync(BluetoothCacheMode::Uncached)?.get()?;
        success(list.Status()?, "iPhone check")?;
        let chars = list.Characteristics()?;
        let (mut remote, mut update) = (false, false);
        for i in 0..chars.Size()? {
            let uuid = chars.GetAt(i)?.Uuid()?;
            remote |= uuid == REMOTE;
            update |= uuid == UPDATE;
        }
        if !remote || !update {
            return Err(err("The iPhone did not expose both media controls."));
        }
        Ok(())
    }).map_err(|e| e.to_string())
}
fn char_for(s: &GattDeviceService, id: GUID) -> Result<GattCharacteristic> {
    let list = s
        .GetCharacteristicsForUuidWithCacheModeAsync(id, BluetoothCacheMode::Cached)?
        .get()?;
    success(list.Status()?, "Media controls")?;
    if list.Characteristics()?.Size()? != 1 {
        return Err(err("The phone did not expose media controls."));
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
            return Err(unreachable(&format!("{step} – iPhone unreachable")));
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
fn request(s: &GattDeviceService, signal: bool, cancel: &dyn Fn() -> bool, attempted: &mut bool) -> Result<()> {
    if cancel() { return Err(err("Stopped.")); }
    let (tx, rx) = mpsc::channel();
    let remote = char_for(s, REMOTE)?;
    let update = char_for(s, UPDATE)?;
    let _commands = observe(&remote, true, tx.clone())?;
    if cancel() { return Err(err("Stopped.")); }
    let _updates = observe(&update, false, tx)?;
    if cancel() { return Err(err("Stopped.")); }
    success(
        update
            .WriteValueWithOptionAsync(&buffer(&[0, 1])?, GattWriteOption::WriteWithResponse)?
            .get()?,
        "Playback state",
    )?;
    let mut can_pause = None;
    for sent in [false, true] {
        let end = Instant::now() + Duration::from_millis(2300);
        let mut playing = None;
        while Instant::now() < end && !cancel() {
            if let Ok((cmd, b)) = rx.recv_timeout(Duration::from_millis(35)) {
                if cmd {
                    can_pause = Some(b.contains(&1));
                    continue;
                }
                if let [0, 1, 0, state, b',', ..] = b.as_slice() {
                    if *state == b'0' {
                        return Ok(());
                    }
                    if *state == b'1' && !sent {
                        playing = Some(true);
                        break;
                    }
                }
            }
        }
        if sent || playing != Some(true) || cancel() {
            return Err(err("Could not confirm the phone's playback state."));
        }
        if signal && !pc_playing() {
            return Err(err("Start a Windows player or choose Resume."));
        }
        while let Ok((cmd, b)) = rx.try_recv() {
            if cmd {
                can_pause = Some(b.contains(&1))
            } else if b.starts_with(&[0, 1]) && !b.starts_with(&[0, 1, 0, b'1', b',']) {
                return Err(err("Phone playback changed."));
            }
        }
        if can_pause == Some(false) || cancel() {
            return Err(err("The phone did not allow Pause."));
        }
        *attempted = true;
        success(
            remote
                .WriteValueWithOptionAsync(&buffer(&[1])?, GattWriteOption::WriteWithResponse)?
                .get()?,
            "Pause",
        )?;
    }
    Err(err("Phone pause unconfirmed."))
}
pub fn pause(path: &Path, setup: Option<&str>, signal: bool, startup: bool, cancel: &dyn Fn() -> bool) -> Res<()> {
    if setup.is_none() && !path.exists() {
        return Ok(());
    }
    let expected = match setup {
        Some(s) => s.as_bytes().to_vec(),
        None => crypt(false, &fs::read(path).map_err(|e| e.to_string())?)?,
    };
    let mut attempted = false;
    let access = |issued: &mut bool| with_phone(Some(&expected), |svc, _, _| {
        request(svc, signal, cancel, issued)
    });
    let delays: &[u64] = if startup { &[600, 1200, 2400, 4000, 5000, 6000] } else { &[600, 1200] };
    let started = Instant::now();
    let mut retry = 0;
    loop {
        if cancel() { return Err("Stopped.".into()); }
        let error = match access(&mut attempted) {
            Ok(()) => break,
            Err(e) => e,
        };
        // Never repeat a Pause, even if its acknowledgement went missing.
        if !retryable(&error, attempted, cancel()) {
            return Err(error.to_string());
        }
        if retry == delays.len() || started.elapsed() >= Duration::from_secs(if startup { 20 } else { 4 }) {
            return Err("Windows couldn’t reach the saved iPhone. Check Bluetooth on your phone.".into());
        }
        for _ in 0..delays[retry]/50 {
            if cancel() { return Err("Stopped.".into()); }
            thread::sleep(Duration::from_millis(50));
        }
        retry += 1;
    }
    if setup.is_some() {
        save(path, &crypt(true, &expected)?)?
    }
    Ok(())
}
fn retryable(error: &Error, attempted: bool, stopped: bool) -> bool {
    !attempted && !stopped
        && error.code() == windows::Win32::Foundation::ERROR_DEVICE_NOT_CONNECTED.to_hresult()
}
fn manager() -> Result<Manager> {
    Manager::RequestAsync()?.get()
}
pub fn pc_playing() -> bool {
    manager()
        .and_then(|m| m.GetCurrentSession()?.GetPlaybackInfo()?.PlaybackStatus())
        .ok()
        == Some(State::Playing)
}
pub fn pause_pc() -> bool {
    (|| -> Result<bool> {
        let m = manager()?;
        let current = m.GetCurrentSession()?;
        let info = current.GetPlaybackInfo()?;
        if info.PlaybackStatus()? != State::Playing || !info.Controls()?.IsPauseEnabled()? {
            return Ok(false);
        }
        let all = m.GetSessions()?;
        let mut n = 0;
        for i in 0..all.Size()? {
            if all.GetAt(i)?.GetPlaybackInfo()?.PlaybackStatus()? == State::Playing {
                n += 1
            }
        }
        if n != 1 || !current.TryPauseAsync()?.get()? {
            return Ok(false);
        }
        for _ in 0..15 {
            thread::sleep(Duration::from_millis(60));
            if matches!(
                current.GetPlaybackInfo()?.PlaybackStatus()?,
                State::Paused | State::Stopped | State::Closed
            ) {
                return Ok(true);
            }
        }
        Ok(false)
    })()
    .unwrap_or(false)
}
pub struct Player {
    manager: Manager,
    armed: bool,
    ticks: u8,
}
impl Player {
    pub fn watch(paused: bool) -> Option<Self> {
        Some(Self {
            manager: manager().ok()?,
            armed: paused,
            ticks: 0,
        })
    }
    pub fn requested(&mut self) -> bool {
        // A player opened after sign-in must count as a new Play edge.
        if self.manager.GetSessions().and_then(|v| v.Size()).ok() == Some(0) {
            self.armed = true;
            self.ticks = 0;
            return false;
        }
        match self
            .manager
            .GetCurrentSession()
            .and_then(|s| s.GetPlaybackInfo()?.PlaybackStatus())
        {
            Ok(State::Playing) if self.armed => {
                self.ticks = self.ticks.saturating_add(1);
                self.ticks >= 3
            }
            Ok(State::Paused | State::Stopped | State::Closed) => {
                self.armed = true;
                self.ticks = 0;
                false
            }
            _ => {
                self.ticks = 0;
                false
            }
        }
    }
}
