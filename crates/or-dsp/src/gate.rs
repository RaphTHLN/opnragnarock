//! Noise gate : coupe le signal quand il passe sous un seuil (souffle, buzz des micros
//! quand on ne joue pas).
//!
//! Fonctionnement :
//! - un *suiveur d'enveloppe* estime le niveau du signal (montée rapide, descente lente) ;
//! - si le niveau dépasse `threshold`, la porte s'ouvre ; elle ne se referme que sous
//!   `threshold - hysteresis` (évite que la porte « bégaie » autour du seuil) ;
//! - le gain appliqué glisse doucement entre 0 et 1 (attaque / relâchement) pour éviter
//!   les clics.

use crate::{gain_to_db, Processor};

#[derive(Debug, Clone)]
pub struct NoiseGate {
    pub threshold_db: f32,
    pub hysteresis_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,

    sample_rate: f32,
    env: f32,
    gain: f32,
    open: bool,
}

impl Default for NoiseGate {
    fn default() -> Self {
        Self {
            threshold_db: -60.0,
            hysteresis_db: 6.0,
            attack_ms: 1.0,
            release_ms: 80.0,
            sample_rate: 48_000.0,
            env: 0.0,
            gain: 0.0,
            open: false,
        }
    }
}

/// Coefficient d'un lissage exponentiel d'une durée donnée.
#[inline]
fn coef(ms: f32, sample_rate: f32) -> f32 {
    (-1.0 / (ms.max(0.01) * 0.001 * sample_rate)).exp()
}

impl Processor for NoiseGate {
    fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.reset();
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.gain = 0.0;
        self.open = false;
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        // Suiveur d'enveloppe : attaque 0.5 ms, relâchement 50 ms.
        let level = x.abs();
        let c = if level > self.env { coef(0.5, self.sample_rate) } else { coef(50.0, self.sample_rate) };
        self.env = level + c * (self.env - level);

        let env_db = gain_to_db(self.env);
        if env_db > self.threshold_db {
            self.open = true;
        } else if env_db < self.threshold_db - self.hysteresis_db {
            self.open = false;
        }

        let (target, ms) = if self.open { (1.0, self.attack_ms) } else { (0.0, self.release_ms) };
        let c = coef(ms, self.sample_rate);
        self.gain = target + c * (self.gain - target);
        x * self.gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silences_noise_and_passes_signal() {
        let mut g = NoiseGate { threshold_db: -40.0, ..Default::default() };
        g.prepare(48_000.0);
        // Bruit très faible (-80 dB) : doit être coupé.
        let mut out = 0.0f32;
        for n in 0..48_000 {
            let y = g.process_sample(1e-4 * if n % 2 == 0 { 1.0 } else { -1.0 });
            out = out.max(y.abs());
        }
        assert!(out < 1e-5);
        // Signal fort : doit passer.
        let mut last = 0.0;
        for _ in 0..4_800 {
            last = g.process_sample(0.5);
        }
        assert!((last - 0.5).abs() < 1e-3);
    }
}
