//! # or-dsp
//!
//! Les briques de traitement du signal d'OpenRagnarock.
//!
//! Règles du crate :
//! - **aucune dépendance** à un framework de plugin : tout est testable avec `cargo test` ;
//! - **aucune allocation** dans `process_sample` : tout ce qui doit être alloué l'est dans
//!   `prepare()` (appelé hors du thread audio) ;
//! - tout travaille en `f32`, en mono, échantillon par échantillon.
//!
//! Petit glossaire pour démarrer en DSP :
//! - *sample rate* (fs) : nombre d'échantillons par seconde (44 100, 48 000…) ;
//! - *Nyquist* : fs / 2, la plus haute fréquence représentable ;
//! - *dB* : échelle logarithmique ; +6 dB ≈ ×2 en amplitude, -6 dB ≈ ÷2 ;
//! - *aliasing* : une distorsion crée des harmoniques ; celles qui dépassent Nyquist
//!   « se replient » en fréquences parasites inharmoniques. D'où l'oversampling.

pub mod amp;
pub mod chain;
pub mod filter;
pub mod fx;
pub mod gate;
pub mod oversampling;
pub mod spectrum;
pub mod styles;
pub mod tuner;

/// Interface commune de tous les blocs DSP.
pub trait Processor {
    /// Prépare le bloc pour une fréquence d'échantillonnage donnée.
    /// Peut allouer : appelé hors du thread audio.
    fn prepare(&mut self, sample_rate: f32);

    /// Remet l'état interne à zéro (vide les mémoires des filtres, etc.).
    fn reset(&mut self);

    /// Traite un échantillon. Ne doit jamais allouer ni bloquer.
    fn process_sample(&mut self, x: f32) -> f32;

    /// Traite un buffer en place.
    fn process(&mut self, buf: &mut [f32]) {
        for s in buf.iter_mut() {
            *s = self.process_sample(*s);
        }
    }
}

/// Convertit des décibels en facteur d'amplitude.
#[inline]
pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Convertit un facteur d'amplitude en décibels (plancher à -120 dB).
#[inline]
pub fn gain_to_db(gain: f32) -> f32 {
    20.0 * gain.max(1e-6).log10()
}
