//! **Skoll** — ampli guitare à trois canaux (Clean, Crunch, Lead).
//!
//! Chaîne interne :
//! ```text
//! entrée ─► HP 80 Hz ─► brillance ─► [oversampling : étages de lampes] ─► tonestack
//!        ─► présence ─► étage de puissance ─► master
//! ```
//!
//! - **Clean** : un seul étage, peu de gain : le son reste clair même en attaquant fort.
//! - **Crunch** : deux étages, saturation moyenne (rock, blues).
//! - **Lead** : deux étages poussés et asymétriques (hard rock, metal).
//! - **Tonestack** : graves (110 Hz), médiums (700 Hz), aigus (2,5 kHz), comme sur un
//!   ampli à lampes classique ; **présence** : aigus après saturation (mordant).

use super::Effect;
use crate::db_to_gain;
use crate::filter::{Biquad, FilterKind};
use crate::oversampling::{Factor, Oversampler};

#[derive(Debug, Clone)]
pub struct Skoll {
    sample_rate: f32,
    factor: Factor,
    os: Oversampler,
    hp: Biquad,
    bright: Biquad,
    inter_hp: Biquad,
    inter_lp: Biquad,
    bass: Biquad,
    mid: Biquad,
    treble: Biquad,
    presence: Biquad,
    channel: u8,
    gain: f32,
    tone: [f32; 4],
    g1: f32,
    g2: f32,
    master: f32,
}

impl Default for Skoll {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            factor: Factor::X4,
            os: Oversampler::new(Factor::X4),
            hp: Biquad::default(),
            bright: Biquad::default(),
            inter_hp: Biquad::default(),
            inter_lp: Biquad::default(),
            bass: Biquad::default(),
            mid: Biquad::default(),
            treble: Biquad::default(),
            presence: Biquad::default(),
            channel: 1,
            gain: 5.0,
            tone: [0.0; 4],
            g1: 1.0,
            g2: 1.0,
            master: 1.0,
        }
    }
}

const LEAD_BIAS: f32 = 0.22;

impl Skoll {
    fn update(&mut self) {
        let fs = self.sample_rate;
        let os_rate = fs * self.factor as usize as f32;
        let g = self.gain.clamp(0.0, 10.0);
        // Gain par canal (en dB) : clean doux, crunch moyen, lead très poussé.
        let (g1_db, g2_db, bright_db) = match self.channel {
            0 => (g * 2.0, 0.0, 3.0),
            1 => (6.0 + g * 3.0, g * 1.5, 5.0),
            _ => (12.0 + g * 3.2, 6.0 + g * 2.0, 6.0),
        };
        self.g1 = db_to_gain(g1_db);
        self.g2 = db_to_gain(g2_db);
        self.hp.set(FilterKind::HighPass { freq: 80.0, q: 0.7 }, fs);
        self.bright.set(FilterKind::HighShelf { freq: 1_500.0, gain_db: bright_db }, fs);
        self.inter_hp.set(FilterKind::HighPass { freq: 40.0, q: 0.7 }, os_rate);
        self.inter_lp.set(FilterKind::LowPass { freq: 6_500.0, q: 0.7 }, os_rate);
        let [b, m, t, p] = self.tone;
        self.bass.set(FilterKind::LowShelf { freq: 110.0, gain_db: b }, fs);
        self.mid.set(FilterKind::Peak { freq: 700.0, q: 0.7, gain_db: m }, fs);
        self.treble.set(FilterKind::HighShelf { freq: 2_500.0, gain_db: t }, fs);
        self.presence.set(FilterKind::HighShelf { freq: 4_500.0, gain_db: p }, fs);
    }
}

impl Effect for Skoll {
    fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.os.prepare(sample_rate, self.factor);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        for f in [
            &mut self.hp,
            &mut self.bright,
            &mut self.inter_hp,
            &mut self.inter_lp,
            &mut self.bass,
            &mut self.mid,
            &mut self.treble,
            &mut self.presence,
        ] {
            f.reset();
        }
        self.os.reset();
    }

    fn set_params(&mut self, p: &[f32]) {
        self.channel = p[0].round().clamp(0.0, 2.0) as u8;
        self.gain = p[1];
        self.tone = [p[2], p[3], p[4], p[5]];
        self.master = db_to_gain(p[6]);
        self.update();
    }

    fn set_oversampling(&mut self, factor: Factor) {
        self.factor = factor;
        self.os.prepare(self.sample_rate, factor);
        self.update();
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let pre = self.bright.process_sample(self.hp.process_sample(x));
        let (g1, g2, channel) = (self.g1, self.g2, self.channel);
        let (hp, lp) = (&mut self.inter_hp, &mut self.inter_lp);
        let bias_offset = LEAD_BIAS.tanh();
        let driven = self.os.process_sample(pre, |v| match channel {
            // Clean : un étage, normalisé pour garder le niveau quel que soit le gain.
            0 => (g1 * v).tanh() / g1.tanh().max(0.3),
            1 => {
                let s = lp.process_sample(hp.process_sample((g1 * v).tanh()));
                (g2 * s).tanh()
            }
            _ => {
                let s = lp.process_sample(hp.process_sample((g1 * v).tanh()));
                (g2 * s + LEAD_BIAS).tanh() - bias_offset
            }
        });
        let toned = self
            .presence
            .process_sample(self.treble.process_sample(self.mid.process_sample(self.bass.process_sample(driven))));
        // Étage de puissance : légère compression douce.
        (toned * 1.1).tanh() * 0.6 * self.master
    }
}
