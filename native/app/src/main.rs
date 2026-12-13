// SPDX-License-Identifier: MIT
#![windows_subsystem = "windows"]
mod handoff;
mod phone;
mod startup;
mod store;
mod ui;
mod worker;
use std::{collections::BTreeMap, path::PathBuf, sync::atomic::Ordering::SeqCst};
use store::{Options, Pair, Res};
use ui::*;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED};
use worker::{Event, Job, Run};

#[derive(Clone)]
enum View {
    Home,
    Sets,
    Settings,
    New,
    Results,
    Edit(String, String, bool),
    Phone,
    Recovery,
    Details,
}
struct App {
    root: PathBuf,
    pairs: Vec<Pair>,
    selected: String,
    options: Options,
    startup: i32,
    xbox: bool,
    runner: Option<Run>,
    view: View,
    focus: i32,
    volume: u8,
    previous: u8,
    peaks: [u8; 2],
    stats: worker::Stats,
    release_timing: Option<worker::ReleaseTiming>,
    batteries: [Option<u8>; 2],
    signal: [Option<i32>; 2],
    details: [BTreeMap<String, String>; 2],
    status: String,
    info: String,
    error: Option<String>,
    stopping: bool,
    ready: bool,
    released: bool,
    phone_blocked: bool,
    waiting: bool,
    closing: bool,
    can_import: bool,
    found: Vec<(String, String)>,
    remotes: Vec<(String,String)>,
    remote_name: String,
}
impl App {
    fn new(root: PathBuf) -> Self {
        let data = store::list(&root);
        let error = data.as_ref().err().cloned();
        let pairs = data.unwrap_or_default();
        let selected = store::selected(&root, &pairs);
        let options = if error.is_none() {
            Options::load(&root)
        } else {
            Options::default()
        };
        Self {
            root,
            pairs,
            selected,
            options,
            startup: unsafe { oa_startup(-1) },
            xbox: false,
            runner: None,
            view: View::Home,
            focus: HOME,
            volume: 30,
            previous: 30,
            peaks: [0; 2],
            stats: Default::default(),
            release_timing: None,
            batteries: [None; 2],
            signal: [None; 2],
            details: Default::default(),
            status: "Disconnected".into(),
            info: String::new(),
            error,
            stopping: false,
            ready: false,
            released: false,
            phone_blocked: false,
            waiting: false,
            closing: false,
            can_import: store::stable().is_some(),
            found: vec![],
            remotes: vec![],
            remote_name: String::new(),
        }
    }
    fn refresh(&mut self) -> Res<()> {
        self.pairs = store::list(&self.root)?;
        self.selected = store::selected(&self.root, &self.pairs);
        Ok(())
    }
    fn pair(&self) -> Option<&Pair> {
        self.pairs
            .iter()
            .find(|p| p.complete && p.key == self.selected)
    }
    fn pair_name(&self) -> &str {
        self.pair().map_or("OpenASHA", |p| p.name.as_str())
    }
    fn phone_path(&self) -> PathBuf {
        self.root.join("phone-media.dpapi")
    }
    fn busy(&self) -> bool {
        self.runner.is_some()
    }
    fn interruptible(&self) -> bool {
        !self.stopping
            && matches!(
                self.runner.as_ref().map(|r| &r.job),
                None | Some(Job::Listen(..) | Job::Scan | Job::Enroll(..))
            )
    }
    fn go(&mut self, view: View) {
        self.info.clear();
        self.error = None;
        self.focus = match view {
            View::Home => {
                if self.pair().is_some() {
                    PRIMARY
                } else {
                    NEW
                }
            }
            View::Settings | View::Sets => HOME,
            View::Edit(..) => NAME,
            View::New => SCAN,
            View::Phone if self.phone_blocked => RETRY_PHONE,
            View::Phone if self.phone_path().is_file() && !self.busy() => CHECK_PHONE,
            View::Phone if !self.busy() => FIND_PHONE,
            View::Phone => HOME,
            View::Recovery => VERIFY,
            _ => 1,
        };
        if matches!(view, View::Settings) {
            self.startup = unsafe { oa_startup(-1) };
            self.xbox = startup::task(None).unwrap_or(false);
        }
        self.view = view;
    }
    fn level(&mut self, value: u8) {
        self.volume = value.min(100);
        if self.volume > 0 {
            self.previous = self.volume
        }
        if let Some(r) = &self.runner {
            r.cmd.volume.store(self.volume, SeqCst)
        }
    }
    fn clear_links(&mut self) {
        self.ready = false;
        self.waiting = false;
        self.peaks = [0; 2];
        self.batteries = [None; 2];
        self.signal = [None; 2];
    }
    fn start(&mut self, job: Job) -> Res<()> {
        if self.busy() {
            return Err("Finish the current operation first.".into());
        }
        self.info.clear();
        self.error = None;
        self.status = match &job {
            Job::Listen(..) => "Connecting…",
            Job::Probe => "Checking this PC…",
            Job::Restore => "Restoring Bluetooth…",
            Job::Uninstall => "Removing helper…",
            Job::Setup => "Preparing Bluetooth…",
            Job::Enroll(..) => "Pairing…",
            Job::Scan => "Scanning…",
            Job::FindPhone | Job::CheckPhone | Job::Pin(..) => "Checking remote…",
        }
        .into();
        if matches!(job, Job::Listen(..)) {
            self.level(self.volume.min(30));
            self.previous = self.previous.min(30);
            self.details = Default::default();
            self.stats = Default::default();
        }
        self.runner = Some(Run::start(job, self.root.clone(), self.volume)?);
        Ok(())
    }
    fn stop(&mut self) {
        if let Some(r) = &self.runner {
            self.stopping = true;
            r.cmd.stop.store(true, SeqCst);
        }
    }
    fn select(&mut self, key: &str) -> Res<()> {
        let [left, right, _] = store::files(&self.root, key)?;
        if !left.is_file() || !right.is_file() {
            return Err("This set is incomplete.".into());
        }
        store::save(&self.root.join("selected-set.txt"), key.as_bytes())?;
        self.refresh()?;
        self.details = Default::default();
        self.stats = Default::default();
        self.go(View::Home);
        Ok(())
    }
    fn finish(&mut self, result: Res<()>) -> Res<()> {
        let job = self.runner.take().ok_or("No active operation.")?.job;
        let stopped = self.stopping;
        self.stopping = false;
        self.released = false;
        self.phone_blocked = false;
        self.clear_links();
        self.status = "Disconnected".into();
        if matches!(job, Job::Enroll(..)) {
            self.refresh()?;
        }
        result?;
        if stopped {
            self.info = "Stopped.".into();
            return Ok(());
        }
        match job {
            Job::Scan => self.go(View::Results),
            Job::Enroll(key, name) => {
                store::save(&store::files(&self.root, &key)?[2], name.as_bytes())?;
                self.select(&key)?;
                self.info = "Both hearing aids saved.".into();
            }
            Job::Setup => self.info = "Bluetooth helper ready.".into(),
            Job::Uninstall => self.info = "Native helper removed.".into(),
            Job::Restore => self.info = "Windows Bluetooth is active.".into(),
            Job::CheckPhone => self.info = "Remote controls available.".into(),
            Job::Probe => {
                self.info = "Audio output, Bluetooth radio and helper checks passed.".into()
            }
            Job::Pin(_, name) => {
                self.remotes.clear();
                self.remote_name = name;
                let mut opt = self.options.clone();
                opt.pause_phone = true;
                opt.save(&self.root)?;
                self.options = opt;
                self.info = "Remote Pause enabled.".into()
            }
            _ => (),
        }
        Ok(())
    }
    fn message(&mut self, s: String) {
        let mut split = s.splitn(3, ' ');
        let kind = split.next().unwrap_or_default();
        let side = split.next().unwrap_or_default();
        let data = split.next().unwrap_or_default();
        let n = usize::from(side == "right");
        match kind {
            "METER" => {
                self.peaks = [
                    side.parse::<u8>().unwrap_or(0).min(100),
                    data.parse::<u8>().unwrap_or(0).min(100),
                ]
            }
            "BATTERY" => self.batteries[n] = data.parse().ok().filter(|v| *v <= 100),
            "SIGNAL" => {
                self.signal[n] = data.split_whitespace().next().and_then(|s| s.parse().ok())
            }
            "DETAIL" => {
                if let Some((k, v)) = data.split_once(' ') {
                    self.details[n].insert(k.into(), v.into());
                }
            }
            "FOUND" => {
                if store::valid(side)
                    && side != "default"
                    && !self.found.iter().any(|(id, _)| id == side)
                {
                    let name = data
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(40)
                        .collect::<String>();
                    self.found.push((
                        side.into(),
                        if name.is_empty() {
                            "Hearing aids".into()
                        } else {
                            name
                        },
                    ))
                }
            }
            "LEVEL" => {
                if let Ok(level) = side.parse() {
                    self.level(level)
                }
            }
            "SAVED" => (),
            _ => {
                if s.starts_with("Restoring") {
                    self.clear_links()
                }
                if s.starts_with("Resuming") || s.starts_with("Checking remote") {
                    self.released = false;
                    self.phone_blocked = false;
                    self.info.clear()
                }
                self.waiting = s == "Waiting for Windows audio";
                self.status = s
            }
        }
    }
    fn tick(&mut self) -> bool {
        let mut changed = false;
        while let Some(r) = &self.runner {
            let evt = match r.rx.try_recv() {
                Ok(e) => e,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => Event::Done(Err("Listener ended unexpectedly.".into())),
            };
            changed = true;
            match evt {
                Event::Message(s) => self.message(s),
                Event::Stats(s) => self.stats = s,
                Event::Timing(timing) => self.release_timing = Some(timing),
                Event::Ready(live, mono) => {
                    self.ready = true;
                    self.released = false;
                    self.phone_blocked = false;
                    self.peaks = [0; 2];
                    self.status = if mono {
                        "One aid · reconnecting"
                    } else if live {
                        "Streaming to both aids"
                    } else {
                        "Connected · waiting for audio"
                    }
                    .into()
                }
                Event::Released(reason) => {
                    self.clear_links();
                    self.released = true;
                    self.phone_blocked = false;
                    self.info = reason;
                }
                Event::PhoneBlocked(reason) => {
                    self.clear_links();
                    self.released = true;
                    self.phone_blocked = true;
                    self.info = reason;
                }
                Event::Remotes(items) => self.remotes = items,
                Event::Checked(name) => self.remote_name = name,
                Event::Done(result) => {
                    if let Err(e) = self.finish(result) {
                        self.error = Some(e)
                    }
                    break;
                }
            }
        }
        changed
    }
    fn choose(&mut self, id: i32) -> Res<()> {
        if self.busy() {
            return Ok(());
        }
        if matches!(self.view, View::Results) {
            if let Some((key, name)) = self.found.get((id - ROW) as usize).cloned() {
                self.go(View::Edit(key, name, true))
            }
        } else if matches!(self.view, View::Sets) {
            let Some(pair) = self
                .pairs
                .get(((id - ROW) / 3) as usize)
                .cloned()
            else {
                return Ok(());
            };
            match (id-ROW)%3{
                0=>self.select(&pair.key)?,
                1=>self.go(View::Edit(pair.key,pair.name,false)),
                2=>if confirm("Remove saved pair?",&format!("Remove both hearing aids in “{}” from OpenASHA? You may need to pair them again. Windows pairings will stay in place.",pair.name)){
                    if self.options.auto==pair.key{
                        let mut o=self.options.clone();o.auto.clear();o.save(&self.root)?;self.options=o
                    }
                    store::remove(&self.root,&pair.key)?;
                    self.refresh()?;self.details=Default::default();self.go(View::Sets);
                    self.info="Pair removed.".into()
                }
                _=>()
            }
        }
        Ok(())
    }
    fn save_name(&mut self) -> Res<()> {
        let View::Edit(key, _, enroll) = self.view.clone() else {
            return Ok(());
        };
        let name = name();
        store::check_name(&self.pairs, &key, &name)?;
        if enroll {
            self.start(Job::Enroll(key, name))
        } else {
            store::save(&store::files(&self.root, &key)?[2], name.as_bytes())?;
            self.refresh()?;
            self.go(View::Sets);
            self.info = "Name saved.".into();
            Ok(())
        }
    }
    fn action(&mut self, id: i32, value: i32) -> Res<()> {
        if self.closing {
            return Ok(());
        }
        // A disconnect can arrive between selecting Stop and handling it.
        // Reject stale commands before they can invert into Connect or Unmute.
        if value & 0x100 != 0 {
            let mask = match id {
                PRIMARY => 1 | 2 | 64,
                MUTE => 4,
                RELEASE | RETRY_PHONE => 8 | 16 | 512,
                _ => 0,
            };
            if (self.desktop_flags() ^ value) & mask != 0 {
                return Ok(());
            }
        }
        if !matches!(id, 1..=5 | SLIDER | MUTE | QUICK | TASKBAR) {
            self.error = None;
            self.info.clear()
        }
        match id{
            1 if !self.options.exit=>unsafe{oa_display(0)},
            1|2|5=>{self.closing=true;self.stop()},
            3=>match self.view{View::Home=>(),View::Edit(..)|View::New|View::Results=>self.go(View::Sets),
                View::Phone|View::Recovery=>self.go(View::Settings),_=>self.go(View::Home)},
            4=>self.focus=0,
            HOME|OPEN=>{self.go(View::Home);unsafe{oa_display(1)}},
            SETS=>{self.refresh()?;self.go(View::Sets);unsafe{oa_display(1)}},
            QUICK=>unsafe{oa_display(3)},
            TASKBAR=>unsafe{oa_settings(3)},
            SETTINGS=>{self.go(View::Settings);unsafe{oa_display(1)}},
            DETAIL=>{self.go(View::Details);unsafe{oa_display(1)}},
            MIXER=>unsafe{oa_settings(1)},SOUND=>unsafe{oa_settings(0)},SIGNIN=>unsafe{oa_settings(2)},
            PRIMARY if self.busy()=>{if self.interruptible(){self.stop()}},
            PRIMARY if self.pair().is_none()=>{self.go(View::New);unsafe{oa_display(1)}},
            PRIMARY=>self.start(Job::Listen(self.selected.clone(),self.options.wait,false))?,
            RETRY_PHONE if self.phone_blocked && self.released && !self.stopping=>{
                if let Some(run)=&self.runner {
                    run.cmd.direct_once.store(false,SeqCst);
                    run.cmd.release.store(false,SeqCst);
                    self.phone_blocked=false;
                    self.released=false;
                    self.status="Checking remote playback…".into();
                    if matches!(self.view,View::Phone){self.go(View::Home)}
                }
            },
            RELEASE=>if let Some(run)=&self.runner{
                if self.released||self.ready{
                    if self.released && self.phone_blocked {
                        if !confirm("Use PC once?", "Connect directly without pausing the other device? Its audio may move to its speaker.") {
                            return Ok(());
                        }
                        run.cmd.direct_once.store(true,SeqCst);
                    }
                    run.cmd.release.store(!self.released,SeqCst);
                    self.phone_blocked=false;
                    self.released=false;
                    self.ready=false;
                    self.status="Switching audio…".into()
                }
            },
            MUTE=>self.level(if self.volume==0{self.previous}else{0}),
            SLIDER=>self.level(value.clamp(0,100)as u8),
            NEW if !self.busy()=>self.go(View::New),
            RENAME if !self.busy()=>{
                if let Some(pair)=self.pair(){
                    self.go(View::Edit(pair.key.clone(),pair.name.clone(),false));
                }
            },
            IMPORT if !self.busy()=>{
                if confirm("Copy saved pairs?","Import hearing aids from OpenASHA 0.1.x? The original pairings, remote and startup settings will stay in place."){
                    let count=store::import(&self.root)?;self.refresh()?;self.go(View::Sets);
                    self.info=match count{0=>"No new complete pairs to copy.".into(),1=>"Copied one saved pair.".into(),_=>format!("Copied {count} pairs.")};
                }
            }
            SCAN if !self.busy()=>{self.go(View::New);self.found.clear();self.start(Job::Scan)?},
            ACCEPT if !self.busy()=>self.save_name()?,
            AUTO|WAIT|MIN|CLOSE|FOLLOW_AUDIO|REMOTE_PAUSE|DIRECT_WAIT=>{
                let mut opt=self.options.clone();
                match id{
                    AUTO if self.pair().is_some()=>{
                        opt.auto=if opt.auto==self.selected{String::new()}else{self.selected.clone()};
                        if !opt.auto.is_empty(){self.info="Automatic connection enabled.".into()}
                    }
                    WAIT if !self.busy()=>opt.wait=!opt.wait,
                    FOLLOW_AUDIO if !self.busy()=>opt.media_only=!opt.media_only,
                    REMOTE_PAUSE if !self.busy() && self.phone_path().is_file()=>opt.pause_phone=!opt.pause_phone,
                    DIRECT_WAIT if !self.busy() && !opt.wait && !opt.pause_phone=>opt.immediate=!opt.immediate,
                    MIN=>opt.tray=!opt.tray,CLOSE=>opt.exit=!opt.exit,_=>return Ok(())
                }
                opt.save(&self.root)?;self.options=opt;
            }
            START..=52=>{
                self.startup=unsafe{oa_startup(id-START)};
                if self.startup<0{return Err("Check the OpenASHA Native shortcut in Windows startup.".into())}
                if self.startup==0 && self.xbox {self.xbox=startup::task(Some(false))?;}
                self.info="Sign-in preference saved.".into();
            }
            XBOX if self.startup>0 || self.xbox=>{
                self.xbox=startup::task(Some(!self.xbox))?;
                self.info=if self.xbox {"Xbox mode sign-in task enabled."}else{"Xbox mode sign-in task off."}.into();
            }
            PHONE=>{self.go(View::Phone);unsafe{oa_display(1)}},
            CHECK_PHONE if !self.busy() && self.phone_path().is_file()=>self.start(Job::CheckPhone)?,
            FIND_PHONE if !self.busy()=>{
                let path=self.phone_path();
                if path.exists(){
                    if confirm("Forget remote?","This removes the saved media remote. Your hearing aids and Windows pairings stay saved."){
                        let mut opt=self.options.clone();opt.pause_phone=false;opt.save(&self.root)?;self.options=opt;
                        std::fs::remove_file(path).map_err(|e|e.to_string())?;self.remotes.clear();self.remote_name.clear()
                    }
                }else{self.remotes.clear();self.start(Job::FindPhone)?}
            }
            REMOTE_ROW..=REMOTE_LAST if !self.busy() && matches!(self.view, View::Phone) && !self.phone_path().exists()=>{
                if let Some((path,name)) = self.remotes.get((id-REMOTE_ROW) as usize).cloned() {
                    if confirm("Enable remote?", &format!("Allow OpenASHA to pause media on {name} when connecting?")) {
                        self.start(Job::Pin(path,name))?
                    }
                }
            },
            RECOVERY=>self.go(View::Recovery),
            RESTORE if !self.busy()=>{
                if confirm("Restore Windows Bluetooth?","Return the supported radio to its original Windows driver? Windows may ask for administrator approval. Pairings will stay saved."){
                    self.start(Job::Restore)?
                }
            }
            PREPARE if !self.busy()=>{
                if confirm("Set up Bluetooth helper?","Install the helper or update an older one for restart recovery? Windows will ask for approval if a change is needed."){
                    self.start(Job::Setup)?
                }
            }
            VERIFY if !self.busy()=>self.start(Job::Probe)?,
            UNINSTALL if !self.busy()=>{
                if confirm("Remove Bluetooth helper?","All copies of OpenASHA on this PC use the same helper. Playback will require setting it up again."){
                    self.start(Job::Uninstall)?
                }
            }
            ROW..=9999 =>self.choose(id)?,
            _=>()
        }
        Ok(())
    }
    fn run(mut self, tray: bool, setup: bool) {
        if setup {
            self.go(View::Recovery)
        }
        let auto = !setup && self.pair().is_some() && self.selected == self.options.auto;
        self.draw();
        if !tray || setup || unsafe { oa_desktop_state() } & 1 == 0 {
            unsafe { oa_display(1) }
        }
        if auto {
            if let Err(e) = self.start(Job::Listen(self.selected.clone(), self.options.wait, true))
            {
                self.error = Some(e)
            }
            self.draw()
        }
        loop {
            let mut value = 0;
            let id = unsafe { oa_wait(&mut value) };
            let mut dirty = self.tick();
            if id != 0 {
                if let Err(e) = self.action(id, value) {
                    self.error = Some(e)
                }
                dirty = true
            }
            if self.closing && !self.busy() {
                break;
            }
            if dirty {
                self.draw()
            }
        }
    }
}
fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--recover-radio")) {
        std::process::exit(worker::recover_radio())
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--audio-guard")) {
        std::process::exit(asha_audio::guard_main())
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else { return };
    let root = dir.join("build/exclusive");
    let setup = std::env::args_os().any(|s| s == "--setup");
    let tray = std::env::args_os().any(|s| s == "--tray");
    if unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.is_err() {
        return;
    }
    let fallback = std::env::args_os().any(|s| s == "--xbox-signin");
    let mode = if fallback { unsafe { oa_startup(-1) } } else { 1 };
    // Task registration alone cannot start a disabled or different installation.
    let html = include_bytes!("../../../build/native/fluent.html");
    if mode > 0 && unsafe { oa_init(fallback as i32,html.as_ptr(),html.len() as i32) } == 1 {
        let tray = tray || mode == 2;
        App::new(root).run(tray, setup);
        unsafe { oa_destroy() }
    }
    unsafe { RoUninitialize() }
}
