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
    core::{Error, Result, GUID},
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
fn unique() -> Result<(String, String)> {
    let found = DeviceInformation::FindAllAsyncAqsFilter(
        &GattDeviceService::GetDeviceSelectorFromUuid(SERVICE)?,
    )?
    .get()?;
    if found.Size()? != 1 {
        return Err(err("Expected one paired iPhone with Apple Media Service."));
    }
    let id = found.GetAt(0)?.Id()?;
    let service = GattDeviceService::FromIdAsync(&id)?.get()?;
    let dev = BluetoothLEDevice::FromIdAsync(&service.Session()?.DeviceId()?.Id()?)?.get()?;
    let paired = dev.DeviceInformation()?.Pairing()?.IsPaired()?;
    let name = dev.Name()?.to_string();
    dev.Close()?;
    service.Close()?;
    if !paired {
        return Err(err("The phone is not paired in Windows."));
    }
    Ok((id.to_string(), name))
}
pub fn candidate() -> Res<(String, String)> {
    unique().map_err(|e| e.to_string())
}
fn char_for(s: &GattDeviceService, id: GUID) -> Result<GattCharacteristic> {
    let list = s
        .GetCharacteristicsForUuidWithCacheModeAsync(id, BluetoothCacheMode::Cached)?
        .get()?;
    if list.Status()? != GattCommunicationStatus::Success || list.Characteristics()?.Size()? != 1 {
        return Err(err("The phone did not expose media controls."));
    }
    list.Characteristics()?.GetAt(0)
}
fn buffer(b: &[u8]) -> Result<IBuffer> {
    let w = DataWriter::new()?;
    w.WriteBytes(b)?;
    w.DetachBuffer()
}
fn success(s: GattCommunicationStatus) -> Result<()> {
    if s == GattCommunicationStatus::Success {
        Ok(())
    } else {
        Err(err("Phone media request failed."))
    }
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
    )?;
    Ok(watch)
}
fn request(s: &GattDeviceService, signal: bool, cancel: &dyn Fn() -> bool) -> Result<()> {
    let (tx, rx) = mpsc::channel();
    let remote = char_for(s, REMOTE)?;
    let update = char_for(s, UPDATE)?;
    let _commands = observe(&remote, true, tx.clone())?;
    let _updates = observe(&update, false, tx)?;
    success(
        update
            .WriteValueWithOptionAsync(&buffer(&[0, 1])?, GattWriteOption::WriteWithResponse)?
            .get()?,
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
        success(
            remote
                .WriteValueWithOptionAsync(&buffer(&[1])?, GattWriteOption::WriteWithResponse)?
                .get()?,
        )?;
    }
    Err(err("Phone pause unconfirmed."))
}
pub fn pause(path: &Path, setup: Option<&str>, signal: bool, cancel: &dyn Fn() -> bool) -> Res<()> {
    if setup.is_none() && !path.exists() {
        return Ok(());
    }
    let expected = match setup {
        Some(s) => s.as_bytes().to_vec(),
        None => crypt(false, &fs::read(path).map_err(|e| e.to_string())?)?,
    };
    let (id, _) = candidate()?;
    if id.as_bytes() != expected {
        return Err("Phone identity changed. Check iPhone priority.".into());
    }
    let access = || -> Result<()> {
        let svc = GattDeviceService::FromIdAsync(&id.as_str().into())?.get()?;
        let result = request(&svc, signal, cancel);
        svc.Close()?;
        result
    };
    access().map_err(|e| e.to_string())?;
    if setup.is_some() {
        save(path, &crypt(true, &expected)?)?
    }
    Ok(())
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
