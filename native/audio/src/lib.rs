// SPDX-License-Identifier: MIT
//! Thread-bound Windows loopback and stereo ASHA encoding.
//! The guard runs in a second instance of the application, with no access
//! to the hearing-aid keys. Dispatch --audio-guard before starting the GUI.
mod dsp;
mod timing;
use timing::{Cadence, MuteWatch, FRESH_MS};

use std::{
    ffi::c_void,
    io::{Read, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    process::{Child, Command, Stdio},
    ptr::NonNull,
    thread,
    time::{Duration, Instant},
};

const BLOCK: Duration = Duration::from_millis(20);
const READY: u8 = 0xfe;
const PROTECTED: u8 = 0xfd;
const RECORD: usize = 9;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

extern "C" {
    fn oa_open(ctx: *mut *mut c_void, probe: i32) -> i32;
    fn oa_start(ctx: *mut c_void) -> i32;
    fn oa_tag(ctx: *mut c_void) -> u64;
    fn oa_muted_player(ctx: *mut c_void) -> i32;
    fn oa_app_audio(ctx: *mut c_void) -> i32;
    fn oa_drain(ctx: *mut c_void, due: i32) -> i32;
    fn oa_read(ctx: *mut c_void, block: *mut i16, dropped: *mut u32, gaps: *mut u32) -> i32;
    fn oa_recover(ctx: *mut c_void) -> i32;
    fn oa_close(ctx: *mut c_void);
    fn oa_guard() -> i32;
    fn oa_pending(pipe: *mut c_void) -> i32;
    fn oa_ticks() -> u64;
    fn oa_verify_mute(ctx: *mut c_void) -> i32;
    fn oa_precise(ctx: *mut c_void) -> i32;
    fn oa_wait_audio(ctx: *mut c_void, micros: u32) -> i32;
    fn oa_audio_priority() -> *mut c_void;
    fn oa_audio_revert(task: *mut c_void);
}

/// MMCSS registration must be released on the thread that acquired it.
pub struct AudioPriority(*mut c_void);
impl AudioPriority {
    pub fn enter() -> Self { Self(unsafe { oa_audio_priority() }) }
    pub fn active(&self) -> bool { !self.0.is_null() }
}
impl Drop for AudioPriority {
    fn drop(&mut self) { unsafe { oa_audio_revert(self.0) } }
}

fn ticks() -> u64 { unsafe { oa_ticks() } }

fn check(hr: i32, message: &str) -> Result<(), String> {
    match hr as u32 {
        0x800704b0 => Err("Select the built-in speakers as the default Windows output.".into()),
        0x88890004 => Err("Windows audio output changed. Reconnect to use the speakers.".into()),
        0x80010106 => Err("Open audio on a dedicated multithreaded worker.".into()),
        _ if hr < 0 => Err(format!("{message} (0x{hr:08X})")),
        _ => Ok(()),
    }
}

// Keep all IAudioClient and COM operations on the worker that opened them.
struct Host(NonNull<c_void>);
impl Host {
    fn new(probe: bool) -> Result<Self, String> {
        let mut ptr = std::ptr::null_mut();
        // SAFETY: only successful initialisation returns an owned host.
        check(
            unsafe { oa_open(&mut ptr, probe.into()) },
            "Cannot open Windows audio",
        )?;
        NonNull::new(ptr)
            .map(Self)
            .ok_or_else(|| "No Windows audio client".into())
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // SAFETY: the unique host is released here on its owning thread.
        unsafe { oa_close(self.0.as_ptr()) }
    }
}

/// Verify the speaker type and start/stop a loopback stream that includes
/// only this process tree. No speaker changes or sample reads are performed.
pub fn probe() -> Result<(), String> {
    Host::new(true).map(drop)
}

/// The child rejects console input and an invalid pipe handshake.
pub fn guard_main() -> i32 {
    // SAFETY: the guard accesses only OS standard handles and its own COM state.
    unsafe { oa_guard() }
}

struct Guard {
    child: Child,
    requested: u8,
    actual: u8,
    armed: bool,
    watch: MuteWatch,
    pending: Option<u8>,
}

impl Guard {
    fn spawn(initial: u8) -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        let child = Command::new(program)
            .arg("--audio-guard")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Cannot start speaker protection. {e}"))?;
        Ok(Self {
            child,
            requested: initial,
            actual: initial,
            armed: false,
            watch: MuteWatch::default(),
            pending: None,
        })
    }

    fn write(&mut self, data: &[u8]) -> Result<(), String> {
        self.child
            .stdin
            .as_mut()
            .ok_or("Speaker control is closed")?
            .write_all(data)
            .map_err(|_| "Speaker control stopped. Check Windows output.".into())
    }

    fn read(&mut self, handshake: bool) -> Result<Option<u8>, String> {
        let pipe = self
            .child
            .stdout
            .as_mut()
            .ok_or("No speaker control channel")?;
        // SAFETY: the pipe handle is borrowed for a nonblocking availability check.
        let available = unsafe { oa_pending(pipe.as_raw_handle()) };
        if available < 0 {
            return Err("Speaker protection stopped. Check Windows output.".into());
        }
        // Do not consume a partial write. PeekNamedPipe reports bytes,
        // including the tail of a record that may still be arriving.
        let records = available as usize / RECORD;
        if records == 0 {
            return Ok(None);
        }
        let mut data = [0u8; RECORD * 512];
        let len = if handshake { RECORD } else { records.min(512) * RECORD };
        pipe.read_exact(&mut data[..len])
            .map_err(|_| "Speaker control closed")?;
        decode_records(&data[..len], handshake, ticks(), &mut self.watch)
    }

    fn handshake(&mut self, host: &Host) -> Result<(), String> {
        let mut message = [0; 13];
        message[..4].copy_from_slice(b"OAG2");
        message[4] = self.actual;
        // SAFETY: the host is live and owns the endpoint identifier.
        message[5..].copy_from_slice(&unsafe { oa_tag(host.0.as_ptr()) }.to_le_bytes());
        self.write(&message)?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(8) {
            if let Some(status) = self.read(true)? {
                if status == READY {
                    self.armed = true;
                    return Ok(());
                }
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        Err("Could not confirm speaker mute. Check Windows audio.".into())
    }

    fn ensure(&mut self, host: &Host) -> Result<(), String> {
        if !matches!(self.child.try_wait(), Ok(None)) {
            return Err("Speaker protection exited. Check Windows output.".into());
        }
        self.watch.ensure(ticks(), || {
            // Use the parent's original endpoint, only on a missed heartbeat.
            check(unsafe { oa_verify_mute(host.0.as_ptr()) }, "Speaker mute not confirmed")?;
            if !matches!(self.child.try_wait(), Ok(None)) {
                return Err("Speaker protection exited during verification.".into());
            }
            Ok(ticks())
        })
    }

    fn update(&mut self, host: &Host, volume: u8, notify: &mut dyn FnMut(&str)) -> Result<(), String> {
        let reported = self.read(false)?.or(self.pending.take());
        self.ensure(host)?;
        // A delayed UI acknowledgement should not overwrite a newer hardware
        // volume change that arrived during the same polling interval.
        if volume == self.actual {
            self.requested = volume;
        }
        if volume != self.requested {
            self.requested = volume;
            self.actual = volume;
            self.write(&[volume])?;
        } else if let Some(value) = reported {
            self.actual = value;
            notify(&format!("LEVEL {value}"));
        }
        Ok(())
    }

    fn finish(&mut self, host: &Host) {
        // EOF reaches the guard even when the parent terminates unexpectedly.
        drop(self.child.stdin.take());
        let start = Instant::now();
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) if matches!(status.code(), Some(0 | 5)) => return,
                Ok(Some(status)) if !self.armed && matches!(status.code(), Some(2 | 3)) => return,
                Ok(None) if start.elapsed() < Duration::from_secs(3) => {
                    thread::sleep(Duration::from_millis(10));
                }
                Ok(None) => {
                    if self.child.kill().is_ok() {
                        let _ = self.child.wait();
                    }
                    break;
                }
                _ => break,
            }
        }
        // If the guard itself crashed, the parent still has the original
        // endpoint handle and the pre-guard volume and mute snapshot.
        // SAFETY: the host is dropped only after this recovery path.
        if unsafe { oa_recover(host.0.as_ptr()) } < 0 {
            eprintln!("Check speaker mute and volume in Windows Settings.");
        }
    }
}

fn decode_records(data: &[u8], handshake: bool, now: u64, watch: &mut MuteWatch) -> Result<Option<u8>, String> {
    let mut level = None;
    if data.is_empty() || data.len() % RECORD != 0 || (handshake && data.len() != RECORD) {
        return Err("Incomplete speaker control response.".into());
    }
    for item in data.chunks_exact(RECORD) {
        let stamp = u64::from_le_bytes(item[1..].try_into().unwrap());
        match (handshake, item[0]) {
            (true, READY) if now.saturating_sub(stamp) < FRESH_MS => {
                watch.observe(stamp, now)?;
                return Ok(Some(READY));
            }
            (false, PROTECTED) => watch.observe(stamp, now)?,
            (false, v @ 0..=100) => level = Some(v),
            _ => return Err("Unexpected or stale speaker response.".into()),
        }
    }
    Ok(level)
}

/// One 20 ms stereo block. The ASHA transport supplies the common sequence byte.
pub struct Frame {
    pub left: [u8; 160],
    pub right: [u8; 160],
    pub audible: bool,
    pub peaks: [u8; 2],
    pub attenuation: i8,
    /// Absolute PCM16 peak before resampling and gain, including both ears.
    pub input_peak: u16,
    /// Per-ear PCM16 peaks immediately before G.722 encoding.
    pub output_peaks: [u16; 2],
    /// True when the audio engine had no complete block for this deadline.
    pub underrun: bool,
    /// Capture block drops and WASAPI discontinuity flags since the last frame.
    pub dropped: u32,
    pub discontinuities: u32,
}

pub struct Audio {
    host: Host,
    guard: Guard,
    encoder: dsp::Engine,
    mono: bool,
    cadence: Cadence,
}

impl Audio {
    /// Acquire the guard, verify mute, then enable process loopback capture.
    pub fn open(volume: u8) -> Result<Self, String> {
        if volume > 100 {
            return Err("Invalid hearing aid level".into());
        }
        let initial = volume.min(30);
        let host = Host::new(false)?;
        let mut guard = Guard::spawn(initial)?;
        guard.requested = volume;
        let mut audio = Self {
            host,
            guard,
            encoder: dsp::Engine::new(initial),
            mono: false,
            cadence: Cadence::new(Instant::now()),
        };
        audio.guard.handshake(&audio.host)?;
        // SAFETY: the guard has confirmed mute on this exact speaker.
        check(
            unsafe { oa_start(audio.host.0.as_ptr()) },
            "Cannot start Windows audio",
        )?;
        audio.cadence = Cadence::new(Instant::now());
        Ok(audio)
    }

    /// Call on the audio worker, including while idle. Never burst old frames
    /// after a scheduler stall or a long Bluetooth operation.
    pub fn poll(
        &mut self,
        volume: u8,
        notify: &mut dyn FnMut(&str),
    ) -> Result<Option<Frame>, String> {
        if volume > 100 {
            return Err("Invalid hearing aid level".into());
        }
        self.guard.update(&self.host, volume, notify)?;
        let now = Instant::now();
        let deadline = self.cadence.due();
        // SAFETY: the host is live and accessed only on its owning worker.
        check(
            unsafe { oa_drain(self.host.0.as_ptr(), (now >= deadline).into()) },
            "Windows audio stopped",
        )?;
        if now < deadline {
            return Ok(None);
        }
        self.cadence.advance(now);
        let mut pcm = [0i16; 1920];
        let (mut dropped, mut gaps) = (0, 0);
        // SAFETY: oa_read fills exactly 1,920 i16 samples on S_OK. On an
        // underrun S_FALSE leaves the zero block in place. Both counter
        // pointers refer to writable u32 values owned by this call.
        let hr = unsafe {
            oa_read(
                self.host.0.as_ptr(),
                pcm.as_mut_ptr(),
                &mut dropped,
                &mut gaps,
            )
        };
        check(hr, "Windows audio stopped")?;
        let mut frame = self.encoder.encode(&pcm, self.guard.actual, self.mono)?;
        frame.underrun = hr == 1;
        frame.dropped = dropped;
        frame.discontinuities = gaps;
        Ok(Some(frame))
    }

    /// Start acknowledgements can take several connection intervals. Arm
    /// the next deadline from the first send to avoid an immediate doublet.
    pub fn after_start(&mut self) {
        self.cadence = Cadence::new(Instant::now());
    }

    pub fn sent(&mut self, when: Instant) { self.cadence.sent(when); }

    pub fn wait_for_frame(&mut self) -> Result<(), String> {
        let remaining = self.cadence.due().saturating_duration_since(Instant::now());
        let us = remaining.as_micros().min(4_000) as u32;
        check(unsafe { oa_wait_audio(self.host.0.as_ptr(), us) }, "Audio timer failed")
    }

    pub fn timing(&self) -> (bool, u64, u32) {
        (unsafe { oa_precise(self.host.0.as_ptr()) } != 0,
            self.guard.watch.longest_ms, self.guard.watch.checks)
    }

    pub fn reset_metrics(&mut self) {
        self.guard.watch.longest_ms = 0;
        self.guard.watch.checks = 0;
    }

    /// Check again immediately before sending, including after blocking ASHA
    /// operations. A queued notification retains its original verification time.
    pub fn verify_output(&mut self) -> Result<(), String> {
        if let Some(level) = self.guard.read(false)? {
            self.guard.pending = Some(level);
        }
        self.guard.ensure(&self.host)
    }

    /// Start each ASHA sequence at a clean predictor and filter state.
    pub fn reset_encoder(&mut self) {
        self.encoder.reset();
    }

    /// Best-effort hint for a muted player with an active audio signal.
    pub fn muted_player(&self) -> bool {
        // SAFETY: the owning worker holds this live endpoint for the call.
        unsafe { oa_muted_player(self.host.0.as_ptr()) != 0 }
    }

    /// A second check for non-system audio before an automatic handoff.
    pub fn app_audio(&self) -> bool {
        // SAFETY: this worker owns the endpoint for the duration of the call.
        unsafe { oa_app_audio(self.host.0.as_ptr()) != 0 }
    }

    /// Set true for single-aid recovery. Both channels receive the same downmix.
    pub fn set_mono(&mut self, mono: bool) {
        self.mono = mono;
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.guard.finish(&self.host);
    }
}
