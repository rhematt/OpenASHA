// SPDX-License-Identifier: MIT
use super::Frame;
use std::f64::consts::PI;
use std::{ffi::c_void, ptr::NonNull};

const TAPS: usize = 145;
const SAMPLES: usize = 320;

extern "C" {
    fn g722_encoder_new(rate: i32, options: i32) -> *mut c_void;
    fn g722_encode(state: *mut c_void, input: *const i16, len: i32, output: *mut u8) -> i32;
    fn g722_encoder_destroy(state: *mut c_void) -> i32;
}

struct Encoder(Option<NonNull<c_void>>);

impl Encoder {
    fn encode(&mut self, samples: &[i16; SAMPLES], output: &mut [u8; 160]) -> Result<(), String> {
        if self.0.is_none() {
            // SAFETY: initialise the encoder for 16 kHz PCM16, 64 kbit/s, unpacked.
            self.0 = NonNull::new(unsafe { g722_encoder_new(64_000, 0) });
        }
        let encoder = self.0.ok_or("Could not allocate the G.722 encoder")?;
        // SAFETY: exactly 320 samples produce 160 bytes in this fixed mode.
        let used = unsafe {
            g722_encode(
                encoder.as_ptr(),
                samples.as_ptr(),
                SAMPLES as i32,
                output.as_mut_ptr(),
            )
        };
        if used != 160 {
            return Err("G.722 returned an invalid ASHA payload length".into());
        }
        Ok(())
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        if let Some(state) = self.0.take() {
            // SAFETY: this channel owns the encoder and releases it once.
            unsafe {
                g722_encoder_destroy(state.as_ptr());
            }
        }
    }
}

/// FIR decimator with history across packet boundaries. Only compute output
/// samples that survive decimation. Group delay is 72 samples at 48 kHz.
struct Decimator {
    taps: [f32; TAPS],
    tail: [[f32; 2]; TAPS - 1],
}

impl Decimator {
    fn new() -> Self {
        let mut taps = [0.0; TAPS];
        let fc = 7_300.0 / 48_000.0;
        for (i, h) in taps.iter_mut().enumerate() {
            let t = i as f64 - ((TAPS - 1) / 2) as f64;
            let x = 2.0 * PI * i as f64 / (TAPS - 1) as f64;
            let blackman = 0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos();
            let sinc = if t == 0.0 {
                2.0 * fc
            } else {
                (2.0 * PI * fc * t).sin() / (PI * t)
            };
            *h = (sinc * blackman) as f32;
        }
        let sum = taps.iter().sum::<f32>();
        for h in &mut taps {
            *h /= sum;
        }
        Self {
            taps,
            tail: [[0.0; 2]; TAPS - 1],
        }
    }

    fn filter(&mut self, pcm: &[i16; 1920], mono: bool) -> [[i16; 2]; SAMPLES] {
        let mut samples = [[0.0; 2]; TAPS - 1 + 960];
        samples[..TAPS - 1].copy_from_slice(&self.tail);
        for (dst, src) in samples[TAPS - 1..].iter_mut().zip(pcm.chunks_exact(2)) {
            *dst = [src[0] as f32, src[1] as f32];
        }
        self.tail.copy_from_slice(&samples[960..]);
        let mut output = [[0; 2]; SAMPLES];
        for (dst, window) in output.iter_mut().zip(samples.windows(TAPS).step_by(3)) {
            let mut l = 0.0;
            let mut r = 0.0;
            for (h, p) in self.taps.iter().zip(window) {
                l += h * p[0];
                r += h * p[1];
            }
            *dst = if mono {
                [((l + r) * 0.5).round() as i16; 2]
            } else {
                [l.round() as i16, r.round() as i16]
            };
        }
        output
    }
}

fn curve(level: u8) -> (f32, i8) {
    match level {
        0 => (0.0, -128),
        1..=30 => (10.0 * f32::from(level), -32),
        31..=35 => (300.0 + 40.0 * f32::from(level - 30), -32),
        _ => {
            let fraction = f32::from(level - 35) / 65.0;
            (
                (500.0 * (32768.0_f32 / 500.0).powf(fraction)).round(),
                -32 + (32.0 * fraction).round() as i8,
            )
        }
    }
}

pub(crate) struct Engine {
    filter: Decimator,
    channels: [Encoder; 2],
    gain: f32,
    level: u8,
    cooldown: u8,
    streaming: bool,
}

impl Engine {
    pub(crate) fn new(initial: u8) -> Self {
        Self {
            filter: Decimator::new(),
            channels: [Encoder(None), Encoder(None)],
            gain: 0.0,
            level: initial.min(30),
            cooldown: 0,
            streaming: false,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.channels = [Encoder(None), Encoder(None)];
        self.filter.tail.fill([0.; 2]);
        self.streaming = false;
        self.level = self.level.min(35);
        self.gain = 0.0;
        self.cooldown = 0;
    }

    fn step(&mut self, request: u8) {
        if request <= self.level {
            self.level = request;
        } else if self.cooldown == 0 {
            self.level += 1;
            self.cooldown = if self.level >= 70 { 10 } else { 5 };
        }
        self.cooldown = self.cooldown.saturating_sub(1);
    }

    pub(crate) fn encode(
        &mut self,
        pcm: &[i16; 1920],
        volume: u8,
        mono: bool,
    ) -> Result<Frame, String> {
        let input_peak = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
        let audible = input_peak >= 8;
        // Discarding idle frames must not advance either ear's predictor.
        if !self.streaming && !audible {
            return Ok(Frame {
                left: [0; 160],
                right: [0; 160],
                peaks: [0; 2],
                audible: false,
                attenuation: if volume == 0 { -128 } else { -32 },
                input_peak,
                output_peaks: [0; 2],
                underrun: false,
                dropped: 0,
                discontinuities: 0,
            });
        }
        self.streaming = true;
        self.step(volume);
        let (bound, attenuation) = curve(self.level);
        let planes = self.filter.filter(pcm, mono);
        let peak = planes
            .iter()
            .flatten()
            .map(|x| x.unsigned_abs())
            .max()
            .unwrap_or(0);
        let mut target = (bound / f32::from(peak.max(500))).min(1.0);
        if self.gain > 0.0 && self.level < 100 {
            target = target.min(self.gain * 1.08);
        }
        let mut frame = Frame {
            left: [0; 160],
            right: [0; 160],
            peaks: [0; 2],
            audible,
            attenuation,
            input_peak,
            output_peaks: [0; 2],
            underrun: false,
            dropped: 0,
            discontinuities: 0,
        };
        for (side, out) in [&mut frame.left, &mut frame.right].into_iter().enumerate() {
            let mut max = 0u16;
            let mut samples = [0i16; SAMPLES];
            for (i, value) in samples.iter_mut().enumerate() {
                let gain = if self.level == 100 {
                    1.0
                } else {
                    let t = (i + 1) as f32 / SAMPLES as f32;
                    target.min(self.gain + (target - self.gain) * t)
                };
                let sample = (f32::from(planes[i][side]) * gain).round() as i16;
                max = max.max(sample.unsigned_abs());
                *value = sample;
            }
            self.channels[side].encode(&samples, out)?;
            frame.output_peaks[side] = max;
            if max > 0 {
                let dbfs =
                    20.0 * (f32::from(max) / 32768.0).log10() + f32::from(attenuation) * 0.375;
                frame.peaks[side] = (100.0 + dbfs).round().clamp(0.0, 100.0) as u8;
            }
        }
        self.gain = target;
        Ok(frame)
    }
}
