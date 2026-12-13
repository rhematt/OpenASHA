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
pub const PIN_PHONE: i32 = 41;
pub const PREV: i32 = 42;
pub const NEXT: i32 = 43;
pub const START: i32 = 50;
pub const ROW: i32 = 100;
pub const SIZE: usize = 6;
pub const UNINSTALL: i32 = 44;
pub const QUICK: i32 = 45;
pub const TASKBAR: i32 = 46;
pub const RENAME: i32 = 47;
pub const XBOX: i32 = 48;
pub const RETRY_PHONE: i32 = 49;
pub const CHECK_PHONE: i32 = 54;
pub const OFF: i32 = 1;
pub const CONNECTED: i32 = 3;
pub const WORKING: i32 = 4;
pub const ERROR: i32 = 5;
const BG: i32 = 6;
const PANEL: i32 = 7;
const TEXT: i32 = 0;
const BLUE: i32 = 2;
const BODY: i32 = 0;
const SMALL: i32 = 1;
const SUB: i32 = 2;
const TITLE: i32 = 3;
const HEAD: i32 = 4;
const REG: i32 = 0;
const CTA: i32 = 1;
const CHOSEN: i32 = 2;
extern "C" {
    pub fn oa_init(quiet_duplicate: i32) -> i32;
    pub fn oa_destroy();
    pub fn oa_wait(value: *mut i32) -> i32;
    pub fn oa_display(mode: i32);
    pub fn oa_startup(mode: i32) -> i32;
    pub fn oa_settings(mode: i32);
    fn oa_item(
        id: i32,
        kind: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        style: i32,
        value: i32,
        enabled: i32,
        text: *const u16,
    );
    fn oa_status(color: i32, message: *const u16, minimize: i32, flags: i32, primary: *const u16);
    pub fn oa_desktop_state() -> i32;
    fn oa_navigation(tab: i32, imports: i32);
    fn oa_begin(small: i32, reset: i32);
    fn oa_end(height: i32);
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
fn item(
    id: i32,
    kind: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    style: i32,
    value: i32,
    enabled: bool,
    text: &str,
) {
    unsafe {
        oa_item(
            id,
            kind,
            x,
            y,
            w,
            h,
            style,
            value,
            enabled as i32,
            wide(text).as_ptr(),
        )
    }
}
fn card(x: i32, y: i32, w: i32, h: i32) {
    item(0, 1, x, y, w, h, PANEL, 0, true, "")
}
fn label(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: i32,
    color: i32,
    back: i32,
    align: i32,
    value: &str,
) {
    item(
        0,
        0,
        x,
        y,
        w,
        h,
        back * 100 + color * 10 + font,
        align,
        true,
        value,
    )
}
fn title(y: i32, value: &str) {
    label(24, y, 504, 38, TITLE, TEXT, BG, 0, value)
}
fn body(x: i32, y: i32, w: i32, value: &str) {
    label(x, y, w, 24, BODY, TEXT, PANEL, 0, value)
}
fn small(x: i32, y: i32, w: i32, value: &str) {
    label(x, y, w, 20, SMALL, OFF, PANEL, 0, value)
}
fn note(x: i32, y: i32, w: i32, h: i32, value: &str) {
    label(x, y, w, h, BODY, OFF, PANEL, 3, value)
}
fn btn(id: i32, x: i32, y: i32, w: i32, kind: i32, enabled: bool, text: &str) {
    item(id, 2, x, y, w, 42, kind, 1, enabled, text)
}
fn outside(id: i32, x: i32, y: i32, w: i32, style: i32, enabled: bool, text: &str) {
    item(id, 2, x, y, w, 42, style, 0, enabled, text)
}
fn check(id: i32, y: i32, yes: bool, enabled: bool, text: &str) {
    item(id, 3, 42, y, 466, 37, 0, yes as i32, enabled, text)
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
            "iPhone control unavailable"
        } else if self.released {
            "Released to phone"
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
    fn buttons(&self, x: i32, y: i32, w: i32) {
        if self.phone_blocked {
            let stop = if w > 350 { 112 } else { 70 };
            let retry = (w - stop - 16) / 2;
            let pc = stop + retry + 16;
            btn(PRIMARY, x, y, stop, REG, self.interruptible(), self.primary_label());
            btn(RETRY_PHONE, x + stop + 8, y, retry, CTA, !self.stopping, "Retry iPhone");
            btn(RELEASE, x + pc, y, w - pc, REG, !self.stopping, "Use PC once");
            return;
        }
        let second = self.ready || self.released;
        btn(
            PRIMARY,
            x,
            y,
            if second { (w - 10) / 2 } else { w },
            if second { REG } else { CTA },
            self.interruptible(),
            self.primary_label(),
        );
        if second {
            btn(
                RELEASE,
                x + (w + 10) / 2,
                y,
                (w - 10) / 2,
                if self.released { CTA } else { REG },
                !self.stopping,
                if self.released {
                    "Resume on PC"
                } else {
                    "Release to phone"
                },
            );
        }
    }
    fn status_line(&self, x: i32, y: i32, w: i32) {
        item(0, 8, x, y + 6, 10, 10, self.color(), 0, true, "");
        label(
            x + 18,
            y,
            w - 18,
            22,
            BODY,
            if self.error.is_some() { ERROR } else { OFF },
            PANEL,
            0,
            self.summary(),
        );
    }
    fn batteries(&self, x: i32, y: i32, w: i32) {
        for n in 0..2 {
            let value = self.batteries[n].map_or(-1, |v| v as i32);
            let level = if value >= 0 {
                format!("{value}%")
            } else {
                "—".into()
            };
            let side = if n == 0 { "Left" } else { "Right" };
            let pos = x + (n as i32) * (w / 2 + 4);
            body(pos, y, 42, side);
            item(
                0,
                6,
                pos + 45,
                y + 4,
                if w > 350 { 104 } else { 52 },
                16,
                0,
                value,
                true,
                "",
            );
            let start = pos + if w > 350 { 162 } else { 105 };
            label(
                start,
                y,
                46,
                24,
                BODY,
                if (0..=15).contains(&value) {
                    ERROR
                } else {
                    TEXT
                },
                PANEL,
                0,
                &level,
            );
        }
    }
    fn volume_row(&self, x: i32, y: i32, w: i32) {
        let level = self.volume;
        label(x, y, w - 64, 24, SUB, TEXT, PANEL, 0, "Volume");
        label(
            x + w - 64,
            y,
            64,
            24,
            SUB,
            BLUE,
            PANEL,
            1,
            &format!("{level}%"),
        );
        btn(
            MUTE,
            x,
            y + 30,
            82,
            REG,
            true,
            if level == 0 { "Unmute" } else { "Mute" },
        );
        item(
            SLIDER,
            4,
            x + 92,
            y + 30,
            w - 92,
            34,
            0,
            level as i32,
            true,
            "Hearing aid volume",
        );
        for n in 0..2 {
            item(
                0,
                7,
                x + 103,
                y + 65 + 5 * n as i32,
                w - 114,
                3,
                0,
                self.peaks[n] as i32,
                true,
                "",
            )
        }
    }
    fn quick(&self) {
        unsafe { oa_begin(1, 0) }
        card(8, 8, 352, 285);
        label(24, 19, 320, 26, SUB, TEXT, PANEL, 0, self.pair_name());
        self.status_line(24, 48, 320);
        self.batteries(24, 82, 320);
        self.volume_row(24, 126, 320);
        self.buttons(24, 231, 320);
        outside(OPEN, 8, 302, 172, REG, true, "Open app");
        outside(SETTINGS, 188, 302, 172, REG, true, "Settings");
        unsafe { oa_end(352) }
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
            oa_begin(0, self.focus)
        }
        let tab = match self.view {
            View::Home | View::Details => HOME,
            View::Settings | View::Phone | View::Recovery => SETTINGS,
            _ => SETS,
        };
        unsafe { oa_navigation(tab, self.can_import as i32) }
        let y = match &self.view {
            View::Home => self.home(),
            View::Settings => self.settings(),
            View::Sets => self.sets(),
            View::Details => self.details(),
            View::Recovery => self.recovery(),
            View::Phone => self.phone_page(),
            View::New => self.add(),
            View::Results => self.results(),
            View::Edit(key, name, new) => self.edit(key, name, *new),
        };
        let feedback = self.error.as_deref().unwrap_or(&self.info);
        let height = if feedback.is_empty() {
            y + 16
        } else {
            let top = y + 12;
            label(
                26,
                top,
                496,
                62,
                BODY,
                if self.error.is_some() { ERROR } else { OFF },
                BG,
                3,
                feedback,
            );
            top + 74
        };
        unsafe { oa_end(height) }
        self.quick();
        self.focus = 0;
    }
    fn home(&self) -> i32 {
        if self.pair().is_none() && !self.busy() {
            title(22, "Set up your hearing aids");
            card(24, 80, 504, 152);
            note(44,102,464,52,"Use a left and right ASHA pair. Other devices on this Bluetooth radio pause while you listen.");
            if self.can_import {
                btn(NEW, 44, 169, 226, CTA, true, "Add hearing aids");
                btn(IMPORT, 280, 169, 228, REG, true, "Copy saved pairs");
            } else {
                btn(NEW, 44, 169, 464, CTA, true, "Add hearing aids");
            }
            outside(RECOVERY, 24, 248, 504, REG, true, "Setup and recovery");
            return 290;
        }
        label(24, 21, 360, 42, TITLE, TEXT, BG, 0, self.pair_name());
        outside(SETTINGS, 400, 21, 128, REG, true, "Settings");
        card(24, 80, 504, 254);
        self.status_line(44, 98, 296);
        btn(PHONE, 350, 89, 158, REG, true, "iPhone priority");
        self.batteries(44, 136, 464);
        self.volume_row(44, 181, 464);
        self.buttons(44, 272, 464);
        let desc = if self.phone_blocked {
            "Retry to connect, or pause your phone and choose Use PC once."
        } else if self.released {
            "Play on Windows or choose Resume on PC to reconnect."
        } else if self.ready {
            "Pause audio before stopping. Sound may return to the speakers."
        } else if self.options.wait {
            "Other Bluetooth devices pause when Windows audio starts."
        } else {
            "Other Bluetooth devices pause while you listen."
        };
        label(26, 344, 500, 32, SMALL, OFF, BG, 0, desc);
        376
    }
    fn settings(&self) -> i32 {
        label(24, 18, 326, 42, TITLE, TEXT, BG, 0, "Settings");
        outside(HOME, 400, 18, 128, REG, true, "Done");
        card(24, 76, 504, 217);
        label(42, 88, 455, 24, SUB, TEXT, PANEL, 0, "At sign-in");
        for (n, s) in ["Dashboard", "Tray only", "Off"].iter().enumerate() {
            let mode = [1, 2, 0][n];
            btn(
                START + mode,
                42 + n as i32 * 158,
                122,
                152,
                if self.startup == mode { CHOSEN } else { REG },
                self.startup >= 0,
                s,
            )
        }
        check(
            AUTO,
            172,
            !self.selected.is_empty() && self.options.auto == self.selected,
            self.pair().is_some(),
            "Connect on startup",
        );
        check(
            WAIT,
            209,
            self.options.wait,
            !self.busy(),
            "Wait for Windows audio",
        );
        check(XBOX, 246, self.xbox, self.startup > 0 || self.xbox, "Xbox mode sign-in task");
        card(24, 305, 504, 121);
        label(42, 317, 454, 24, SUB, TEXT, PANEL, 0, "Taskbar and tray");
        check(MIN, 344, self.options.tray, true, "Minimize to tray");
        check(
            CLOSE,
            381,
            self.options.exit,
            true,
            "Stop and exit when the window closes",
        );
        outside(SETS, 24, 442, 247, REG, true, "Hearing aids");
        outside(PHONE, 281, 442, 247, REG, true, "iPhone priority");
        if unsafe { oa_desktop_state() } & 1 == 0 {
            label(
                24,
                498,
                504,
                32,
                SMALL,
                WORKING,
                BG,
                0,
                "Waiting for the tray. Use the taskbar for now.",
            );
            return 530;
        }
        484
    }
    fn sets(&self) -> i32 {
        label(24, 18, 348, 42, TITLE, TEXT, BG, 0, "Hearing aids");
        outside(HOME, 400, 18, 128, REG, true, "Done");
        outside(NEW, 24, 73, 247, CTA, !self.busy(), "Add hearing aids");
        outside(
            IMPORT,
            281,
            73,
            247,
            REG,
            !self.busy() && self.can_import,
            "Copy saved pairs",
        );
        let mut y = 132;
        if self.pairs.is_empty() {
            card(24, y, 504, 120);
            label(44, y + 16, 460, 24, SUB, TEXT, PANEL, 0, "No saved pairs");
            note(44,y+52,460,53,"Import saved pairs from OpenASHA 0.1.x without pairing again.");
            y += 120;
        }
        for (n, p) in self.pairs.iter().skip(self.offset).take(SIZE).enumerate() {
            card(24, y, 504, 112);
            label(42, y + 9, 319, 36, SUB, TEXT, PANEL, 0, &p.name);
            let selected = p.key == self.selected;
            let state = if !p.complete {
                "Incomplete"
            } else if selected {
                "Selected"
            } else {
                "Available"
            };
            label(
                364,
                y + 9,
                144,
                36,
                BODY,
                if selected { BLUE } else { OFF },
                PANEL,
                1,
                state,
            );
            let id = ROW + 3 * n as i32;
            btn(
                id,
                42,
                y + 54,
                148,
                REG,
                !self.busy() && p.complete && !selected,
                "Select",
            );
            btn(
                id + 1,
                200,
                y + 54,
                148,
                REG,
                !self.busy() && p.complete,
                "Rename",
            );
            btn(id + 2, 358, y + 54, 150, REG, !self.busy(), "Remove");
            y += 124;
        }
        self.paging(y, self.pairs.len())
    }
    fn paging(&self, y: i32, n: usize) -> i32 {
        if n <= SIZE {
            return y;
        }
        outside(PREV, 24, y, 247, REG, self.offset > 0, "Previous");
        outside(NEXT, 281, y, 247, REG, self.offset + SIZE < n, "Next");
        y + 44
    }
    fn details(&self) -> i32 {
        title(20, "Device details");
        card(24, 71, 504, 112);
        label(42, 83, 465, 26, SUB, TEXT, PANEL, 0, self.pair_name());
        small(
            42,
            112,
            465,
            "ASHA playback   ·   G.722   ·   16 kHz stereo",
        );
        small(
            42,
            142,
            465,
            "Calls use the microphone selected in Windows Sound.",
        );
        card(24, 195, 504, 246);
        label(42, 207, 465, 24, SUB, TEXT, PANEL, 0, "Audio delivery");
        let stats = &self.stats;
        for (n, value) in ["Ear", "Sent", "With audio", "Missed", "Peak"]
            .iter()
            .enumerate()
        {
            let pos = [42, 126, 208, 328, 423][n];
            small(pos, 239, if n == 2 { 104 } else { 80 }, value);
        }
        for n in 0..2 {
            let y = 264 + n as i32 * 25;
            body(42, y, 74, if n == 0 { "Left" } else { "Right" });
            body(126, y, 80, &stats.sent[n].to_string());
            body(208, y, 110, &stats.active[n].to_string());
            body(328, y, 81, &stats.missed[n].to_string());
            body(423, y, 80, &stats.output[n].to_string());
        }
        small(
            42,
            324,
            463,
            &format!(
                "Input peak {}   ·   Start {} ms   ·   Longest gap {} ms",
                stats.input, stats.start_ms, stats.longest
            ),
        );
        small(
            42,
            349,
            463,
            &format!(
                "Capture gaps {}   ·   Underruns {}   ·   Dropped {}",
                stats.gaps, stats.empty, stats.dropped
            ),
        );
        small(42, 374, 463, &format!(
            "Mute check gap {} ms   ·   Rechecks {}   ·   Mono frames {}",
            stats.guard_ms, stats.rechecks, stats.mono_frames
        ));
        let scheduling = if stats.mmcss { "Audio" } else { "Default" };
        let timer = if stats.precise { "Precise" } else { "Standard" };
        small(42, 399, 463, &format!(
            "{} scheduling   ·   {} timer   ·   Gaps ≥30 ms {}",
            scheduling, timer, stats.late
        ));
        outside(HOME, 24, 457, 504, REG, true, "Back to playback");
        let mut y = 514;
        for (side, info) in self.details.iter().enumerate() {
            if info.is_empty() && self.signal[side].is_none() {
                continue;
            }
            card(24, y, 504, 112);
            label(
                42,
                y + 10,
                302,
                22,
                SUB,
                TEXT,
                PANEL,
                0,
                if side == 0 { "Left aid" } else { "Right aid" },
            );
            if let Some(rssi) = self.signal[side] {
                label(
                    362,
                    y + 10,
                    144,
                    22,
                    SMALL,
                    OFF,
                    PANEL,
                    1,
                    &format!("{rssi} dBm"),
                );
            }
            let values = info
                .iter()
                .map(|(k, v)| format!("{k}  {v}"))
                .collect::<Vec<_>>()
                .join("    ·    ");
            note(42, y + 40, 463, 62, &values);
            y += 124;
        }
        y
    }
    fn add(&self) -> i32 {
        title(20, "Add hearing aids");
        card(24, 76, 504, 222);
        label(
            44,
            93,
            458,
            30,
            HEAD,
            TEXT,
            PANEL,
            0,
            "Find a left and right aid",
        );
        note(44,137,458,90,"Put both aids in pairing mode near this PC. Scanning temporarily disconnects other Bluetooth devices on this radio.");
        btn(SETS, 44, 236, 190, REG, !self.busy(), "Back");
        let running = self.busy();
        btn(
            if running { PRIMARY } else { SCAN },
            244,
            236,
            264,
            CTA,
            self.interruptible(),
            if running {
                "Cancel scan"
            } else {
                "Find hearing aids"
            },
        );
        if running {
            label(26, 316, 500, 40, BODY, WORKING, BG, 0, self.summary())
        }
        361
    }
    fn results(&self) -> i32 {
        title(20, "Choose a pair");
        let mut y = 76;
        if self.found.is_empty() {
            card(24, y, 504, 112);
            label(
                42,
                y + 12,
                465,
                28,
                SUB,
                TEXT,
                PANEL,
                0,
                "No complete pair found",
            );
            note(42,y+49,465,50,"Check pairing mode on both hearing aids. Keep them close to your PC and try again.");
            y += 128;
        }
        for (n, (key, name)) in self.found.iter().skip(self.offset).take(SIZE).enumerate() {
            card(24, y, 504, 79);
            label(42, y + 9, 313, 26, SUB, TEXT, PANEL, 0, name);
            small(
                42,
                y + 40,
                313,
                &format!("Left and right   ·   {}", key.to_uppercase()),
            );
            btn(
                ROW + n as i32,
                365,
                y + 18,
                144,
                REG,
                !self.busy(),
                "Choose",
            );
            y += 89;
        }
        y = self.paging(y, self.found.len()) + 8;
        outside(SETS, 24, y, 247, REG, true, "Cancel");
        outside(SCAN, 281, y, 247, CTA, !self.busy(), "Scan again");
        y + 44
    }
    fn edit(&self, _key: &str, name: &str, new: bool) -> i32 {
        title(
            20,
            if new {
                "Name your hearing aids"
            } else {
                "Rename hearing aids"
            },
        );
        card(24, 76, 504, 237);
        body(44, 92, 460, "Pair name");
        item(NAME, 5, 44, 126, 464, 36, 0, 0, !self.busy(), name);
        note(
            44,
            176,
            464,
            60,
            if new {
                "Pairing pauses other Bluetooth devices. Leave both aids in pairing mode until this step finishes."
            } else {
                "This changes the name in OpenASHA only."
            },
        );
        btn(
            if self.busy() { PRIMARY } else { SETS },
            44,
            250,
            187,
            REG,
            self.interruptible(),
            "Cancel",
        );
        btn(
            ACCEPT,
            242,
            250,
            266,
            CTA,
            !self.busy(),
            if new { "Pair and save" } else { "Save name" },
        );
        if self.busy() {
            label(26, 326, 500, 36, BODY, WORKING, BG, 0, self.summary())
        }
        369
    }
    fn phone_page(&self) -> i32 {
        label(24, 20, 326, 42, TITLE, TEXT, BG, 0, "iPhone priority");
        outside(HOME, 400, 20, 128, REG, true, "Done");
        let pinned = self.phone_path().is_file();
        card(24, 76, 504, 234);
        label(
            44,
            95,
            460,
            30,
            HEAD,
            TEXT,
            PANEL,
            0,
            if pinned {
                if self.phone_blocked { "iPhone unavailable" } else { "Priority is on" }
            } else {
                "Switch between phone and PC"
            },
        );
        let description = if self.phone_blocked {
            "Check Bluetooth on your iPhone, then retry. Connecting may pause iPhone audio."
        } else if self.ready {
            "Select Release to phone on the playback screen to switch back. Stop listening to change priority."
        } else if self.busy() {
            self.summary()
        } else if pinned {
            "Connecting can pause iPhone audio. Check iPhone tests the connection without pausing playback."
        } else {
            "Pair your iPhone in Windows to let OpenASHA pause media when you connect."
        };
        note(44,140,460,84,description);
        if pinned {
            if self.phone_blocked {
                btn(RETRY_PHONE, 44, 245, 226, CTA, !self.stopping, "Retry iPhone");
            } else {
                btn(CHECK_PHONE, 44, 245, 226, CTA, !self.busy(), "Check iPhone");
            }
        }
        btn(
            FIND_PHONE,
            if pinned { 282 } else { 44 },
            245,
            if pinned { 226 } else { 464 },
            REG,
            !self.busy(),
            if pinned {
                "Turn off priority"
            } else {
                "Find paired iPhone"
            },
        );
        if let Some((_, name)) = self.candidate.as_ref().filter(|_| !pinned) {
            card(24, 324, 504, 123);
            label(44, 337, 460, 27, SUB, TEXT, PANEL, 0, name);
            btn(
                PIN_PHONE,
                44,
                389,
                464,
                CTA,
                !self.busy(),
                "Pause and enable",
            );
            return 447;
        }
        310
    }
    fn recovery(&self) -> i32 {
        title(20, "Setup and recovery");
        card(24, 76, 504, 165);
        label(44, 91, 462, 26, SUB, TEXT, PANEL, 0, "Check this PC");
        note(44,128,462,50,"Check the audio output, Bluetooth adapter and helper.");
        btn(VERIFY, 44, 183, 464, CTA, !self.busy(), "Run checks");
        card(24, 254, 504, 159);
        label(44, 268, 460, 26, SUB, TEXT, PANEL, 0, "Bluetooth helper");
        note(44,301,458,52,"Prepare the supported radio or restore the Windows driver after an interruption. Windows may ask for approval.");
        btn(PREPARE, 44, 357, 227, REG, !self.busy(), "Set up helper");
        btn(
            RESTORE,
            281,
            357,
            227,
            REG,
            !self.busy(),
            "Restore Bluetooth",
        );
        outside(HOME, 24, 431, 247, REG, true, "Done");
        if self.busy() {
            label(281, 431, 247, 42, BODY, WORKING, BG, 0, self.summary())
        } else {
            outside(UNINSTALL, 281, 431, 247, REG, true, "Remove helper")
        }
        477
    }
}
