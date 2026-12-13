// SPDX-License-Identifier: MIT
//! Bluetooth SIG Generic Media Control Service. The service is optional on
//! phones. Never send an Apple opcode here: 0x01 would start playback.
use super::*;

const fn assigned(id: u16) -> GUID {
    GUID::from_u128(((id as u128) << 96) | 0x0000_1000_8000_00805F9B34FB)
}
pub(super) const SERVICE: GUID = assigned(0x1849);
const STATE: GUID = assigned(0x2ba3);
const CONTROL: GUID = assigned(0x2ba4);
const SUPPORTED: GUID = assigned(0x2ba5);
const PAUSE: u8 = 0x02;

fn read(c: &GattCharacteristic) -> Result<Vec<u8>> {
    let r = c.ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached)?.get()?;
    success(r.Status()?, "Media control read")?;
    let reader = DataReader::FromBuffer(&r.Value()?)?;
    let size = reader.UnconsumedBufferLength()?;
    if size > 4 { return Err(err("Unexpected media control value.")); }
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}
fn supports_pause(bytes: &[u8]) -> bool {
    <[u8;4]>::try_from(bytes).is_ok_and(|b| u32::from_le_bytes(b) & 2 != 0)
}
fn state(bytes: &[u8]) -> Result<Option<Playback>> {
    match bytes {
        [0] => Ok(None), // Inactive, not a Pause acknowledgement.
        [1] => Ok(Some(Playback::Playing)),
        [2] => Ok(Some(Playback::Paused)),
        [3] => Ok(Some(Playback::Seeking)),
        _ => Err(err("Invalid Bluetooth media state.")),
    }
}
fn pause_result(bytes: &[u8]) -> Result<bool> {
    match bytes {
        [PAUSE, 1] => Ok(true),
        [PAUSE, _] => Err(err("The device declined Pause.")),
        [_, _] => Ok(false), // A response for another opcode.
        _ => Err(err("Invalid Bluetooth media response.")),
    }
}
fn controls(s: &GattDeviceService) -> Result<(GattCharacteristic, GattCharacteristic)> {
    let control = char_for(s, CONTROL)?;
    let flags = control.CharacteristicProperties()?;
    if !flags.contains(GattCharacteristicProperties::Notify | GattCharacteristicProperties::Write)
        || !supports_pause(&read(&char_for(s, SUPPORTED)?)?) {
        return Err(err("This device does not offer Bluetooth Pause."));
    }
    Ok((control, char_for(s, STATE)?))
}
pub(super) fn check(s: &GattDeviceService) -> Result<()> {
    let (_, current) = controls(s)?;
    state(&read(&current)?)?;
    Ok(())
}
pub(super) fn request(s: &GattDeviceService, intent: Intent, live: &dyn Fn() -> bool,
                      cancel: &dyn Fn() -> bool, attempted: &mut bool) -> Result<bool> {
    let (cp, current) = controls(s)?;
    if cancel() { return Err(err("Stopped.")); }
    let decide = || -> Result<Decision> {
        let playing = state(&read(&current)?)?.unwrap_or(Playback::Paused);
        Ok(choose(intent, playing, Some(true), live()))
    };
    match decide()? {
        Decision::Take => return Ok(true),
        Decision::Yield => return Ok(false),
        Decision::Pause => (),
        _ => return Err(err("Pause unavailable.")),
    }
    let (tx, rx) = mpsc::channel();
    let _watch = observe(&cp, true, tx)?;
    // Recheck both players after subscribing. Drop stale opcode responses.
    let next = decide()?;
    if next != Decision::Pause { return Ok(next == Decision::Take); }
    while rx.try_recv().is_ok() {}
    if cancel() || *attempted { return Err(err("Stopped.")); }
    *attempted = true;
    success(cp.WriteValueWithOptionAsync(&buffer(&[PAUSE])?,
        GattWriteOption::WriteWithResponse)?.get()?, "Bluetooth Pause")?;
    let deadline = Instant::now() + Duration::from_millis(2300);
    while Instant::now() < deadline && !cancel() {
        match rx.recv_timeout(Duration::from_millis(35)) {
            Ok((_, bytes)) if pause_result(&bytes)? => {
                // A command response alone does not confirm the final state.
                if cancel() { return Err(err("Stopped.")); }
                return Ok(state(&read(&current)?)? == Some(Playback::Paused));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
    }
    Err(err(if cancel() { "Stopped." } else { "The device did not confirm Pause." }))
}
