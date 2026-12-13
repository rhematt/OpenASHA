// SPDX-License-Identifier: MIT
//! Priority decisions contain no device identifiers and perform no I/O.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Connect,    // Connect, Resume, Retry, or an explicit setup test
    SignIn,     // Automatic launch is not a request to interrupt the phone
    Play,       // New Windows media transport playback
    AppAudio,   // Sustained non-system output without media transport controls
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback { Paused, Playing, Seeking }

pub fn playback(value: &[u8]) -> Option<Playback> {
    // AMS Player / PlaybackInfo. Even a truncated attribute can contain
    // the complete first field. Require its delimiter, reject unknown flags.
    match value {
        [0, 1, 0 | 1, state, b',', ..] => match state {
            b'0' => Some(Playback::Paused),
            b'1' => Some(Playback::Playing),
            b'2' | b'3' => Some(Playback::Seeking),
            _ => None,
        },
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision { Take, Pause, Yield, Unavailable }

// Sign-in behaviour is independent of the existence of a saved phone.
pub fn wait_for_audio(always: bool, startup: bool, remote: bool, immediate: bool) -> bool {
    always || (startup && !remote && !immediate)
}

// Only explicit opt-in to the separate media remote permits GATT access.
// A saved identifier alone must never gate ASHA or pause another device.
pub fn use_remote(enabled: bool, saved: bool, bypass: bool) -> bool {
    enabled && saved && !bypass
}

pub fn choose(intent: Intent, phone: Playback, can_pause: Option<bool>, live: bool) -> Decision {
    if matches!(intent, Intent::Play | Intent::AppAudio) && !live {
        return Decision::Yield;
    }
    match phone {
        Playback::Paused => Decision::Take,
        Playback::Seeking => Decision::Yield,
        Playback::Playing if intent == Intent::SignIn => Decision::Yield,
        Playback::Playing if can_pause == Some(false) => Decision::Unavailable,
        Playback::Playing => Decision::Pause,
    }
}

/// Observe all Windows players as one source. An unpaused stream at the
/// point of release must not immediately steal priority back.
pub struct ReturnGate {
    armed: bool,
    ticks: u8,
    quiet: u8,
    sound: u8,
    audio_armed: bool,
}
impl ReturnGate {
    pub fn new(confirmed_idle: bool, initial_wait: bool) -> Self {
        Self { armed: confirmed_idle || initial_wait, ticks: 0, quiet: 0,
               sound: 0, audio_armed: initial_wait }
    }
    // A Windows mixer peak can lag loopback capture. Keep checking sustained
    // audio if the first sample couldn't be attributed to an app.
    pub fn retry_app(&mut self) {
        self.audio_armed = true;
        self.sound = 16;
    }
    // One sample per 60 ms, regardless of frame count in the capture queue.
    pub fn sample(&mut self, playing: Option<bool>, audible: bool) -> Option<Intent> {
        if playing == Some(false) {
            self.armed = true;
        }
        if playing == Some(true) && self.armed {
            self.ticks = self.ticks.saturating_add(1);
            if self.ticks >= 3 {
                self.armed = false;
                self.ticks = 0;
                return Some(Intent::Play);
            }
        } else {
            self.ticks = 0;
        }
        // After a handoff require a full quiet interval, then sustained
        // audio. A short alert, missing sample, or ongoing game is not Play.
        if playing != Some(false) {
            self.sound = 0;
            self.quiet = 0;
            self.audio_armed = false;
        } else if audible {
            self.quiet = 0;
            if self.audio_armed {
                self.sound = self.sound.saturating_add(1);
                if self.sound >= 20 {
                    self.audio_armed = false;
                    self.sound = 0;
                    return Some(Intent::AppAudio);
                }
            }
        } else {
            self.sound = 0;
            self.quiet = self.quiet.saturating_add(1);
            if self.quiet >= 15 { self.audio_armed = true; }
        }
        None
    }
}
