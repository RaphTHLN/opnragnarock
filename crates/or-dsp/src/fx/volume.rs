//! Effets de volume.
//!
//! - **Boost** : préampli propre qui pousse le signal (et l'ampli derrière lui), avec un
//!   correcteur graves/aigus façon « treble booster ».
//! - **Swell** : efface l'attaque de chaque note et fait monter le volume progressivement,
//!   comme un archet de violon ou une pédale de volume manœuvrée au pied.

use super::util::EnvFollower;
use super::Effect;
use crate::filter::{Biquad, FilterKind};
use crate::{db_to_gain, gain_to_db};

// ----------------------------------------------------------------------------- Boost

#[derive(Debug, Clone, Default)]
pub struct Boost {
    sample_rate: f32,
    gain: f32,
    bass: Biquad,
    treble: Biquad,
}

impl Effect for Boost {
    fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.reset();
    }
    fn reset(&mut self) {
        self.bass.reset();
        self.treble.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.gain = db_to_gain(p[0]);
        self.treble.set(FilterKind::HighShelf { freq: 2_000.0, gain_db: p[1] }, self.sample_rate);
        self.bass.set(FilterKind::LowShelf { freq: 150.0, gain_db: p[2] }, self.sample_rate);
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        self.treble.process_sample(self.bass.process_sample(x)) * self.gain
    }
}

// ----------------------------------------------------------------------------- Swell

#[derive(Debug, Clone)]
pub struct Swell {
    sample_rate: f32,
    env: EnvFollower,
    threshold_db: f32,
    step: f32,
    gain: f32,
    armed: bool,
}

impl Default for Swell {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            env: EnvFollower::default(),
            threshold_db: -40.0,
            step: 0.0,
            gain: 1.0,
            armed: true,
        }
    }
}

impl Effect for Swell {
    fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.env.set_times(1.0, 60.0, sample_rate);
        self.reset();
    }
    fn reset(&mut self) {
        self.env.reset();
        self.gain = 1.0;
        self.armed = true;
    }
    fn set_params(&mut self, p: &[f32]) {
        self.threshold_db = p[0];
        self.step = 1.0 / (p[1].max(1.0) * 0.001 * self.sample_rate);
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let level = gain_to_db(self.env.process(x));
        // Déclenchement sur le niveau instantané (l'enveloppe, plus lente, laisserait
        // passer le début de l'attaque) ; réarmement sur l'enveloppe (stable).
        if self.armed && gain_to_db(x.abs()) > self.threshold_db {
            // Nouvelle note : on repart du silence.
            self.armed = false;
            self.gain = 0.0;
        } else if level < self.threshold_db - 8.0 {
            self.armed = true;
        }
        self.gain = (self.gain + self.step).min(1.0);
        // Courbe en S : montée plus naturelle qu'une rampe linéaire.
        let g = self.gain * self.gain * (3.0 - 2.0 * self.gain);
        x * g
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swell_hides_the_attack() {
        let fs = 48_000.0;
        let mut s = Swell::default();
        s.prepare(fs);
        s.set_params(&[-40.0, 500.0]);
        // Silence puis une note : les 20 premières ms doivent être très atténuées,
        // le volume plein doit revenir après la durée de montée.
        for _ in 0..4_800 {
            s.process_sample(0.0);
        }
        let note = |n: usize| 0.5 * (std::f32::consts::TAU * 110.0 * n as f32 / fs).sin();
        let early: f32 = (0..960).map(|n| s.process_sample(note(n)).abs()).fold(0.0, f32::max);
        let late: f32 = (960..48_000).map(|n| s.process_sample(note(n)).abs()).skip(30_000).fold(0.0, f32::max);
        assert!(early < 0.05, "attaque audible : {early}");
        assert!(late > 0.45, "volume pas revenu : {late}");
    }
}
