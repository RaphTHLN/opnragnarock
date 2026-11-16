//! Pédale de saturation à trois caractères :
//! - **Crunch** : saturation douce et asymétrique (harmoniques paires, son « lampe ») ;
//! - **Overdrive** : `tanh` symétrique, plus compressé ;
//! - **Fuzz** : écrêtage dur et asymétrique, très riche en harmoniques.
//!
//! Le **blend** mélange le son direct : en basse, il garde la fondamentale propre.
//! La non-linéarité tourne en suréchantillonnage pour limiter l'aliasing.

use super::util::mix;
use super::Effect;
use crate::db_to_gain;
use crate::filter::{Biquad, FilterKind};
use crate::oversampling::{Factor, Oversampler};

#[derive(Debug, Clone)]
pub struct Drive {
    sample_rate: f32,
    mode: u8,
    gain: f32,
    tone: f32,
    level: f32,
    blend: f32,
    factor: Factor,
    hp: Biquad,
    tone_lp: Biquad,
    os: Oversampler,
}

impl Default for Drive {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            mode: 1,
            gain: 10.0,
            tone: 0.5,
            level: 1.0,
            blend: 0.6,
            factor: Factor::X4,
            hp: Biquad::default(),
            tone_lp: Biquad::default(),
            os: Oversampler::new(Factor::X4),
        }
    }
}

const CRUNCH_BIAS: f32 = 0.3;

impl Drive {
    fn update_tone(&mut self) {
        // Tonalité 0..1 → passe-bas de ~500 Hz à ~11 kHz.
        let fc = 500.0 * 2f32.powf(self.tone * 4.5);
        self.tone_lp.set(FilterKind::LowPass { freq: fc, q: 0.707 }, self.sample_rate);
    }
}

impl Effect for Drive {
    fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        // On coupe l'extrême grave avant saturation : sinon tout « bave ».
        self.hp.set(FilterKind::HighPass { freq: 60.0, q: 0.707 }, sample_rate);
        self.update_tone();
        self.os.prepare(sample_rate, self.factor);
        self.reset();
    }

    fn reset(&mut self) {
        self.hp.reset();
        self.tone_lp.reset();
        self.os.reset();
    }

    fn set_params(&mut self, p: &[f32]) {
        self.mode = p[0].round().clamp(0.0, 2.0) as u8;
        // Gain 0..10 → 0..40 dB ; la fuzz démarre plus haut.
        let extra = if self.mode == 2 { 12.0 } else { 0.0 };
        self.gain = db_to_gain(p[1] * 4.0 + extra);
        self.tone = p[2];
        self.level = db_to_gain(p[3]);
        self.blend = p[4];
        self.update_tone();
    }

    fn set_oversampling(&mut self, factor: Factor) {
        self.factor = factor;
        self.os.prepare(self.sample_rate, factor);
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let g = self.gain;
        let mode = self.mode;
        let pre = self.hp.process_sample(x);
        let shaped = self.os.process_sample(pre, |v| {
            let v = g * v;
            match mode {
                0 => (v + CRUNCH_BIAS).tanh() - CRUNCH_BIAS.tanh(),
                1 => v.tanh(),
                _ => v.clamp(-0.9, 0.6) * 1.2,
            }
        });
        let wet = self.tone_lp.process_sample(shaped) * 0.7 * self.level;
        mix(x, wet, self.blend)
    }
}
