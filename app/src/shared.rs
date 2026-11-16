//! État partagé entre l'interface (thread UI) et le moteur audio (threads cpal).
//!
//! Le thread audio ne doit jamais attendre : pas de `Mutex`, uniquement des atomiques.
//! L'UI écrit les réglages, le thread audio les lit au début de chaque callback.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};

use or_dsp::amp::FenrirSettings;
use or_dsp::chain::ChainSettings;
use or_dsp::oversampling::Factor;

/// `f32` atomique (stocké sous forme de bits dans un `AtomicU32`).
#[derive(Debug, Default)]
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
    pub fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Relaxed);
    }
    /// Garde le maximum (pour les crêtes des vu-mètres).
    pub fn max(&self, v: f32) {
        let _ = self.0.try_update(Relaxed, Relaxed, |old| (v > f32::from_bits(old)).then_some(v.to_bits()));
    }
    /// Lit et remet à zéro.
    pub fn take(&self) -> f32 {
        f32::from_bits(self.0.swap(0, Relaxed))
    }
}

#[derive(Debug, Default)]
pub struct Shared {
    input_gain_db: AtomicF32,
    gate_enabled: AtomicBool,
    gate_threshold_db: AtomicF32,
    amp_enabled: AtomicBool,
    drive: AtomicF32,
    blend: AtomicF32,
    bass_db: AtomicF32,
    mid_db: AtomicF32,
    treble_db: AtomicF32,
    amp_volume_db: AtomicF32,
    oversampling: AtomicU8,
    output_gain_db: AtomicF32,

    /// Crête d'entrée / de sortie depuis la dernière lecture de l'UI (amplitude 0..1+).
    pub in_peak: AtomicF32,
    pub out_peak: AtomicF32,
    /// Nombre de « trous » (buffer d'entrée vide au moment de jouer).
    pub underruns: AtomicU32,
}

impl Shared {
    pub fn new(s: &ChainSettings) -> Self {
        let shared = Self::default();
        shared.store(s);
        shared
    }

    pub fn store(&self, s: &ChainSettings) {
        self.input_gain_db.set(s.input_gain_db);
        self.gate_enabled.store(s.gate_enabled, Relaxed);
        self.gate_threshold_db.set(s.gate_threshold_db);
        self.amp_enabled.store(s.amp_enabled, Relaxed);
        self.drive.set(s.amp.drive);
        self.blend.set(s.amp.blend);
        self.bass_db.set(s.amp.bass_db);
        self.mid_db.set(s.amp.mid_db);
        self.treble_db.set(s.amp.treble_db);
        self.amp_volume_db.set(s.amp.volume_db);
        self.oversampling.store(s.oversampling as u8, Relaxed);
        self.output_gain_db.set(s.output_gain_db);
    }

    pub fn load(&self) -> ChainSettings {
        ChainSettings {
            input_gain_db: self.input_gain_db.get(),
            gate_enabled: self.gate_enabled.load(Relaxed),
            gate_threshold_db: self.gate_threshold_db.get(),
            amp_enabled: self.amp_enabled.load(Relaxed),
            amp: FenrirSettings {
                drive: self.drive.get(),
                blend: self.blend.get(),
                bass_db: self.bass_db.get(),
                mid_db: self.mid_db.get(),
                treble_db: self.treble_db.get(),
                volume_db: self.amp_volume_db.get(),
            },
            oversampling: match self.oversampling.load(Relaxed) {
                1 => Factor::X1,
                2 => Factor::X2,
                _ => Factor::X4,
            },
            output_gain_db: self.output_gain_db.get(),
        }
    }
}
