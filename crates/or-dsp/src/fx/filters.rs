//! Effets de filtrage : auto-wah, égaliseur graphique, simulation de baffle.

use super::util::{mix, prewarp, EnvFollower};
use super::Effect;
use crate::filter::{Biquad, FilterKind};

// ------------------------------------------------------------------------- Auto-Wah

/// Filtre à variable d'état (SVF, topologie « TPT » d'Andrew Simper) dont la fréquence
/// suit l'enveloppe du jeu : plus tu attaques fort, plus le filtre s'ouvre.
#[derive(Debug, Clone, Default)]
pub struct EnvFilter {
    sample_rate: f32,
    env: EnvFollower,
    ic1: f32,
    ic2: f32,
    sens: f32,
    range: f32,
    k: f32,
    mode: u8,
    mix: f32,
}

impl Effect for EnvFilter {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.env.set_times(3.0, 120.0, fs);
        self.reset();
    }
    fn reset(&mut self) {
        self.env.reset();
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }
    fn set_params(&mut self, p: &[f32]) {
        self.sens = p[0];
        self.range = p[1];
        self.k = 1.0 / p[2].max(0.1);
        self.mode = p[3].round() as u8;
        self.mix = p[4];
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let e = self.env.process(x);
        let amount = (e * (1.0 + self.sens * 40.0)).min(1.0);
        let octaves = 1.0 + self.range * 5.0;
        let fc = 180.0 * 2f32.powf(amount * octaves);

        let g = prewarp(fc, self.sample_rate);
        let a1 = 1.0 / (1.0 + g * (g + self.k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;

        let y = match self.mode {
            0 => v2,                   // passe-bas
            1 => v1 * self.k,          // passe-bande (normalisé)
            _ => x - self.k * v1 - v2, // passe-haut
        };
        mix(x, y, self.mix)
    }
}

// ------------------------------------------------------------------------ EQ 5 bandes

const EQ_FREQS: [f32; 5] = [80.0, 250.0, 800.0, 2_500.0, 6_000.0];

#[derive(Debug, Clone, Default)]
pub struct GraphicEq {
    sample_rate: f32,
    bands: [Biquad; 5],
    gains: [f32; 5],
}

impl GraphicEq {
    fn update(&mut self) {
        for (i, band) in self.bands.iter_mut().enumerate() {
            let gain_db = self.gains[i];
            let freq = EQ_FREQS[i];
            let kind = match i {
                0 => FilterKind::LowShelf { freq, gain_db },
                4 => FilterKind::HighShelf { freq, gain_db },
                _ => FilterKind::Peak { freq, q: 1.0, gain_db },
            };
            band.set(kind, self.sample_rate);
        }
    }
}

impl Effect for GraphicEq {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.update();
        self.reset();
    }
    fn reset(&mut self) {
        self.bands.iter_mut().for_each(Biquad::reset);
    }
    fn set_params(&mut self, p: &[f32]) {
        self.gains.copy_from_slice(&p[..5]);
        self.update();
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        self.bands.iter_mut().fold(x, |s, b| b.process_sample(s))
    }
}

// -------------------------------------------------------------------------- Baffle

/// Simulation simplifiée de baffle par filtres (en attendant le chargeur d'IR) :
/// un haut-parleur de basse coupe les infra-graves et surtout les aigus, avec une
/// couleur propre à chaque format.
#[derive(Debug, Clone, Default)]
pub struct Cabinet {
    sample_rate: f32,
    model: u8,
    bright: f32,
    mix: f32,
    filters: [Biquad; 4],
}

impl Cabinet {
    fn update(&mut self) {
        let fs = self.sample_rate;
        // Brillance 0..1 → coupure des aigus ×0.6 .. ×1.6
        let b = 0.6 + self.bright;
        let [hp, low, mid, lp] = match self.model {
            // 4x10 : serré, présence haut-médium.
            0 => [
                FilterKind::HighPass { freq: 55.0, q: 0.8 },
                FilterKind::Peak { freq: 400.0, q: 1.2, gain_db: -3.0 },
                FilterKind::Peak { freq: 2_000.0, q: 1.0, gain_db: 4.0 },
                FilterKind::LowPass { freq: 5_000.0 * b, q: 0.9 },
            ],
            // 8x10 : énorme, bas-médium poussé.
            1 => [
                FilterKind::HighPass { freq: 45.0, q: 0.8 },
                FilterKind::Peak { freq: 120.0, q: 0.9, gain_db: 3.0 },
                FilterKind::Peak { freq: 500.0, q: 1.0, gain_db: -3.0 },
                FilterKind::LowPass { freq: 4_000.0 * b, q: 0.9 },
            ],
            // 1x15 : rond, vintage, peu d'aigus.
            2 => [
                FilterKind::HighPass { freq: 35.0, q: 0.7 },
                FilterKind::Peak { freq: 80.0, q: 0.8, gain_db: 4.0 },
                FilterKind::Peak { freq: 900.0, q: 1.0, gain_db: -2.0 },
                FilterKind::LowPass { freq: 2_800.0 * b, q: 0.8 },
            ],
            // --- Baffles guitare : coupure grave plus haute, bosse de présence. ---
            // 4x12 : gros, serré, le baffle du rock et du metal.
            3 => [
                FilterKind::HighPass { freq: 75.0, q: 0.8 },
                FilterKind::Peak { freq: 120.0, q: 1.0, gain_db: 3.0 },
                FilterKind::Peak { freq: 2_500.0, q: 1.2, gain_db: 4.0 },
                FilterKind::LowPass { freq: 5_000.0 * b, q: 1.1 },
            ],
            // 2x12 : équilibré, polyvalent.
            4 => [
                FilterKind::HighPass { freq: 90.0, q: 0.7 },
                FilterKind::Peak { freq: 220.0, q: 0.9, gain_db: 2.0 },
                FilterKind::Peak { freq: 2_000.0, q: 1.0, gain_db: 3.0 },
                FilterKind::LowPass { freq: 5_500.0 * b, q: 0.9 },
            ],
            // 1x12 : combo ouvert, médiums en avant (blues, jazz).
            _ => [
                FilterKind::HighPass { freq: 100.0, q: 0.7 },
                FilterKind::Peak { freq: 400.0, q: 0.8, gain_db: -2.0 },
                FilterKind::Peak { freq: 1_800.0, q: 0.9, gain_db: 5.0 },
                FilterKind::LowPass { freq: 4_500.0 * b, q: 0.9 },
            ],
        };
        for (f, k) in self.filters.iter_mut().zip([hp, low, mid, lp]) {
            f.set(k, fs);
        }
    }
}

impl Effect for Cabinet {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.update();
        self.reset();
    }
    fn reset(&mut self) {
        self.filters.iter_mut().for_each(Biquad::reset);
    }
    fn set_params(&mut self, p: &[f32]) {
        self.model = p[0].round() as u8;
        self.bright = p[1];
        self.mix = p[2];
        self.update();
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let y = self.filters.iter_mut().fold(x, |s, f| f.process_sample(s));
        mix(x, y, self.mix)
    }
}
