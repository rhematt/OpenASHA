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
    pub fn oa_init() -> i32;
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
    fn oa_status(color: i32, message: *const u16, minimize: i32);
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
    fn color(&self) -> i32 {
        if self.error.is_some() {
            ERROR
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
                if w > 350 { 82 } else { 60 },
                16,
                0,
                value,
                true,
                "",
            );
            let start = pos + if w > 350 { 134 } else { 108 };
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
            if w > 350 {
                let signal = self.signal[n].map_or(String::new(), |s| format!("{s} dBm"));
                label(pos + 168, y, 58, 24, SMALL, OFF, PANEL, 1, &signal);
            }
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
        outside(OPEN, 8, 302, 139, REG, true, "Open app");
        outside(SETTINGS, 155, 302, 112, REG, true, "Settings");
        outside(2, 275, 302, 85, REG, true, "Exit");
        unsafe { oa_end(352) }
    }
    pub fn draw(&mut self) {
        let title = format!("OpenASHA · {} · {}", self.summary(), self.pair_name());
        unsafe {
            oa_status(
                self.color(),
                wide(&title).as_ptr(),
                self.options.tray as i32,
            );
            oa_begin(0, self.focus)
        }
        let tab = match self.view {
            View::Home | View::Details => HOME,
            View::Settings | View::Phone | View::Recovery => SETTINGS,
            _ => SETS,
        };
        for (n, s) in ["Playback", "Hearing aids", "Settings"].iter().enumerate() {
            let id = HOME + n as i32;
            outside(
                id,
                24 + n as i32 * 170,
                18,
                164,
                if id == tab { CHOSEN } else { REG },
                true,
                s,
            );
        }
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
            title(88, "Listen on your hearing aids");
            card(24, 147, 504, 201);
            label(
                44,
                165,
                464,
                28,
                HEAD,
                TEXT,
                PANEL,
                0,
                "Set up a stereo pair",
            );
            note(44,206,464,52,"Connect both ASHA hearing aids to this PC. Other devices on the same Bluetooth radio pause while you listen.");
            btn(NEW, 44, 282, 226, CTA, true, "Add hearing aids");
            btn(
                IMPORT,
                280,
                282,
                228,
                REG,
                self.can_import,
                "Copy saved pairs",
            );
            card(24, 364, 504, 134);
            body(44, 382, 460, "First time on this PC?");
            small(
                44,
                409,
                460,
                "Check your audio output and radio before connecting.",
            );
            btn(RECOVERY, 44, 440, 200, REG, true, "Device setup");
            return 498;
        }
        label(24, 80, 504, 40, TITLE, TEXT, BG, 0, self.pair_name());
        card(24, 131, 504, 181);
        self.status_line(44, 149, 460);
        self.batteries(44, 188, 464);
        self.buttons(44, 246, 464);
        card(24, 326, 504, 112);
        self.volume_row(44, 344, 464);
        let desc = if self.released {
            "Bluetooth is back on Windows. Resume to listen here."
        } else if self.ready {
            "Pause media before Stop. Audio may return to your speakers."
        } else if self.options.wait {
            "The radio switches when Windows plays audio."
        } else {
            "Other Bluetooth devices pause while the aids are connected."
        };
        label(26, 450, 500, 36, SMALL, OFF, BG, 0, desc);
        outside(DETAIL, 24, 498, 164, REG, true, "Device details");
        outside(MIXER, 194, 498, 164, REG, true, "Volume mixer");
        outside(SOUND, 364, 498, 164, REG, true, "Sound settings");
        540
    }
    fn settings(&self) -> i32 {
        title(74, "Settings");
        card(24, 123, 504, 193);
        label(42, 137, 266, 27, SUB, TEXT, PANEL, 0, "At sign-in");
        btn(SIGNIN, 340, 131, 170, REG, true, "Windows startup");
        for (n, s) in ["Dashboard", "Tray only", "Off"].iter().enumerate() {
            let mode = [1, 2, 0][n];
            btn(
                START + mode,
                42 + n as i32 * 158,
                182,
                152,
                if self.startup == mode { CHOSEN } else { REG },
                self.startup >= 0,
                s,
            )
        }
        check(
            AUTO,
            233,
            !self.selected.is_empty() && self.options.auto == self.selected,
            self.pair().is_some(),
            "Connect on startup",
        );
        check(
            WAIT,
            270,
            self.options.wait,
            !self.busy(),
            "Wait for Windows audio",
        );
        card(24, 328, 504, 118);
        label(42, 340, 450, 24, SUB, TEXT, PANEL, 0, "Window behaviour");
        check(
            MIN,
            368,
            self.options.tray,
            true,
            "Hide from Task View when minimized",
        );
        check(
            CLOSE,
            405,
            self.options.exit,
            true,
            "Stop and exit when the window closes",
        );
        outside(PHONE, 24, 460, 247, REG, true, "iPhone priority");
        outside(RECOVERY, 281, 460, 247, REG, true, "Setup and recovery");
        label(
            24,
            516,
            330,
            40,
            SMALL,
            OFF,
            BG,
            0,
            "OpenASHA  0.2.0  ·  Native preview",
        );
        outside(2, 372, 515, 156, REG, true, "Exit app");
        557
    }
    fn sets(&self) -> i32 {
        title(74, "Hearing aids");
        outside(NEW, 24, 127, 247, CTA, !self.busy(), "Add hearing aids");
        outside(
            IMPORT,
            281,
            127,
            247,
            REG,
            !self.busy() && self.can_import,
            "Copy saved pairs",
        );
        let mut y = 186;
        if self.pairs.is_empty() {
            card(24, y, 504, 120);
            label(44, y + 16, 460, 24, SUB, TEXT, PANEL, 0, "No saved pairs");
            note(44,y+52,460,53,"You can copy encrypted pairings from the installed OpenASHA app without entering pairing mode.");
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
        title(74, "Device details");
        card(24, 125, 504, 112);
        label(42, 137, 465, 26, SUB, TEXT, PANEL, 0, self.pair_name());
        small(
            42,
            166,
            465,
            "ASHA playback   ·   G.722   ·   16 kHz stereo",
        );
        small(
            42,
            196,
            465,
            "Calls use the microphone selected in Windows Sound.",
        );
        card(24, 249, 504, 200);
        label(42, 261, 465, 24, SUB, TEXT, PANEL, 0, "Audio delivery");
        let stats = &self.stats;
        for (n, value) in ["Ear", "Sent", "With audio", "Missed", "Peak"]
            .iter()
            .enumerate()
        {
            let pos = [42, 126, 208, 328, 423][n];
            small(pos, 293, if n == 2 { 104 } else { 80 }, value);
        }
        for n in 0..2 {
            let y = 318 + n as i32 * 25;
            body(42, y, 74, if n == 0 { "Left" } else { "Right" });
            body(126, y, 80, &stats.sent[n].to_string());
            body(208, y, 110, &stats.active[n].to_string());
            body(328, y, 81, &stats.missed[n].to_string());
            body(423, y, 80, &stats.output[n].to_string());
        }
        small(
            42,
            378,
            463,
            &format!(
                "Input peak {}   ·   Start {} ms   ·   Longest gap {} ms",
                stats.input, stats.start_ms, stats.longest
            ),
        );
        small(
            42,
            403,
            463,
            &format!(
                "Capture gaps {}   ·   Underruns {}   ·   Dropped {}",
                stats.gaps, stats.empty, stats.dropped
            ),
        );
        label(26,463,497,48,SMALL,OFF,BG,3,"Sent counts frames submitted to the radio. With audio counts frames with nonzero samples. Only you can confirm what you hear.");
        outside(SOUND, 24, 520, 245, REG, true, "Sound settings");
        outside(HOME, 281, 520, 247, REG, true, "Back to playback");
        let mut y = 577;
        for (side, info) in self.details.iter().enumerate() {
            if info.is_empty() {
                continue;
            }
            card(24, y, 504, 112);
            label(
                42,
                y + 10,
                464,
                22,
                SUB,
                TEXT,
                PANEL,
                0,
                if side == 0 { "Left aid" } else { "Right aid" },
            );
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
        title(74, "Add hearing aids");
        card(24, 130, 504, 222);
        label(
            44,
            147,
            458,
            30,
            HEAD,
            TEXT,
            PANEL,
            0,
            "Find a left and right aid",
        );
        note(44,191,458,90,"Put both aids in pairing mode near this PC. Scanning will briefly pause other Bluetooth devices. You can review the pair and choose a name before pairing.");
        btn(SETS, 44, 290, 190, REG, !self.busy(), "Back");
        let running = self.busy();
        btn(
            if running { PRIMARY } else { SCAN },
            244,
            290,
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
            label(26, 370, 500, 40, BODY, WORKING, BG, 0, self.summary())
        }
        415
    }
    fn results(&self) -> i32 {
        title(74, "Choose a pair");
        let mut y = 130;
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
            74,
            if new {
                "Name your hearing aids"
            } else {
                "Rename hearing aids"
            },
        );
        card(24, 130, 504, 237);
        body(44, 146, 460, "Pair name");
        item(NAME, 5, 44, 180, 464, 36, 0, 0, !self.busy(), name);
        note(
            44,
            230,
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
            304,
            187,
            REG,
            self.interruptible(),
            "Cancel",
        );
        btn(
            ACCEPT,
            242,
            304,
            266,
            CTA,
            !self.busy(),
            if new { "Pair and save" } else { "Save name" },
        );
        if self.busy() {
            label(26, 380, 500, 36, BODY, WORKING, BG, 0, self.summary())
        }
        423
    }
    fn phone_page(&self) -> i32 {
        title(74, "iPhone priority");
        let pinned = self.phone_path().is_file();
        card(24, 130, 504, 234);
        label(
            44,
            149,
            460,
            30,
            HEAD,
            TEXT,
            PANEL,
            0,
            if pinned {
                "Priority is on"
            } else {
                "Switch between phone and PC"
            },
        );
        note(44,194,460,84,"OpenASHA can pause media on a paired iPhone before connecting. Choose Release to phone to return. This does not answer calls or start phone playback.");
        btn(
            FIND_PHONE,
            44,
            299,
            464,
            REG,
            !self.busy(),
            if pinned {
                "Turn off priority"
            } else {
                "Find paired iPhone"
            },
        );
        if let Some((_, name)) = &self.candidate {
            card(24, 378, 504, 123);
            label(44, 391, 460, 27, SUB, TEXT, PANEL, 0, name);
            btn(
                PIN_PHONE,
                44,
                443,
                464,
                CTA,
                !self.busy(),
                "Test Pause and enable",
            );
        }
        outside(SETTINGS, 24, 518, 244, REG, true, "Back to settings");
        563
    }
    fn recovery(&self) -> i32 {
        title(74, "Setup and recovery");
        card(24, 130, 504, 165);
        label(44, 145, 462, 26, SUB, TEXT, PANEL, 0, "Check this PC");
        note(44,182,462,50,"Check the audio output, radio and existing helper without switching Bluetooth or playing audio.");
        btn(VERIFY, 44, 237, 464, CTA, !self.busy(), "Run checks");
        card(24, 308, 504, 159);
        label(44, 322, 460, 26, SUB, TEXT, PANEL, 0, "Bluetooth helper");
        note(44,355,458,52,"Prepare the supported radio or restore the Windows driver after an interruption. Windows may ask for approval.");
        btn(PREPARE, 44, 411, 227, REG, !self.busy(), "Set up helper");
        btn(
            RESTORE,
            281,
            411,
            227,
            REG,
            !self.busy(),
            "Restore Bluetooth",
        );
        outside(SETTINGS, 24, 485, 247, REG, true, "Back to settings");
        if self.busy() {
            label(281, 485, 247, 42, BODY, WORKING, BG, 0, self.summary())
        } else {
            outside(UNINSTALL, 281, 485, 247, REG, true, "Remove helper")
        }
        531
    }
}
