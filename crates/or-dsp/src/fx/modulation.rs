//! Effets de modulation : chorus, flanger, phaser, trémolo.
//!
//! Tous reposent sur un LFO (oscillateur lent) qui fait varier un retard (chorus,
//! flanger), la fréquence de filtres passe-tout (phaser) ou le volume (trémolo).

use super::util::{prewarp, DelayLine, Lfo, OnePole};
use super::Effect;
use crate::filter::{Biquad, FilterKind};

// --------------------------------------------------------------------------- Chorus

/// Chorus « basse » : le signal retardé est filtré en passe-haut pour que les graves
/// restent nets et centrés (seuls les médiums/aigus chatoient).
#[derive(Debug, Clone, Default)]
pub struct Chorus {
    sample_rate: f32,
    line: DelayLine,
    lfo: Lfo,
    hp: Biquad,
    depth: f32,
    mix: f32,
}

impl Effect for Chorus {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.line.allocate((0.040 * fs) as usize);
        self.reset();
    }
    fn reset(&mut self) {
        self.line.clear();
        self.lfo.reset();
        self.hp.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.lfo.set_rate(p[0], self.sample_rate);
        self.depth = p[1];
        self.hp.set(FilterKind::HighPass { freq: p[2], q: 0.707 }, self.sample_rate);
        self.mix = p[3];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        self.line.write(x);
        let ms = 12.0 + self.depth * 6.0 * self.lfo.sine();
        let wet = self.hp.process_sample(self.line.read(ms * 0.001 * self.sample_rate));
        x + wet * self.mix * 0.8
    }
}

// -------------------------------------------------------------------------- Flanger

#[derive(Debug, Clone, Default)]
pub struct Flanger {
    sample_rate: f32,
    line: DelayLine,
    lfo: Lfo,
    depth: f32,
    feedback: f32,
    mix: f32,
}

impl Effect for Flanger {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.line.allocate((0.010 * fs) as usize);
        self.reset();
    }
    fn reset(&mut self) {
        self.line.clear();
        self.lfo.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.lfo.set_rate(p[0], self.sample_rate);
        self.depth = p[1];
        self.feedback = p[2];
        self.mix = p[3];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let ms = 0.3 + self.depth * 4.0 * (0.5 + 0.5 * self.lfo.triangle());
        let wet = self.line.read(ms * 0.001 * self.sample_rate);
        self.line.write(x + wet * self.feedback);
        x * (1.0 - 0.5 * self.mix) + wet * 0.5 * self.mix
    }
}

// --------------------------------------------------------------------------- Phaser

const MAX_STAGES: usize = 8;

/// Cascade de filtres passe-tout du 1er ordre dont la fréquence est balayée : leurs
/// déphasages créent des creux mobiles dans le spectre une fois remélangés au direct.
#[derive(Debug, Clone, Default)]
pub struct Phaser {
    sample_rate: f32,
    lfo: Lfo,
    states: [f32; MAX_STAGES],
    stages: usize,
    depth: f32,
    feedback: f32,
    mix: f32,
    last: f32,
}

impl Effect for Phaser {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.stages = 4;
        self.reset();
    }
    fn reset(&mut self) {
        self.states = [0.0; MAX_STAGES];
        self.last = 0.0;
        self.lfo.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.lfo.set_rate(p[0], self.sample_rate);
        self.depth = p[1];
        self.feedback = p[2];
        self.stages = [4, 6, 8][(p[3].round() as usize).min(2)];
        self.mix = p[4];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let sweep = 0.5 + 0.5 * self.lfo.sine();
        let fc = 250.0 * 2f32.powf(self.depth * 4.0 * sweep);
        let t = prewarp(fc, self.sample_rate);
        let a = (t - 1.0) / (t + 1.0);

        let mut s = x + self.last * self.feedback;
        for z in self.states.iter_mut().take(self.stages) {
            let y = a * s + *z;
            *z = s - a * y;
            s = y;
        }
        self.last = s;
        x * (1.0 - 0.5 * self.mix) + s * 0.5 * self.mix
    }
}

// --------------------------------------------------------------------------- Trémolo

#[derive(Debug, Clone, Default)]
pub struct Tremolo {
    sample_rate: f32,
    lfo: Lfo,
    smooth: OnePole,
    depth: f32,
    square: bool,
}

impl Effect for Tremolo {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        // Adoucit les fronts du carré (sinon : clics).
        self.smooth.set_cutoff(60.0, fs);
        self.reset();
    }
    fn reset(&mut self) {
        self.lfo.reset();
        self.smooth.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.lfo.set_rate(p[0], self.sample_rate);
        self.depth = p[1];
        self.square = p[2].round() >= 1.0;
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let s = self.lfo.sine();
        let shape = if self.square { s.signum() } else { s };
        let lfo = self.smooth.lowpass(0.5 + 0.5 * shape);
        x * (1.0 - self.depth * lfo)
    }
}
