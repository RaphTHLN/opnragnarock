//! Effets de mouvement : vibrato, cabine rotative, modulateur en anneau.

use std::f32::consts::TAU;

use super::util::{DelayLine, Lfo};
use super::Effect;
use crate::filter::{Biquad, FilterKind};

// -------------------------------------------------------------------------- Vibrato

/// Vibrato : la hauteur ondule (retard modulé, sans signal direct à 100 %).
#[derive(Debug, Clone, Default)]
pub struct Vibrato {
    sample_rate: f32,
    line: DelayLine,
    lfo: Lfo,
    depth: f32,
    mix: f32,
}

impl Effect for Vibrato {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.line.allocate((0.012 * fs) as usize);
        self.reset();
    }
    fn reset(&mut self) {
        self.line.clear();
        self.lfo.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.lfo.set_rate(p[0], self.sample_rate);
        self.depth = p[1];
        self.mix = p[2];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        self.line.write(x);
        let ms = 1.0 + self.depth * 4.0 * (0.5 + 0.5 * self.lfo.sine());
        let wet = self.line.read(ms * 0.001 * self.sample_rate);
        x + (wet - x) * self.mix
    }
}

// --------------------------------------------------------------------------- Rotary

/// Cabine rotative (type Leslie) : les aigus passent par un pavillon qui tourne vite,
/// les graves par un tambour plus lent. La rotation crée un effet Doppler (la hauteur
/// ondule) et une variation de volume. Passer de lent à rapide accélère progressivement,
/// comme une vraie cabine.
#[derive(Debug, Clone, Default)]
pub struct Rotary {
    sample_rate: f32,
    split_lp: Biquad,
    split_hp: Biquad,
    horn: DelayLine,
    drum: DelayLine,
    horn_phase: f32,
    drum_phase: f32,
    horn_hz: f32,
    drum_hz: f32,
    fast: bool,
    depth: f32,
    mix: f32,
}

impl Effect for Rotary {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.split_lp.set(FilterKind::LowPass { freq: 800.0, q: 0.707 }, fs);
        self.split_hp.set(FilterKind::HighPass { freq: 800.0, q: 0.707 }, fs);
        self.horn.allocate((0.01 * fs) as usize);
        self.drum.allocate((0.01 * fs) as usize);
        self.horn_hz = 0.8;
        self.drum_hz = 0.7;
        self.reset();
    }
    fn reset(&mut self) {
        self.split_lp.reset();
        self.split_hp.reset();
        self.horn.clear();
        self.drum.clear();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.fast = p[0].round() >= 1.0;
        self.depth = p[1];
        self.mix = p[2];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let fs = self.sample_rate;
        // Le pavillon, léger, accélère plus vite que le lourd tambour.
        let (horn_target, drum_target) = if self.fast { (6.8, 5.9) } else { (0.8, 0.7) };
        self.horn_hz += (horn_target - self.horn_hz) * (1.5 / fs);
        self.drum_hz += (drum_target - self.drum_hz) * (0.5 / fs);
        self.horn_phase = (self.horn_phase + self.horn_hz / fs).fract();
        self.drum_phase = (self.drum_phase + self.drum_hz / fs).fract();
        let hs = (self.horn_phase * TAU).sin();
        let ds = (self.drum_phase * TAU).sin();

        self.horn.write(self.split_hp.process_sample(x));
        self.drum.write(self.split_lp.process_sample(x));
        let d = self.depth;
        let horn = self.horn.read(0.0015 * fs * (1.0 + 0.6 * d * hs)) * (1.0 + 0.35 * d * hs);
        let drum = self.drum.read(0.002 * fs * (1.0 + 0.3 * d * ds)) * (1.0 + 0.15 * d * ds);
        x + (horn + drum - x) * self.mix
    }
}

// -------------------------------------------------------------------------- Ring Mod

/// Modulateur en anneau : multiplie le signal par une sinusoïde. Donne des sons
/// métalliques, de cloche ou de robot (les fréquences ne sont plus harmoniques).
#[derive(Debug, Clone, Default)]
pub struct RingMod {
    sample_rate: f32,
    phase: f32,
    freq: f32,
    mix: f32,
}

impl Effect for RingMod {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.reset();
    }
    fn reset(&mut self) {
        self.phase = 0.0;
    }
    fn set_params(&mut self, p: &[f32]) {
        self.freq = p[0];
        self.mix = p[1];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        self.phase = (self.phase + self.freq / self.sample_rate).fract();
        let wet = x * (self.phase * TAU).sin();
        x + (wet - x) * self.mix
    }
}
