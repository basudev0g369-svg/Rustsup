//! The call's voice changer, and how loud each side is, for the ring shown
//! around whoever is speaking.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::Instant;

pub const VOICES: [&str; 9] = [
    "Normal",
    "Deep",
    "Monster",
    "High",
    "Chipmunk",
    "Robot",
    "Radio",
    "Echo cave",
    "Alien",
];

static VOICE: AtomicU8 = AtomicU8::new(0);
/// When each side was last heard, in milliseconds since the first use.
static MIC_HEARD: AtomicU64 = AtomicU64::new(0);
static PEER_HEARD: AtomicU64 = AtomicU64::new(0);
static STATE: Mutex<Option<State>> = Mutex::new(None);

pub fn choose(voice: u8) {
    VOICE.store(voice.min(VOICES.len() as u8 - 1), Ordering::Relaxed);
}

pub fn chosen() -> u8 {
    VOICE.load(Ordering::Relaxed)
}

fn now_ms() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn loud(samples: impl ExactSizeIterator<Item = f32>) -> bool {
    let count = samples.len().max(1) as f32;
    (samples.map(|s| s * s).sum::<f32>() / count).sqrt() > 0.02
}

pub fn hear_peer(frame: &[i16]) {
    if loud(frame.iter().map(|&s| f32::from(s) / f32::from(i16::MAX))) {
        PEER_HEARD.store(now_ms(), Ordering::Relaxed);
    }
}

fn recent(at: &AtomicU64) -> bool {
    let at = at.load(Ordering::Relaxed);
    at != 0 && now_ms().saturating_sub(at) < 350
}

pub fn peer_speaking() -> bool {
    recent(&PEER_HEARD)
}

pub fn mic_speaking() -> bool {
    recent(&MIC_HEARD)
}

const DELAY: usize = 4096;
/// The stretch of sound the pitch shifter fades across.
const WINDOW: f32 = 640.0;

struct State {
    line: Vec<f32>,
    at: usize,
    phase: f32,
    clock: f32,
}

/// Changes the microphone's samples in place, and notes whether it was heard.
pub fn process(samples: &mut [f32], rate: u32) {
    if loud(samples.iter().copied()) {
        MIC_HEARD.store(now_ms(), Ordering::Relaxed);
    }
    let voice = chosen();
    if voice == 0 {
        return;
    }
    let mut guard = STATE.lock().unwrap_or_else(|p| p.into_inner());
    let state = guard.get_or_insert_with(|| State {
        line: vec![0.0; DELAY],
        at: 0,
        phase: 0.0,
        clock: 0.0,
    });
    for sample in samples {
        *sample = state.voice(*sample, voice, rate as f32);
    }
}

impl State {
    fn back(&self, delay: f32) -> f32 {
        let whole = delay as usize;
        let part = delay - whole as f32;
        let read = |d: usize| self.line[(self.at + DELAY - d % DELAY) % DELAY];
        read(whole) * (1.0 - part) + read(whole + 1) * part
    }

    /// Two read heads sweeping a delay line, cross-faded, move the pitch.
    fn pitch(&mut self, factor: f32) -> f32 {
        self.phase = (self.phase + (1.0 - factor) / WINDOW).rem_euclid(1.0);
        let other = (self.phase + 0.5).fract();
        let gain = |p: f32| (std::f32::consts::PI * p).sin();
        self.back(self.phase * WINDOW + 1.0) * gain(self.phase)
            + self.back(other * WINDOW + 1.0) * gain(other)
    }

    fn voice(&mut self, input: f32, voice: u8, rate: f32) -> f32 {
        self.at = (self.at + 1) % DELAY;
        self.line[self.at] = input;
        self.clock = (self.clock + 1.0 / rate).rem_euclid(1000.0);
        let turn = self.clock * std::f32::consts::TAU;
        let out = match voice {
            1 => self.pitch(0.78),
            2 => (self.pitch(0.6) * 1.8).tanh(),
            3 => self.pitch(1.3),
            4 => self.pitch(1.65),
            5 => input * (turn * 60.0).sin() * 1.4,
            6 => ((input - self.back(3.0)) * 4.0).clamp(-0.5, 0.5),
            7 => {
                let echoed = input + 0.45 * self.back(2400.0);
                self.line[self.at] = echoed;
                echoed
            }
            _ => self.pitch(1.0 + 0.25 * (turn * 5.0).sin()),
        };
        out.clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voice_stays_in_range() {
        for voice in 1..VOICES.len() as u8 {
            let mut state = State {
                line: vec![0.0; DELAY],
                at: 0,
                phase: 0.0,
                clock: 0.0,
            };
            let mut heard = 0.0f32;
            for index in 0..8000 {
                let input = (index as f32 * 0.17).sin() * 0.8;
                let out = state.voice(input, voice, 16_000.0);
                assert!(out.abs() <= 1.0);
                heard = heard.max(out.abs());
            }
            assert!(heard > 0.1, "voice {voice} is silent");
        }
    }
}
