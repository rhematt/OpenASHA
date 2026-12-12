// SPDX-License-Identifier: MIT
use crate::{
    phone,
    store::{self, Res},
};
use asha_audio::Audio;
use asha_transport::Session;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering::SeqCst},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};

extern "C" {
    fn oa_radio_remove() -> i32;
    fn oa_radio_check() -> i32;
    fn oa_radio_start() -> i32;
    fn oa_radio_heartbeat() -> i32;
    fn oa_radio_stop() -> i32;
    fn oa_radio_setup() -> i32;
    fn oa_radio_restore() -> i32;
}
extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
    fn timeEndPeriod(ms: u32) -> u32;
}
fn radio(code: i32) -> Res<()> {
    match code {
        0 => Ok(()),
        170 | 1056 => Err("Another listener has the radio. Stop it and try again.".into()),
        2 | 1060 => Err("Open Settings, then Setup and recovery to prepare this PC.".into()),
        4319 => Err("Bluetooth is busy (4319). Check Phone Link and other Bluetooth apps.".into()),
        1306 => Err("This is the stable helper. Leave it installed for the original app.".into()),
        1223 => Err("The Windows approval request was cancelled.".into()),
        c => Err(format!("Bluetooth error {c}. Check Setup and recovery.")),
    }
}
#[derive(Clone)]
pub enum Job {
    Listen(String, bool, bool),
    Scan,
    Enroll(String, String),
    Probe,
    Setup,
    Uninstall,
    Restore,
    FindPhone,
    Pin(String),
}
#[derive(Clone, Default)]
pub struct Stats {
    pub sent: [u64; 2],
    pub missed: [u64; 2],
    pub active: [u64; 2],
    pub input: u16,
    pub output: [u16; 2],
    pub gaps: u32,
    pub empty: u32,
    pub dropped: u32,
    pub longest: u128,
    pub start_ms: u128,
}
pub enum Event {
    Stats(Stats),
    Message(String),
    Ready(bool, bool),
    Released(String),
    Phone(String, String),
    Done(Res<()>),
}
pub struct Run {
    pub job: Job,
    pub cmd: Arc<Commands>,
    pub rx: mpsc::Receiver<Event>,
}
pub struct Commands {
    pub stop: AtomicBool,
    pub release: AtomicBool,
    pub volume: AtomicU8,
    failed: AtomicBool,
}
impl Commands {
    fn cancelled(&self) -> bool {
        self.stop.load(SeqCst) || self.failed.load(SeqCst)
    }
    fn level(&self) -> u8 {
        self.volume.load(SeqCst)
    }
}
type Tx = mpsc::Sender<Event>;
fn msg(tx: &Tx, s: &str) {
    let _ = tx.send(Event::Message(s.into()));
}
fn wait(ms: u64) {
    thread::sleep(Duration::from_millis(ms))
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
struct Lease(Option<(mpsc::Sender<()>, thread::JoinHandle<()>)>);
impl Lease {
    fn take(cmd: &Arc<Commands>) -> Res<Self> {
        radio(unsafe { oa_radio_start() })?;
        let (tx, rx) = mpsc::channel();
        let cmd = cmd.clone();
        let pulse = thread::Builder::new()
            .name("radio-heartbeat".into())
            .spawn(move || {
                while let Err(mpsc::RecvTimeoutError::Timeout) =
                    rx.recv_timeout(Duration::from_secs(3))
                {
                    if unsafe { oa_radio_heartbeat() } != 0 {
                        cmd.failed.store(true, SeqCst);
                        break;
                    }
                }
            })
            .map_err(|e| {
                unsafe { oa_radio_stop() };
                e.to_string()
            })?;
        Ok(Self(Some((tx, pulse))))
    }
    fn restore(&mut self) -> Res<()> {
        if let Some((stop, pulse)) = self.0.take() {
            let _ = stop.send(());
            let _ = pulse.join();
            let rc = unsafe { oa_radio_stop() };
            if rc != 0 {
                return Err(format!(
                    "Windows Bluetooth restoration failed ({rc}). Open Setup and recovery."
                ));
            }
        }
        Ok(())
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
fn with_radio(
    cmd: &Arc<Commands>,
    tx: &Tx,
    action: impl FnOnce(&mut Session) -> Res<()>,
) -> Res<()> {
    if cmd.cancelled() {
        return Ok(());
    }
    msg(tx, "Starting Bluetooth…");
    let mut lease = Lease::take(cmd)?;
    let result = if cmd.cancelled() {
        Ok(())
    } else {
        Session::open().and_then(|mut link| action(&mut link))
    };
    msg(tx, "Restoring Windows Bluetooth…");
    lease.restore()?;
    if cmd.failed.load(SeqCst) {
        return Err("Lost contact with the Bluetooth helper.".into());
    }
    if cmd.cancelled() {
        return Ok(());
    }
    result
}
struct Precision(bool);
impl Drop for Precision {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                timeEndPeriod(1);
            }
        }
    }
}
fn stream(
    link: &mut Session,
    audio: &mut Audio,
    cmd: &Commands,
    tx: &Tx,
    played: &mut bool,
) -> Res<()> {
    let _precision = Precision(unsafe { timeBeginPeriod(1) } == 0);
    let mut sequence = 0u8;
    let mut quiet = 0;
    let mut live = false;
    let mut revision = link.revision();
    let mut stats = Stats::default();
    let mut last_packet = None::<Instant>;
    let mut streaming = None;
    let mut message = |s: &str| msg(tx, s);
    let _ = tx.send(Event::Ready(false, link.mono()));
    audio.reset_encoder();
    while !cmd.cancelled() && !cmd.release.load(SeqCst) {
        if let Err(e) = link.pump_until(&mut message, &|| {
            cmd.cancelled() || cmd.release.load(SeqCst)
        }) {
            if cmd.cancelled() || cmd.release.load(SeqCst) {
                break;
            }
            return Err(e);
        }
        if revision != link.revision() {
            revision = link.revision();
            audio.reset_encoder();
            live = false;
            streaming = None;
            quiet = 0;
            let _ = tx.send(Event::Ready(false, link.mono()));
        }
        audio.set_mono(link.mono());
        let Some(frame) = audio.poll(cmd.level(), &mut message)? else {
            wait(2);
            continue;
        };
        if !live {
            if !frame.audible {
                quiet += 1;
                if quiet == 400 && audio.muted_player() {
                    msg(tx, "Player muted · Check Volume mixer")
                }
                continue;
            }
            let start = Instant::now();
            link.start(cmd.level())?;
            stats.start_ms = start.elapsed().as_millis();
            audio.after_start();
            last_packet = None;
            sequence = 0;
            live = true;
        }
        quiet = if frame.audible { 0 } else { quiet + 1 };
        if quiet >= 400 {
            link.stop()?;
            live = false;
            streaming = None;
            let _ = tx.send(Event::Stats(stats.clone()));
            *played = false;
            quiet = 0;
            audio.reset_encoder();
            let _ = tx.send(Event::Ready(false, link.mono()));
            continue;
        }
        if !audio.guard_ok() {
            return Err("Speaker protection was interrupted.".into());
        }
        link.attenuation(frame.attenuation)?;
        let previous = link.sent();
        link.send(sequence, &frame.left, &frame.right)?;
        let now = Instant::now();
        if let Some(last) = last_packet {
            stats.longest = stats.longest.max((now - last).as_millis())
        }
        last_packet = Some(now);
        stats.sent = link.sent();
        stats.missed = link.missed();
        stats.input = stats.input.max(frame.input_peak);
        stats.empty += frame.underrun as u32;
        stats.gaps = stats.gaps.saturating_add(frame.discontinuities);
        stats.dropped = stats.dropped.saturating_add(frame.dropped);
        for (i, before) in previous.iter().enumerate() {
            if stats.sent[i] > *before && frame.output_peaks[i] > 0 {
                stats.output[i] = stats.output[i].max(frame.output_peaks[i]);
                stats.active[i] += 1;
            }
        }
        let mono = link.mono();
        let progressed = [stats.sent[0] > previous[0], stats.sent[1] > previous[1]];
        if (progressed[0] && progressed[1]) || (mono && (progressed[0] || progressed[1])) {
            *played = true;
            if streaming != Some(mono) {
                streaming = Some(mono);
                let _ = tx.send(Event::Ready(true, mono));
            }
        }
        if sequence % 25 == 0 {
            let _ = tx.send(Event::Stats(stats.clone()));
        }
        if sequence % 4 == 0 {
            msg(tx, &format!("METER {} {}", frame.peaks[0], frame.peaks[1]));
        }
        sequence = sequence.wrapping_add(1);
    }
    if live && !cmd.failed.load(SeqCst) {
        link.stop()?
    }
    let _ = tx.send(Event::Stats(stats));
    Ok(())
}
fn listen(
    root: &Path,
    key: &str,
    wait_audio: bool,
    startup: bool,
    cmd: &Arc<Commands>,
    tx: &Tx,
) -> Res<()> {
    let files = store::files(root, key)?;
    if !files[0].is_file() || !files[1].is_file() {
        return Err("Choose a complete saved pair.".into());
    }
    Session::validate_pair(root, key)?;
    let began = Instant::now();
    loop {
        if cmd.cancelled() {
            return Ok(());
        }
        match radio(unsafe { oa_radio_check() }).and_then(|_| asha_audio::probe()) {
            Ok(()) => break,
            Err(_) if startup && began.elapsed() < Duration::from_secs(20) => {
                msg(tx, "Waiting for Windows audio and Bluetooth…");
                wait(500)
            }
            Err(e) => return Err(e),
        }
    }
    if cmd.cancelled() {
        return Ok(());
    }
    let pin = root.join("phone-media.dpapi");
    let mut audio = Audio::open(cmd.level().min(30))?;
    let mut signal = wait_audio;
    if wait_audio {
        msg(tx, "Waiting for Windows audio");
        while !cmd.cancelled() {
            if audio
                .poll(cmd.level(), &mut |s| msg(tx, s))?
                .is_some_and(|f| f.audible)
            {
                break;
            }
            wait(5);
        }
    }
    while !cmd.cancelled() {
        let mut played = false;
        let mut paused = false;
        let mut reason = "Released to phone".to_string();
        if pin.is_file() {
            msg(tx, "Checking iPhone playback…")
        }
        if let Err(e) = phone::pause(&pin, None, signal, &|| cmd.cancelled()) {
            reason = format!("Phone pause unconfirmed. {e}");
            cmd.release.store(true, SeqCst);
        }
        if !cmd.cancelled() && !cmd.release.load(SeqCst) {
            let result = with_radio(cmd, tx, |link| {
                link.connect(root, key, &mut |s| msg(tx, s), &|| cmd.cancelled())?;
                let result = stream(link, &mut audio, cmd, tx, &mut played);
                if let Err(ref e) = result {
                    if e.starts_with("Both aids disconnected") || e.starts_with("Aids busy") {
                        cmd.release.store(true, SeqCst);
                    }
                }
                if cmd.release.load(SeqCst) && played && !cmd.cancelled() {
                    paused = phone::pause_pc()
                }
                result
            });
            if let Err(e) = result {
                if !e.starts_with("Both aids disconnected") && !e.starts_with("Aids busy") {
                    return Err(e);
                }
                cmd.release.store(true, SeqCst);
                reason = e
            }
        }
        if cmd.cancelled() || !cmd.release.load(SeqCst) {
            break;
        }
        if played && !paused {
            reason = "Released. Pause the Windows player manually.".into()
        }
        let _ = tx.send(Event::Released(reason));
        let mut watcher = if pin.is_file() {
            phone::Player::watch(paused)
        } else {
            None
        };
        signal = false;
        while cmd.release.load(SeqCst) && !cmd.cancelled() {
            let _ = audio.poll(cmd.level(), &mut |s| msg(tx, s))?;
            if watcher.as_mut().is_some_and(|w| w.requested()) {
                signal = true;
                cmd.release.store(false, SeqCst);
                break;
            }
            wait(60);
        }
        if !cmd.cancelled() {
            msg(tx, "Resuming on PC…")
        }
    }
    Ok(())
}
fn run(job: &Job, root: &Path, cmd: &Arc<Commands>, tx: &Tx) -> Res<()> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
    let _apt = Apartment;
    match job {
        Job::Listen(key, delay, auto) => listen(root, key, *delay, *auto, cmd, tx),
        Job::Uninstall => radio(unsafe { oa_radio_remove() }),
        Job::Setup => radio(unsafe { oa_radio_setup() }),
        Job::Restore => radio(unsafe { oa_radio_restore() }),
        Job::Probe => {
            radio(unsafe { oa_radio_check() })?;
            asha_audio::probe()
        }
        Job::FindPhone => {
            let (id, name) = phone::candidate()?;
            let _ = tx.send(Event::Phone(id, name));
            Ok(())
        }
        Job::Pin(id) => phone::pause(&root.join("phone-media.dpapi"), Some(id), false, &|| {
            cmd.cancelled()
        }),
        Job::Scan => with_radio(cmd, tx, |link| {
            link.scan(&mut |s| msg(tx, s), &|| cmd.cancelled())
        }),
        Job::Enroll(key, _) => {
            store::files(root, key)?;
            with_radio(cmd, tx, |link| {
                link.enroll(root, key, &mut |s| msg(tx, s), &|| cmd.cancelled())
            })
        }
    }
}
impl Run {
    pub fn start(job: Job, root: PathBuf, level: u8) -> Res<Self> {
        let (tx, rx) = mpsc::channel();
        let cmd = Arc::new(Commands {
            stop: false.into(),
            release: false.into(),
            failed: false.into(),
            volume: level.min(30).into(),
        });
        let control = cmd.clone();
        let request = job.clone();
        thread::Builder::new()
            .name("OpenASHA playback".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(|| run(&request, &root, &control, &tx))
                    .unwrap_or_else(|_| {
                        Err("Listener failed. Check Bluetooth before reconnecting.".into())
                    });
                let _ = tx.send(Event::Done(result));
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { job, cmd, rx })
    }
}
