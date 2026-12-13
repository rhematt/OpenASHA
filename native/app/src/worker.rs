// SPDX-License-Identifier: MIT
use crate::{
    handoff::{use_remote, Intent},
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
    fn oa_radio_stranded() -> i32;
    fn oa_radio_recover() -> i32;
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
        4319 => Err("Windows Bluetooth is unavailable (4319). Open Help → Setup and recovery.".into()),
        1306 => Err("An earlier version installed this helper. See the user guide for removal steps.".into()),
        1223 => Err("The Windows approval request was cancelled.".into()),
        c => Err(format!("Bluetooth error {c}. Check Setup and recovery.")),
    }
}
pub fn recover_radio() -> i32 {
    unsafe { oa_radio_recover() }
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
    CheckPhone,
    Pin(String, String),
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
    pub mmcss: bool,
    pub precise: bool,
    pub guard_ms: u64,
    pub rechecks: u32,
    pub late: u32,
    pub mono_frames: u32,
}
#[derive(Clone, Copy)]
pub struct ReleaseTiming {
    pub links_ms: u128,
    pub pause_ms: Option<u128>,
    pub restore_ms: u128,
}
pub enum Event {
    Timing(ReleaseTiming),
    Stats(Stats),
    Message(String),
    Ready(bool, bool),
    Released(String),
    PhoneBlocked(String),
    Remotes(Vec<(String, String)>),
    Checked(String),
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
    pub direct_once: AtomicBool,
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
    action: impl FnOnce(Session) -> Res<()>,
) -> Res<()> {
    if cmd.cancelled() {
        return Ok(());
    }
    msg(tx, "Starting Bluetooth…");
    let mut lease = Lease::take(cmd)?;
    let result = if cmd.cancelled() {
        Ok(())
    } else {
        Session::open().and_then(action)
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
    let priority = asha_audio::AudioPriority::enter();
    let _precision = Precision(unsafe { timeBeginPeriod(1) } == 0);
    audio.reset_metrics();
    let mut stats = Stats { mmcss: priority.active(), ..Stats::default() };
    let result = stream_loop(link, audio, cmd, tx, played, &mut stats);
    // Preserve the terminal sample even when a guard, transport or capture
    // error returns before the next periodic UI snapshot.
    (stats.precise, stats.guard_ms, stats.rechecks) = audio.timing();
    stats.sent = link.sent();
    stats.missed = link.missed();
    let _ = tx.send(Event::Stats(stats));
    result
}
fn stream_loop(
    link: &mut Session,
    audio: &mut Audio,
    cmd: &Commands,
    tx: &Tx,
    played: &mut bool,
    stats: &mut Stats,
) -> Res<()> {
    let mut sequence = 0u8;
    let mut quiet = 0;
    let mut live = false;
    let mut revision = link.revision();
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
            audio.wait_for_frame()?;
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
        link.attenuation(frame.attenuation)?;
        audio.verify_output()?;
        if cmd.cancelled() || cmd.release.load(SeqCst) {
            break;
        }
        let previous = link.sent();
        link.send(sequence, &frame.left, &frame.right)?;
        let now = Instant::now();
        audio.sent(now);
        if let Some(last) = last_packet {
            if now - last >= Duration::from_millis(30) {
                stats.late = stats.late.saturating_add(1);
            }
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
        stats.mono_frames = stats.mono_frames.saturating_add(mono as u32);
        let progressed = [stats.sent[0] > previous[0], stats.sent[1] > previous[1]];
        if (progressed[0] && progressed[1]) || (mono && (progressed[0] || progressed[1])) {
            *played = true;
            if streaming != Some(mono) {
                streaming = Some(mono);
                let _ = tx.send(Event::Ready(true, mono));
            }
        }
        if sequence % 25 == 0 {
            (stats.precise, stats.guard_ms, stats.rechecks) = audio.timing();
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
    Ok(())
}
fn direct_request(blocked: bool, manual: bool, automatic: bool) -> bool {
    blocked && manual && !automatic
}
// No Bluetooth, WASAPI or WinRT object crosses threads. This task has one
// purpose: pause an unambiguous player, or observe an idle baseline while
// the owner closes ASHA and returns the adapter to Windows.
fn release_player(played: bool, cmd: Arc<Commands>) -> (bool, bool, Option<u128>) {
    let start = Instant::now();
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return (false, false, None);
    }
    let _apartment = Apartment;
    if cmd.cancelled() { return (false, false, None); }
    if !played { return (false, phone::pc_idle(), None); }
    let paused = phone::pause_pc();
    (paused, paused, paused.then(|| start.elapsed().as_millis()))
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
    let mut recovered = false;
    loop {
        if cmd.cancelled() {
            return Ok(());
        }
        let check = unsafe { oa_radio_check() };
        if check == 4319 && !recovered && unsafe { oa_radio_stranded() } == 0 {
            if cmd.cancelled() {
                return Ok(());
            }
            msg(tx, "Restoring Windows Bluetooth after an interrupted session…");
            match recover_radio() {
                0 => recovered = true,
                1306 => return Err("Bluetooth recovery needs the updated radio helper. Use Help → Setup and recovery → Restore Bluetooth.".into()),
                code => return Err(format!("Bluetooth recovery failed ({code}). Use Help → Setup and recovery → Restore Bluetooth.")),
            }
            continue;
        }
        match radio(check).and_then(|_| asha_audio::probe()) {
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
    let options = store::Options::load(root);
    let follow_apps = !options.media_only;
    let saved = pin.is_file();
    let remote = use_remote(options.pause_phone, saved, false);
    let mut intent = if startup { Intent::SignIn } else { Intent::Connect };
    let mut direct = false;
    // On automatic launch, an existing phone user may already be listening.
    // Wait for local playback before asking the aids for a media channel.
    if crate::handoff::wait_for_audio(wait_audio, startup, remote, options.immediate) {
        msg(tx, "Waiting for Windows audio");
        let mut player = phone::Player::watch(false, true);
        while !cmd.cancelled() {
            if let Some(frame) = audio.poll(cmd.level(), &mut |s| msg(tx, s))? {
                if let Some(source) = player.requested(follow_apps && frame.audible, || audio.app_audio()) {
                    intent = source;
                    break;
                }
            }
            wait(10);
        }
    }
    while !cmd.cancelled() {
        let mut played = false;
        let mut paused = false;
        let mut reason = String::new();
        let mut watcher = None;
        let mut blocked = false;
        cmd.direct_once.store(false, SeqCst);
        if use_remote(options.pause_phone, saved, direct) {
            msg(tx, "Checking remote playback…");
            let live = || match intent {
                Intent::Connect => true,
                Intent::AppAudio => follow_apps && audio.app_audio(),
                Intent::SignIn => false,
                Intent::Play => phone::pc_playing(),
            };
            // Baseline before remote access. An already-playing Windows session
            // on login is not a new Play, but one starting during discovery is.
            if intent == Intent::SignIn {
                watcher = Some(phone::Player::watch(false, false));
            }
            match phone::pause(&pin, intent, &live, &|| cmd.cancelled()) {
                Ok(true) => {}
                Ok(false) => {
                    cmd.release.store(true, SeqCst);
                }
                Err(e) => {
                    reason = e;
                    blocked = true;
                    cmd.release.store(true, SeqCst);
                }
            }
        }
        if !cmd.cancelled() && !cmd.release.load(SeqCst) {
            watcher = None;
            let mut player = None;
            let mut closed = None;
            let result = with_radio(cmd, tx, |mut link| {
                let result = link.connect(root, key, &mut |s| msg(tx, s), &|| cmd.cancelled())
                    .and_then(|_| stream(&mut link, &mut audio, cmd, tx, &mut played));
                if let Err(ref e) = result {
                    if e.starts_with("Both aids disconnected") || e.starts_with("Aids busy") {
                        cmd.release.store(true, SeqCst);
                    }
                }
                if cmd.release.load(SeqCst) && !cmd.cancelled() {
                    let began = Instant::now();
                    let control = Arc::clone(cmd);
                    player = thread::Builder::new().name("OpenASHA player release".into())
                        .spawn(move || release_player(played, control)).ok();
                    // Do not wait for a media player or session manager before
                    // closing either channel. The radio lease is still live.
                    drop(link);
                    closed = Some((began.elapsed().as_millis(), Instant::now()));
                }
                result
            });
            if let Some((links_ms, restoring)) = closed {
                let restore_ms = restoring.elapsed().as_millis();
                let (confirmed, idle, pause_ms) = match player {
                    Some(job) => job.join().unwrap_or((false, false, None)),
                    None => release_player(played, Arc::clone(cmd)),
                };
                paused = confirmed;
                let _ = tx.send(Event::Timing(ReleaseTiming { links_ms, pause_ms, restore_ms }));
                if !cmd.cancelled() {
                    watcher = Some(phone::Player::watch(idle, false));
                }
            }
            if let Err(e) = result {
                if !e.starts_with("Both aids disconnected") && !e.starts_with("Aids busy") {
                    return Err(e);
                }
                cmd.release.store(true, SeqCst);
                if e.starts_with("Aids busy") { reason = e; }
            }
        }
        if cmd.cancelled() || !cmd.release.load(SeqCst) {
            break;
        }
        if played && !paused && phone::pc_playing() {
            reason = "Pause Windows media manually.".into()
        }
        let _ = tx.send(if blocked { Event::PhoneBlocked(reason) } else { Event::Released(reason) });
        if watcher.is_none() {
            watcher = Some(phone::Player::watch(paused, false));
        }
        intent = Intent::Connect;
        while cmd.release.load(SeqCst) && !cmd.cancelled() {
            if let Some(frame) = audio.poll(cmd.level(), &mut |s| msg(tx, s))? {
                if let Some(source) = watcher.as_mut().and_then(|w|
                    w.requested(follow_apps && frame.audible, || audio.app_audio())) {
                    if cmd.release.compare_exchange(true, false, SeqCst, SeqCst).is_ok() {
                        intent = source;
                        break;
                    }
                }
            }
            wait(10);
        }
        direct = direct_request(blocked, cmd.direct_once.swap(false, SeqCst), intent != Intent::Connect);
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
            let items = phone::candidates(&|| cmd.cancelled())?;
            let _ = tx.send(Event::Remotes(items));
            Ok(())
        }
        Job::CheckPhone => {
            let name = phone::check(&root.join("phone-media.dpapi"))?;
            let _ = tx.send(Event::Checked(name));
            Ok(())
        }
        Job::Pin(id, name) => phone::pin(&root.join("phone-media.dpapi"), id, name, &|| cmd.cancelled()),
        Job::Scan => with_radio(cmd, tx, |mut link| {
            link.scan(&mut |s| msg(tx, s), &|| cmd.cancelled())
        }),
        Job::Enroll(key, _) => {
            store::files(root, key)?;
            with_radio(cmd, tx, |mut link| {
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
            direct_once: false.into(),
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
