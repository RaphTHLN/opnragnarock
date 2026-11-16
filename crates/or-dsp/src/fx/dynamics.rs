//! Compresseur : réduit l'écart de volume entre notes fortes et faibles.
//!
//! Au-dessus du seuil, chaque dB en plus n'en donne que `1/ratio` en sortie.
//! L'attaque règle la vitesse de réaction : une attaque lente laisse passer le « clac »
//! du slap avant de compresser.

use super::util::{mix, time_coef};
use super::Effect;
use crate::{db_to_gain, gain_to_db};

#[derive(Debug, Clone)]
pub struct Compressor {
    sample_rate: f32,
    threshold_db: f32,
    ratio: f32,
    attack_ms: f32,
    release_ms: f32,
    makeup: f32,
    mix: f32,
    att: f32,
    rel: f32,
    /// Réduction de gain courante (dB, ≥ 0).
    gr_db: f32,
}

impl Default for Compressor {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            threshold_db: -24.0,
            ratio: 4.0,
            attack_ms: 8.0,
            release_ms: 150.0,
            makeup: 1.0,
            mix: 1.0,
            att: 0.0,
            rel: 0.0,
            gr_db: 0.0,
        }
    }
}

impl Compressor {
    fn update_coefs(&mut self) {
        self.att = time_coef(self.attack_ms, self.sample_rate);
        self.rel = time_coef(self.release_ms, self.sample_rate);
    }

    /// Réduction de gain actuelle, pour un éventuel affichage.
    pub fn gain_reduction_db(&self) -> f32 {
        self.gr_db
    }
}

impl Effect for Compressor {
    fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.update_coefs();
        self.reset();
    }

    fn reset(&mut self) {
        self.gr_db = 0.0;
    }

    fn set_params(&mut self, p: &[f32]) {
        self.threshold_db = p[0];
        self.ratio = p[1].max(1.0);
        self.attack_ms = p[2];
        self.release_ms = p[3];
        self.makeup = db_to_gain(p[4]);
        self.mix = p[5];
        self.update_coefs();
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let level = gain_to_db(x.abs());
        let over = level - self.threshold_db;
        let target = if over > 0.0 { over * (1.0 - 1.0 / self.ratio) } else { 0.0 };
        let c = if target > self.gr_db { self.att } else { self.rel };
        self.gr_db = target + c * (self.gr_db - target);
        let y = x * db_to_gain(-self.gr_db) * self.makeup;
        mix(x, y, self.mix)
    }
}
