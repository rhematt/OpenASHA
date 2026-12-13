// SPDX-License-Identifier: MIT
use super::{App, View};
pub const HOME: i32 = 10;
pub const SETS: i32 = 11;
pub const SETTINGS: i32 = 12;
pub const PRIMARY: i32 = 13;
pub const RELEASE: i32 = 14;
pub const SLIDER: i32 = 15;
pub const MUTE: i32 = 16;
pub const MIXER: i32 = 17;
pub const SOUND: i32 = 18;
pub const DETAIL: i32 = 19;
pub const OPEN: i32 = 20;
pub const NEW: i32 = 21;
pub const SCAN: i32 = 22;
pub const ACCEPT: i32 = 23;
pub const NAME: i32 = 24;
pub const IMPORT: i32 = 25;
pub const AUTO: i32 = 30;
pub const WAIT: i32 = 31;
pub const MIN: i32 = 32;
pub const CLOSE: i32 = 33;
pub const SIGNIN: i32 = 34;
pub const PHONE: i32 = 35;
pub const RECOVERY: i32 = 36;
pub const RESTORE: i32 = 37;
pub const PREPARE: i32 = 38;
pub const VERIFY: i32 = 39;
pub const FIND_PHONE: i32 = 40;
pub const REMOTE_ROW:i32=10000;
pub const REMOTE_LAST:i32=19999;
pub const START: i32 = 50;
pub const ROW: i32 = 100;
pub const UNINSTALL: i32 = 44;
pub const QUICK: i32 = 45;
pub const TASKBAR: i32 = 46;
pub const RENAME: i32 = 47;
pub const XBOX: i32 = 48;
pub const RETRY_PHONE: i32 = 49;
pub const CHECK_PHONE: i32 = 54;
pub const FOLLOW_AUDIO: i32 = 55;
pub const REMOTE_PAUSE: i32 = 56;
pub const DIRECT_WAIT: i32 = 57;
const BLUE: i32 = 2;
pub const OFF: i32 = 1;
pub const CONNECTED: i32 = 3;
pub const WORKING: i32 = 4;
pub const ERROR: i32 = 5;
extern "C" {
    pub fn oa_init(quiet_duplicate: i32, html:*const u8, len:i32) -> i32;
    pub fn oa_destroy();
    pub fn oa_wait(value: *mut i32) -> i32;
    pub fn oa_display(mode: i32);
    pub fn oa_startup(mode: i32) -> i32;
    pub fn oa_settings(mode: i32);
    fn oa_render(json:*const u16, editing:i32);
    fn oa_status(color: i32, message: *const u16, minimize: i32, flags: i32, primary: *const u16);
    pub fn oa_desktop_state() -> i32;
    fn oa_navigation(tab: i32, imports: i32);
    fn oa_confirm(title: *const u16, text: *const u16) -> i32;
    fn oa_name(id: i32, out: *mut u16);
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().filter(|u| *u != 0).chain([0]).collect()
}
pub fn confirm(title: &str, message: &str) -> bool {
    unsafe { oa_confirm(wide(title).as_ptr(), wide(message).as_ptr()) == 1 }
}
pub fn name() -> String {
    let mut data = [0u16; 41];
    unsafe { oa_name(NAME, data.as_mut_ptr()) };
    String::from_utf16_lossy(&data)
        .trim_matches('\0')
        .trim()
        .to_string()
}
impl App {
    fn low_power(&self) -> bool {
        self.ready && self.batteries.iter().flatten().any(|&v| v <= 20)
    }
    // Keep these bits in sync with the command snapshot in desktop.h.
    pub fn desktop_flags(&self) -> i32 {
        let switching =
            self.stopping || (self.busy() && !(self.waiting || self.ready || self.released));
        (self.interruptible() as i32)
            | (self.busy() as i32) << 1
            | ((self.volume == 0) as i32) << 2
            | (((self.ready || self.released) && !self.stopping) as i32) << 3
            | (self.released as i32) << 4
            | (switching as i32) << 5
            | (self.pair().is_none() as i32) << 6
            | (self.low_power() as i32) << 7
            | (self.phone_blocked as i32) << 9
    }
    fn color(&self) -> i32 {
        if self.error.is_some() {
            ERROR
        } else if self.stopping || self.low_power() || self.phone_blocked {
            WORKING
        } else if self.released {
            BLUE
        } else if self.ready {
            CONNECTED
        } else if self.busy() {
            WORKING
        } else {
            OFF
        }
    }
    fn summary(&self) -> &str {
        if self.error.is_some() {
            "Needs attention"
        } else if self.stopping {
            "Restoring Bluetooth…"
        } else if self.phone_blocked {
            "Remote unavailable"
        } else if self.released {
            "PC audio released"
        } else {
            &self.status
        }
    }
    fn primary_label(&self) -> &str {
        if self.stopping {
            "Stopping…"
        } else if self.busy() {
            if self.ready || self.released || self.waiting {
                "Stop"
            } else {
                "Cancel"
            }
        } else if self.pair().is_none() {
            "Add hearing aids"
        } else {
            "Connect"
        }
    }
    pub fn draw(&mut self) {
        let battery =
            |side: usize| self.batteries[side].map_or_else(|| "—".to_owned(), |v| format!("{v}%"));
        let volume = if self.volume == 0 {
            "Muted".to_owned()
        } else {
            format!("{}%", self.volume)
        };
        let warning = if self.low_power() {
            " · Low battery"
        } else {
            ""
        };
        let title = format!(
            "OpenASHA Native · {}{warning}\nLeft {}   Right {}   ·   {volume}",
            self.summary(),
            battery(0),
            battery(1)
        );
        unsafe {
            oa_status(
                self.color(),
                wide(&title).as_ptr(),
                self.options.tray as i32,
                self.desktop_flags(),
                wide(self.primary_label()).as_ptr(),
            );

        }
        let mut state = serde_json::json!({
            "view": match &self.view {
                View::Home=>"home", View::Sets=>"sets", View::New=>"new", View::Results=>"results",
                View::Edit(..)=>"edit", View::Phone=>"sources", View::Recovery=>"setup",
                View::Details=>"details", View::Settings=>"settings",
            },
            "pair": self.pair_name(), "paired":self.pair().is_some(),
            "summary":self.summary(), "lamp":self.color(), "primary":self.primary_label(),
            "busy":self.busy(), "canAct":self.interruptible(), "stopping":self.stopping,
            "ready":self.ready, "released":self.released, "blocked":self.phone_blocked,
            "waiting":self.waiting, "state":self.desktop_flags(), "focus":self.focus,
            "volume":self.volume, "battery":self.batteries, "levels":self.peaks,
            "error":self.error, "info":self.info, "imports":self.can_import,
            "auto":!self.selected.is_empty() && self.options.auto==self.selected,
            "wait":self.options.wait, "tray":self.options.tray,"exit":self.options.exit,
            "start":self.startup, "xbox":self.xbox, "game":!self.options.media_only,
            "pause":self.options.pause_phone, "defer":!self.options.immediate,
            "version":env!("CARGO_PKG_VERSION"), "desktop":unsafe{oa_desktop_state()}
        });
        let tab = match &self.view {
            View::Home | View::Details => HOME,
            View::Settings | View::Phone | View::Recovery => SETTINGS,
            _ => SETS,
        };
        match &self.view {
            View::Phone => {
                state["saved"] = self.phone_path().is_file().into();
                state["remote"] = self.remote_name.clone().into();
                state["choices"] = self.remotes.iter().map(|(_,name)| name.clone()).collect::<Vec<_>>().into();
            }
            View::Sets => {
                state["pairs"] = self.pairs.iter().map(|p|serde_json::json!({
                    "name":p.name,"complete":p.complete,"chosen":p.key==self.selected
                })).collect::<Vec<_>>().into();
            }
            View::Results => {
                state["found"] = self.found.iter().map(|(_,name)|name.clone()).collect::<Vec<_>>().into();
            }
            View::Edit(_,name,new) => {
                state["initial"]=name.clone().into();
                state["enroll"]=(*new).into();
            }
            View::Details => {
                let t = &self.stats;
                state["stats"] = serde_json::json!({
                    "sent":t.sent,"active":t.active,"missed":t.missed,"peak":t.output,
                    "input":t.input,"start":t.start_ms,"gap":t.longest,"late":t.late,
                    "mono":t.mono_frames,"gaps":t.gaps,"empty":t.empty,"drop":t.dropped,
                    "guard":t.guard_ms,"checks":t.rechecks,"timer":t.precise,"mmcss":t.mmcss,
                    "release":self.release_timing.map(|r|[Some(r.links_ms),r.pause_ms,Some(r.restore_ms)]),
                    "meta":self.details, "signal":self.signal
                });
            }
            _ => ()
        }
        unsafe {
            oa_navigation(tab,self.can_import as i32);
            oa_render(wide(&state.to_string()).as_ptr(),matches!(self.view,View::Edit(..)) as i32);
        }
        self.focus=0;
    }
}
