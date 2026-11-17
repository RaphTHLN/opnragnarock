//! **Fenrir** — ampli basse « boîte grise ».
//!
//! Chaîne interne :
//! ```text
//!            ┌─────────────── voie claire ───────────────┐
//! entrée ─► HP 35 Hz ─┤                                           ├─► mix ─► EQ 3 bandes ─► volume
//!            └─► pré-accent ─► [oversampling: tanh asym.] ─► LP ─┘
//! ```
//!
//! - **HP 35 Hz** : supprime les infrabasses inaudibles qui mangent la dynamique.
//! - **Pré-accentuation** : on booste les médiums *avant* la saturation, ce qui les fait
//!   saturer davantage que les graves ; les graves restent ronds (comportement typique
//!   des amplis basse).
//! - **tanh asymétrique** : `tanh(g·x + b) - tanh(b)`. Le biais `b` rend la courbe
//!   asymétrique ⇒ harmoniques paires, plus « chaudes », comme une lampe.
//! - **Blend** : mélange voie claire / voie saturée. Indispensable en basse pour garder
//!   la fondamentale propre sous la saturation.
//! - **EQ 3 bandes** façon tonestack : graves (shelf 100 Hz), médiums (cloche 500 Hz),
//!   aigus (shelf 3 kHz).

use crate::filter::{Biquad, FilterKind};
use crate::oversampling::{Factor, Oversampler};
use crate::{db_to_gain, Processor};

/// Réglages de Fenrir (valeurs « humaines », converties en interne).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FenrirSettings {
    /// Gain du préampli, 0..=10.
    pub drive: f32,
    /// 0 = tout clair, 1 = tout saturé.
    pub blend: f32,
    pub bass_db: f32,
    pub mid_db: f32,
    pub treble_db: f32,
    pub volume_db: f32,
}

impl Default for FenrirSettings {
    fn default() -> Self {
        Self { drive: 4.0, blend: 0.5, bass_db: 0.0, mid_db: 0.0, treble_db: 0.0, volume_db: 0.0 }
    }
}

#[derive(Debug, Clone)]
pub struct Fenrir {
    settings: FenrirSettings,
    sample_rate: f32,
    os_factor: Factor,

    hp: Biquad,
    pre_emphasis: Biquad,
    post_lp: Biquad,
    oversampler: Oversampler,
    bass: Biquad,
    mid: Biquad,
    treble: Biquad,
}

/// Biais du waveshaper (asymétrie).
const BIAS: f32 = 0.2;

impl Default for Fenrir {
    fn default() -> Self {
        Self {
            settings: FenrirSettings::default(),
            sample_rate: 48_000.0,
            os_factor: Factor::X4,
            hp: Biquad::default(),
            pre_emphasis: Biquad::default(),
            post_lp: Biquad::default(),
            oversampler: Oversampler::new(Factor::X4),
            bass: Biquad::default(),
            mid: Biquad::default(),
            treble: Biquad::default(),
        }
    }
}

impl Fenrir {
    pub fn settings(&self) -> FenrirSettings {
        self.settings
    }

    /// Met à jour les réglages. Peu coûteux mais recalcule les filtres : à appeler
    /// une fois par bloc, pas à chaque échantillon.
    pub fn set_settings(&mut self, s: FenrirSettings) {
        self.settings = s;
        let fs = self.sample_rate;
        self.bass.set(FilterKind::LowShelf { freq: 100.0, gain_db: s.bass_db }, fs);
        self.mid.set(FilterKind::Peak { freq: 500.0, q: 0.7, gain_db: s.mid_db }, fs);
        self.treble.set(FilterKind::HighShelf { freq: 3_000.0, gain_db: s.treble_db }, fs);
    }

    /// Change le facteur d'oversampling (à appeler hors du thread audio, ou entre deux
    /// blocs : remet l'oversampler à zéro).
    pub fn set_oversampling(&mut self, factor: Factor) {
        self.os_factor = factor;
        self.oversampler.prepare(self.sample_rate, factor);
    }
}

impl Processor for Fenrir {
    fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.hp.set(FilterKind::HighPass { freq: 35.0, q: 0.707 }, sample_rate);
        self.pre_emphasis.set(FilterKind::Peak { freq: 800.0, q: 0.8, gain_db: 6.0 }, sample_rate);
        self.post_lp.set(FilterKind::LowPass { freq: 5_000.0, q: 0.707 }, sample_rate);
        self.oversampler.prepare(sample_rate, self.os_factor);
        self.set_settings(self.settings);
        self.reset();
    }

    fn reset(&mut self) {
        for f in
            [&mut self.hp, &mut self.pre_emphasis, &mut self.post_lp, &mut self.bass, &mut self.mid, &mut self.treble]
        {
            f.reset();
        }
        self.oversampler.reset();
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let s = self.settings;
        let x = self.hp.process_sample(x);

        // Drive 0..10 → gain de 1× à ~100× (0 à 40 dB).
        let g = db_to_gain(s.drive.clamp(0.0, 10.0) * 4.0);
        let bias_offset = BIAS.tanh();

        let pre = self.pre_emphasis.process_sample(x);
        let driven = self.oversampler.process_sample(pre, |v| (g * v + BIAS).tanh() - bias_offset);
        // Compensation approximative du niveau pour que le blend reste équilibré.
        let driven = self.post_lp.process_sample(driven) * 0.5;

        let blend = s.blend.clamp(0.0, 1.0);
        let mixed = x * (1.0 - blend) + driven * blend;

        let eq = self.treble.process_sample(self.mid.process_sample(self.bass.process_sample(mixed)));
        eq * db_to_gain(s.volume_db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_finite_and_bounded() {
        let mut amp = Fenrir::default();
        amp.prepare(48_000.0);
        amp.set_settings(FenrirSettings { drive: 10.0, blend: 1.0, ..Default::default() });
        for n in 0..48_000 {
            let x = (2.0 * std::f32::consts::PI * 55.0 * n as f32 / 48_000.0).sin();
            let y = amp.process_sample(x);
            assert!(y.is_finite());
            assert!(y.abs() < 4.0, "y = {y}");
        }
    }

    #[test]
    fn silence_in_silence_out() {
        let mut amp = Fenrir::default();
        amp.prepare(44_100.0);
        let mut buf = vec![0.0; 1024];
        amp.process(&mut buf);
        assert!(buf.iter().all(|s| s.abs() < 1e-6));
    }
}
