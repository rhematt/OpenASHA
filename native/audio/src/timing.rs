// SPDX-License-Identifier: MIT
use super::BLOCK;
use std::time::{Duration, Instant};

const MIN_GAP: Duration = Duration::from_millis(16);

/// Keep the original 20 ms cadence through small delays, but never burst a
/// backlog of frames. Ignore whole elapsed slots after a long operation.
pub(super) struct Cadence {
    ideal: Instant,
    earliest: Instant,
}
impl Cadence {
    pub fn new(now: Instant) -> Self {
        Self { ideal: now + BLOCK, earliest: now + BLOCK }
    }
    pub fn due(&self) -> Instant { self.ideal.max(self.earliest) }
    pub fn advance(&mut self, now: Instant) {
        let late = now.saturating_duration_since(self.ideal);
        let phase = Duration::from_nanos((late.as_nanos() % BLOCK.as_nanos()) as u64);
        self.ideal = now + (BLOCK - phase);
        self.sent(now);
    }
    pub fn sent(&mut self, now: Instant) { self.earliest = now + MIN_GAP; }
}

pub(super) const FRESH_MS: u64 = 1_000;
const LIMIT_MS: u64 = 3_000;
const VERIFY_MS: u64 = 80;

#[derive(Default)]
pub(super) struct MuteWatch {
    pub confirmed: u64,
    pub longest_ms: u64,
    pub checks: u32,
    last_check: Option<u64>,
}
impl MuteWatch {
    pub fn observe(&mut self, tick: u64, now: u64) -> Result<(), String> {
        if tick > now || tick < self.confirmed {
            return Err("Invalid speaker confirmation time.".into());
        }
        self.confirmed = tick;
        Ok(())
    }

    // A direct check only covers one short interval. It never renews the
    // guard's own heartbeat or extends the absolute shutdown deadline.
    pub fn ensure(
        &mut self,
        now: u64,
        check: impl FnOnce() -> Result<u64, String>,
    ) -> Result<(), String> {
        let age = now.saturating_sub(self.confirmed);
        self.longest_ms = self.longest_ms.max(age);
        if age < FRESH_MS {
            self.last_check = None;
            return Ok(());
        }
        if age >= LIMIT_MS {
            return Err("Speaker protection stalled for 3 seconds. Check Windows output.".into());
        }
        if self.last_check.is_some_and(|t| now.saturating_sub(t) < VERIFY_MS) {
            return Ok(());
        }
        self.checks = self.checks.saturating_add(1);
        let end = check()?;
        if end < now || end - now >= VERIFY_MS || end.saturating_sub(self.confirmed) >= LIMIT_MS {
            return Err("Speaker mute could not be verified in time.".into());
        }
        self.last_check = Some(now);
        Ok(())
    }
}
