//! La chaîne complète d'OpenRagnarock, partagée par le plugin et l'application autonome :
//!
//! ```text
//! gain d'entrée ─► noise gate ─► Fenrir ─► gain de sortie
//! ```
//!
//! Les gains d'entrée/sortie sont lissés échantillon par échantillon (pas de « zipper
//! noise » quand on tourne le potard) ; les autres réglages sont appliqués par bloc.

use crate::amp::{Fenrir, FenrirSettings};
use crate::gate::NoiseGate;
use crate::oversampling::Factor;
use crate::{db_to_gain, Processor};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainSettings {
    pub input_gain_db: f32,
    pub gate_enabled: bool,
    pub gate_threshold_db: f32,
    pub amp_enabled: bool,
    pub amp: FenrirSettings,
    pub oversampling: Factor,
    pub output_gain_db: f32,
}

impl Default for ChainSettings {
    fn default() -> Self {
        Self {
            input_gain_db: 0.0,
            gate_enabled: true,
            gate_threshold_db: -60.0,
            amp_enabled: true,
            amp: FenrirSettings::default(),
            oversampling: Factor::X4,
            output_gain_db: 0.0,
        }
    }
}

/// Lissage exponentiel simple (≈ 20 ms) d'une valeur de gain.
#[derive(Debug, Clone, Copy)]
struct Smoothed {
    current: f32,
    target: f32,
    coef: f32,
}

impl Smoothed {
    fn new(v: f32) -> Self {
        Self { current: v, target: v, coef: 0.999 }
    }
    fn prepare(&mut self, sample_rate: f32) {
        self.coef = (-1.0 / (0.020 * sample_rate)).exp();
    }
    #[inline]
    fn next(&mut self) -> f32 {
        self.current = self.target + self.coef * (self.current - self.target);
        self.current
    }
}

#[derive(Debug, Clone)]
pub struct Chain {
    settings: ChainSettings,
    gate: NoiseGate,
    amp: Fenrir,
    in_gain: Smoothed,
    out_gain: Smoothed,
}

impl Default for Chain {
    fn default() -> Self {
        Self {
            settings: ChainSettings::default(),
            gate: NoiseGate::default(),
            amp: Fenrir::default(),
            in_gain: Smoothed::new(1.0),
            out_gain: Smoothed::new(1.0),
        }
    }
}

impl Chain {
    pub fn settings(&self) -> ChainSettings {
        self.settings
    }

    /// À appeler une fois par bloc. Ne recalcule que ce qui a changé ; n'alloue jamais.
    pub fn set_settings(&mut self, s: ChainSettings) {
        let old = self.settings;
        self.settings = s;
        self.gate.threshold_db = s.gate_threshold_db;
        if s.amp != old.amp {
            self.amp.set_settings(s.amp);
        }
        if s.oversampling != old.oversampling {
            self.amp.set_oversampling(s.oversampling);
        }
        self.in_gain.target = db_to_gain(s.input_gain_db);
        self.out_gain.target = db_to_gain(s.output_gain_db);
    }
}

impl Processor for Chain {
    fn prepare(&mut self, sample_rate: f32) {
        self.amp.set_oversampling(self.settings.oversampling);
        self.amp.set_settings(self.settings.amp);
        self.gate.prepare(sample_rate);
        self.amp.prepare(sample_rate);
        self.in_gain.prepare(sample_rate);
        self.out_gain.prepare(sample_rate);
        self.in_gain.current = db_to_gain(self.settings.input_gain_db);
        self.out_gain.current = db_to_gain(self.settings.output_gain_db);
    }

    fn reset(&mut self) {
        self.gate.reset();
        self.amp.reset();
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let mut y = x * self.in_gain.next();
        if self.settings.gate_enabled {
            y = self.gate.process_sample(y);
        }
        if self.settings.amp_enabled {
            y = self.amp.process_sample(y);
        }
        y * self.out_gain.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypassed_chain_is_transparent() {
        let mut c = Chain::default();
        c.set_settings(ChainSettings { gate_enabled: false, amp_enabled: false, ..Default::default() });
        c.prepare(48_000.0);
        for n in 0..1000 {
            let x = (n as f32 * 0.01).sin();
            assert!((c.process_sample(x) - x).abs() < 1e-6);
        }
    }
}
