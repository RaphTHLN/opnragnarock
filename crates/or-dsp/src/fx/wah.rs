//! **Wah-wah** classique : filtre passe-bande résonant balayé entre ~350 Hz et ~2,2 kHz.
//! En mode « Pédale », la position est réglée par le potard (automatisable dans un DAW,
//! ou au pied via un contrôleur MIDI plus tard) ; en mode « Auto », un LFO la fait bouger.

use super::util::{mix, prewarp, Lfo};
use super::Effect;

#[derive(Debug, Clone, Default)]
pub struct Wah {
    sample_rate: f32,
    lfo: Lfo,
    ic1: f32,
    ic2: f32,
    auto: bool,
    position: f32,
    current: f32,
    k: f32,
    mix: f32,
}

impl Effect for Wah {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.reset();
    }
    fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
        self.lfo.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.auto = p[0].round() >= 1.0;
        self.position = p[1];
        self.lfo.set_rate(p[2], self.sample_rate);
        self.k = 1.0 / p[3].max(0.5);
        self.mix = p[4];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let target = if self.auto { 0.5 + 0.5 * self.lfo.sine() } else { self.position };
        // Glissement doux de la « pédale ».
        self.current += (target - self.current) * 0.003;
        let fc = 350.0 * (2_200.0f32 / 350.0).powf(self.current);
        let g = prewarp(fc, self.sample_rate);
        let a1 = 1.0 / (1.0 + g * (g + self.k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        mix(x, v1 * self.k * 1.6, self.mix)
    }
}
