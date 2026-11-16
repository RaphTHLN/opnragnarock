//! État partagé entre l'interface (thread UI) et le moteur audio (threads cpal).
//!
//! Le thread audio ne doit jamais attendre : pas de `Mutex`, uniquement des atomiques.
//! L'UI écrit les réglages, le thread audio les lit au début de chaque callback.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};

use or_dsp::chain::{ChainSettings, FxState};
use or_dsp::fx::{MAX_PARAMS, N_FX};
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
struct FxAtomics {
    enabled: AtomicBool,
    params: [AtomicF32; MAX_PARAMS],
}

#[derive(Debug)]
pub struct Shared {
    input_gain_db: AtomicF32,
    output_gain_db: AtomicF32,
    oversampling: AtomicU8,
    fx: [FxAtomics; N_FX],

    /// Crête d'entrée / de sortie depuis la dernière lecture de l'UI (amplitude 0..1+).
    pub in_peak: AtomicF32,
    pub out_peak: AtomicF32,
    /// Nombre de « trous » (buffer d'entrée vide au moment de jouer).
    pub underruns: AtomicU32,

    // Métronome.
    pub metro_on: AtomicBool,
    pub metro_bpm: AtomicF32,
    pub metro_volume: AtomicF32,
    pub metro_beats: AtomicU32,
    /// Temps courant dans la mesure (pour faire clignoter l'UI).
    pub metro_beat: AtomicU32,
    /// Incrémenté à chaque temps.
    pub metro_tick: AtomicU32,
}

impl Shared {
    pub fn new(s: &ChainSettings) -> Self {
        let shared = Self {
            input_gain_db: AtomicF32::default(),
            output_gain_db: AtomicF32::default(),
            oversampling: AtomicU8::new(4),
            fx: std::array::from_fn(|_| FxAtomics::default()),
            in_peak: AtomicF32::default(),
            out_peak: AtomicF32::default(),
            underruns: AtomicU32::new(0),
            metro_on: AtomicBool::new(false),
            metro_bpm: AtomicF32::default(),
            metro_volume: AtomicF32::default(),
            metro_beats: AtomicU32::new(4),
            metro_beat: AtomicU32::new(0),
            metro_tick: AtomicU32::new(0),
        };
        shared.metro_bpm.set(100.0);
        shared.metro_volume.set(0.4);
        shared.store(s);
        shared
    }

    pub fn store(&self, s: &ChainSettings) {
        self.input_gain_db.set(s.input_gain_db);
        self.output_gain_db.set(s.output_gain_db);
        self.oversampling.store(s.oversampling as u8, Relaxed);
        for (a, f) in self.fx.iter().zip(&s.fx) {
            a.enabled.store(f.enabled, Relaxed);
            for (ap, v) in a.params.iter().zip(&f.params) {
                ap.set(*v);
            }
        }
    }

    pub fn load(&self) -> ChainSettings {
        let mut s = ChainSettings::default();
        s.input_gain_db = self.input_gain_db.get();
        s.output_gain_db = self.output_gain_db.get();
        s.oversampling = match self.oversampling.load(Relaxed) {
            1 => Factor::X1,
            2 => Factor::X2,
            _ => Factor::X4,
        };
        for (f, a) in s.fx.iter_mut().zip(&self.fx) {
            *f = FxState { enabled: a.enabled.load(Relaxed), params: std::array::from_fn(|i| a.params[i].get()) };
        }
        s
    }
}
