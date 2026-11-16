//! **Thrash** : distorsion métal à haut gain.
//!
//! Recette des sons thrash (années 80) adaptée à la basse :
//! 1. **Tight** : passe-haut réglable *avant* la saturation. Moins de graves qui
//!    saturent = attaque serrée, palm-mute précis, pas de « bouillie ».
//! 2. **Poussée de médiums** avant saturation (~1 kHz) : c'est elle qui donne le
//!    mordant agressif.
//! 3. **Deux étages de saturation en cascade** (comme deux étages de préampli à lampes),
//!    séparés par un filtre, le tout suréchantillonné.
//! 4. **Égalisation après saturation** : médiums creusés (le fameux « scoop ») et
//!    présence dans les aigus.
//! 5. **Blend** avec le son direct, pour que la basse garde sa fondamentale.

use super::util::mix;
use super::Effect;
use crate::db_to_gain;
use crate::filter::{Biquad, FilterKind};
use crate::oversampling::{Factor, Oversampler};

#[derive(Debug, Clone)]
pub struct Thrash {
    sample_rate: f32,
    factor: Factor,
    os: Oversampler,
    tight: Biquad,
    push: Biquad,
    /// Filtre entre les deux étages (à la fréquence suréchantillonnée).
    inter_hp: Biquad,
    inter_lp: Biquad,
    scoop: Biquad,
    presence: Biquad,
    fizz: Biquad,
    gain1: f32,
    gain2: f32,
    tight_hz: f32,
    mid_db: f32,
    presence_db: f32,
    level: f32,
    blend: f32,
}

impl Default for Thrash {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            factor: Factor::X4,
            os: Oversampler::new(Factor::X4),
            tight: Biquad::default(),
            push: Biquad::default(),
            inter_hp: Biquad::default(),
            inter_lp: Biquad::default(),
            scoop: Biquad::default(),
            presence: Biquad::default(),
            fizz: Biquad::default(),
            gain1: 1.0,
            gain2: 1.0,
            tight_hz: 150.0,
            mid_db: -4.0,
            presence_db: 3.0,
            level: 1.0,
            blend: 0.5,
        }
    }
}

/// Biais du 2ᵉ étage : asymétrie = harmoniques paires, son plus « lampe ».
const BIAS: f32 = 0.25;

impl Thrash {
    fn update_filters(&mut self) {
        let fs = self.sample_rate;
        let os_rate = fs * self.factor as usize as f32;
        self.tight.set(FilterKind::HighPass { freq: self.tight_hz, q: 0.7 }, fs);
        self.push.set(FilterKind::Peak { freq: 1_000.0, q: 0.8, gain_db: 8.0 }, fs);
        self.inter_hp.set(FilterKind::HighPass { freq: 90.0, q: 0.7 }, os_rate);
        self.inter_lp.set(FilterKind::LowPass { freq: 7_000.0, q: 0.7 }, os_rate);
        self.scoop.set(FilterKind::Peak { freq: 650.0, q: 0.9, gain_db: self.mid_db }, fs);
        self.presence.set(FilterKind::HighShelf { freq: 3_200.0, gain_db: self.presence_db }, fs);
        self.fizz.set(FilterKind::LowPass { freq: 6_500.0, q: 0.8 }, fs);
    }
}

impl Effect for Thrash {
    fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.os.prepare(sample_rate, self.factor);
        self.update_filters();
        self.reset();
    }

    fn reset(&mut self) {
        for f in [
            &mut self.tight,
            &mut self.push,
            &mut self.inter_hp,
            &mut self.inter_lp,
            &mut self.scoop,
            &mut self.presence,
            &mut self.fizz,
        ] {
            f.reset();
        }
        self.os.reset();
    }

    fn set_params(&mut self, p: &[f32]) {
        // Gain 0..10 réparti sur les deux étages : jusqu'à ~+66 dB au total.
        let g = p[0].clamp(0.0, 10.0);
        self.gain1 = db_to_gain(6.0 + g * 3.0);
        self.gain2 = db_to_gain(4.0 + g * 2.6);
        self.tight_hz = p[1];
        self.mid_db = p[2];
        self.presence_db = p[3];
        self.level = db_to_gain(p[4]);
        self.blend = p[5];
        self.update_filters();
    }

    fn set_oversampling(&mut self, factor: Factor) {
        self.factor = factor;
        self.os.prepare(self.sample_rate, factor);
        self.update_filters();
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let pre = self.push.process_sample(self.tight.process_sample(x));
        let (g1, g2) = (self.gain1, self.gain2);
        let (hp, lp) = (&mut self.inter_hp, &mut self.inter_lp);
        let bias_offset = BIAS.tanh();
        let driven = self.os.process_sample(pre, |v| {
            let s1 = (g1 * v).tanh();
            let s1 = lp.process_sample(hp.process_sample(s1));
            (g2 * s1 + BIAS).tanh() - bias_offset
        });
        let shaped = self.fizz.process_sample(self.presence.process_sample(self.scoop.process_sample(driven)));
        mix(x, shaped * 0.6 * self.level, self.blend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::FxKind;

    #[test]
    fn saturates_with_sane_level() {
        let fs = 48_000.0;
        let mut fx = Thrash::default();
        fx.prepare(fs);
        let mut p = FxKind::Thrash.default_params();
        p[5] = 1.0; // 100 % saturé
        fx.set_params(&p);

        // Note grave jouée doucement puis fort : la saturation doit écraser l'écart.
        let mut peak = |amp: f32| {
            (0..48_000)
                .map(|n| fx.process_sample(amp * (std::f32::consts::TAU * 82.4 * n as f32 / fs).sin()))
                .skip(24_000)
                .fold(0.0f32, |m, y| m.max(y.abs()))
        };
        let soft = peak(0.05);
        let loud = peak(0.8);
        assert!(loud > 0.05 && loud < 1.5, "niveau de sortie : {loud}");
        // 24 dB d'écart en entrée → bien moins en sortie (compression par saturation).
        assert!(loud / soft < 4.0, "pas assez de saturation : {soft} → {loud}");
    }
}
