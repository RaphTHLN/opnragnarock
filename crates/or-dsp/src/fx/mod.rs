//! Le catalogue d'effets d'OpenRagnarock.
//!
//! Chaque effet :
//! - implémente [`Effect`] ;
//! - décrit ses réglages par une liste de [`ParamSpec`] (nom, plage, unité…).
//!
//! Ces descriptions suffisent pour générer automatiquement l'interface et les paramètres
//! du plugin : ajouter un effet = écrire son DSP + l'ajouter à [`FxKind`].

pub mod util;

mod drive;
mod dynamics;
mod filters;
mod guitar_amp;
mod lofi;
mod modulation;
mod motion;
mod pitch;
mod thrash;
mod time;
mod volume;
mod wah;

pub use drive::Drive;
pub use dynamics::Compressor;
pub use filters::{Cabinet, EnvFilter, GraphicEq};
pub use guitar_amp::Skoll;
pub use lofi::Bitcrusher;
pub use modulation::{Chorus, Flanger, Phaser, Tremolo};
pub use motion::{RingMod, Rotary, Vibrato};
pub use pitch::{Detune, Octaver, PitchShift};
pub use thrash::Thrash;
pub use time::{Delay, Reverb};
pub use volume::{Boost, Swell};
pub use wah::Wah;

use crate::amp::{Fenrir, FenrirSettings};
use crate::gate::NoiseGate;
use crate::oversampling::Factor;
use crate::Processor;

/// Nombre maximal de réglages par effet.
pub const MAX_PARAMS: usize = 8;

/// Interface d'un effet de la chaîne.
pub trait Effect: Send {
    /// Prépare l'effet (peut allouer : hors thread audio).
    fn prepare(&mut self, sample_rate: f32);
    /// Vide les mémoires internes (queues de delay, de reverb…).
    fn reset(&mut self);
    /// Applique les réglages (dans l'ordre de [`FxKind::params`]). Appelé par bloc,
    /// uniquement quand quelque chose a changé. Ne doit pas allouer.
    fn set_params(&mut self, p: &[f32]);
    /// Pour les effets à saturation (suréchantillonnés).
    fn set_oversampling(&mut self, _factor: Factor) {}
    fn process_sample(&mut self, x: f32) -> f32;
}

/// Description d'un réglage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSpec {
    /// Identifiant stable (presets, automation). Ne jamais le changer après une release.
    pub id: &'static str,
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// Unité affichée. `"%"` signifie : valeur 0..1 affichée en pourcentage.
    pub unit: &'static str,
    /// Échelle logarithmique (fréquences, durées).
    pub log: bool,
    /// Si non vide : réglage à choix, la valeur est l'index dans cette liste.
    pub choices: &'static [&'static str],
}

const fn knob(id: &'static str, name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> ParamSpec {
    ParamSpec { id, name, min, max, default, unit, log: false, choices: &[] }
}

const fn log_knob(
    id: &'static str,
    name: &'static str,
    min: f32,
    max: f32,
    default: f32,
    unit: &'static str,
) -> ParamSpec {
    ParamSpec { id, name, min, max, default, unit, log: true, choices: &[] }
}

const fn choice(id: &'static str, name: &'static str, choices: &'static [&'static str], default: f32) -> ParamSpec {
    ParamSpec { id, name, min: 0.0, max: (choices.len() - 1) as f32, default, unit: "", log: false, choices }
}

const fn amount(id: &'static str, name: &'static str, default: f32) -> ParamSpec {
    knob(id, name, 0.0, 1.0, default, "%")
}

impl ParamSpec {
    /// Valeur → position 0..1 (pour les potards).
    pub fn normalize(&self, v: f32) -> f32 {
        let v = v.clamp(self.min, self.max);
        if self.log {
            (v / self.min).ln() / (self.max / self.min).ln()
        } else {
            (v - self.min) / (self.max - self.min)
        }
    }

    /// Position 0..1 → valeur.
    pub fn denormalize(&self, n: f32) -> f32 {
        let n = n.clamp(0.0, 1.0);
        let v = if self.log { self.min * (self.max / self.min).powf(n) } else { self.min + n * (self.max - self.min) };
        if self.choices.is_empty() {
            v
        } else {
            v.round()
        }
    }

    /// Texte affiché pour une valeur.
    pub fn format(&self, v: f32) -> String {
        if !self.choices.is_empty() {
            return self.choices.get(v.round() as usize).copied().unwrap_or("?").to_string();
        }
        match self.unit {
            "%" => format!("{:.0} %", v * 100.0),
            "" => format!("{v:.1}"),
            "st" => format!("{v:+.0} st"),
            unit if v.abs() >= 100.0 => format!("{v:.0} {unit}"),
            unit => format!("{v:.1} {unit}"),
        }
    }
}

macro_rules! fx_kinds {
    ($( $variant:ident => $id:literal, $name:literal, $desc:literal, $ty:ty, [$($spec:expr),* $(,)?] );* $(;)?) => {
        /// Tous les effets disponibles, dans l'ordre de la chaîne.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum FxKind { $($variant),* }

        impl FxKind {
            pub const ALL: [FxKind; [$(FxKind::$variant),*].len()] = [$(FxKind::$variant),*];

            /// Identifiant stable.
            pub const fn id(self) -> &'static str {
                match self { $(FxKind::$variant => $id),* }
            }
            pub const fn name(self) -> &'static str {
                match self { $(FxKind::$variant => $name),* }
            }
            pub const fn description(self) -> &'static str {
                match self { $(FxKind::$variant => $desc),* }
            }
            pub const fn params(self) -> &'static [ParamSpec] {
                match self { $(FxKind::$variant => {
                    const SPECS: &[ParamSpec] = &[$($spec),*];
                    SPECS
                }),* }
            }
            /// Crée l'effet (alloue : hors thread audio).
            pub fn create(self) -> Box<dyn Effect> {
                match self { $(FxKind::$variant => Box::new(<$ty>::default())),* }
            }
        }
    };
}

fx_kinds! {
    Gate => "gate", "Noise Gate", "Coupe le souffle quand tu ne joues pas", NoiseGate, [
        knob("threshold", "Seuil", -96.0, 0.0, -60.0, "dB"),
        log_knob("release", "Relâche", 5.0, 500.0, 80.0, "ms"),
    ];
    Compressor => "comp", "Compresseur", "Égalise le volume des notes, indispensable en slap", Compressor, [
        knob("threshold", "Seuil", -60.0, 0.0, -24.0, "dB"),
        log_knob("ratio", "Ratio", 1.0, 20.0, 4.0, ":1"),
        log_knob("attack", "Attaque", 0.1, 100.0, 8.0, "ms"),
        log_knob("release", "Relâche", 10.0, 1000.0, 150.0, "ms"),
        knob("makeup", "Gain", 0.0, 24.0, 6.0, "dB"),
        amount("mix", "Mix", 1.0),
    ];
    Swell => "swell", "Swell", "Efface l'attaque et fait monter chaque note en douceur (effet violon)", Swell, [
        knob("threshold", "Seuil", -70.0, -10.0, -42.0, "dB"),
        log_knob("attack", "Montée", 50.0, 3000.0, 600.0, "ms"),
    ];
    Boost => "boost", "Boost", "Préampli propre qui pousse l'ampli, avec graves/aigus", Boost, [
        knob("gain", "Gain", 0.0, 20.0, 6.0, "dB"),
        knob("treble", "Aigus", -6.0, 12.0, 0.0, "dB"),
        knob("bass", "Graves", -12.0, 6.0, 0.0, "dB"),
    ];
    Octaver => "octave", "Octaver", "Ajoute une octave en dessous (sub) et/ou au-dessus", Octaver, [
        amount("sub", "Sub -1", 0.7),
        amount("up", "Octave +1", 0.0),
        amount("dry", "Direct", 1.0),
    ];
    EnvFilter => "envf", "Auto-Wah", "Filtre qui s'ouvre avec ton attaque (funk, synth)", EnvFilter, [
        amount("sens", "Sensibilité", 0.5),
        amount("range", "Plage", 0.6),
        log_knob("q", "Résonance", 0.5, 12.0, 4.0, ""),
        choice("mode", "Filtre", &["Grave", "Médium", "Aigu"], 0.0),
        amount("mix", "Mix", 1.0),
    ];
    Wah => "wah", "Wah", "Wah-wah classique : à la pédale ou automatique", Wah, [
        choice("mode", "Mode", &["Pédale", "Auto"], 0.0),
        amount("position", "Pédale", 0.5),
        log_knob("rate", "Vitesse", 0.2, 8.0, 1.5, "Hz"),
        log_knob("q", "Résonance", 2.0, 12.0, 6.0, ""),
        amount("mix", "Mix", 1.0),
    ];
    Pitch => "pitch", "Pitch Shift", "Transpose ta basse (octave, quinte…)", PitchShift, [
        knob("semitones", "Demi-tons", -24.0, 24.0, -12.0, "st"),
        knob("cents", "Fin", -100.0, 100.0, 0.0, "ct"),
        amount("mix", "Mix", 0.5),
    ];
    Detune => "detune", "Detune", "Double le son légèrement désaccordé : épais et large", Detune, [
        knob("cents", "Écart", 0.0, 50.0, 12.0, "ct"),
        amount("mix", "Mix", 0.5),
    ];
    Drive => "drive", "Drive", "Saturation : crunch, overdrive ou fuzz", Drive, [
        choice("mode", "Type", &["Crunch", "Overdrive", "Fuzz"], 1.0),
        knob("gain", "Gain", 0.0, 10.0, 5.0, ""),
        amount("tone", "Tonalité", 0.5),
        knob("level", "Niveau", -24.0, 12.0, 0.0, "dB"),
        amount("blend", "Blend", 0.6),
    ];
    Thrash => "thrash", "Thrash", "Distorsion métal haut gain : serrée, mordante, médiums creusés", Thrash, [
        knob("gain", "Gain", 0.0, 10.0, 7.0, ""),
        log_knob("tight", "Tight", 40.0, 500.0, 160.0, "Hz"),
        knob("mid", "Médiums", -12.0, 12.0, -5.0, "dB"),
        knob("presence", "Présence", -6.0, 9.0, 3.0, "dB"),
        knob("level", "Niveau", -24.0, 6.0, -6.0, "dB"),
        amount("blend", "Blend", 0.45),
    ];
    Amp => "amp", "Fenrir (ampli)", "Ampli basse : préampli, blend clair/saturé, EQ", Fenrir, [
        knob("drive", "Drive", 0.0, 10.0, 4.0, ""),
        amount("blend", "Blend", 0.5),
        knob("bass", "Basses", -12.0, 12.0, 0.0, "dB"),
        knob("mid", "Médiums", -12.0, 12.0, 0.0, "dB"),
        knob("treble", "Aigus", -12.0, 12.0, 0.0, "dB"),
        knob("volume", "Volume", -24.0, 12.0, 0.0, "dB"),
    ];
    GuitarAmp => "gamp", "Skoll (ampli guitare)", "Ampli guitare 3 canaux : clean, crunch, lead", Skoll, [
        choice("channel", "Canal", &["Clean", "Crunch", "Lead"], 1.0),
        knob("gain", "Gain", 0.0, 10.0, 5.0, ""),
        knob("bass", "Graves", -12.0, 12.0, 0.0, "dB"),
        knob("mid", "Médiums", -12.0, 12.0, 0.0, "dB"),
        knob("treble", "Aigus", -12.0, 12.0, 0.0, "dB"),
        knob("presence", "Présence", -6.0, 9.0, 2.0, "dB"),
        knob("master", "Master", -24.0, 6.0, -3.0, "dB"),
    ];
    Cab => "cab", "Baffle", "Simulation de haut-parleurs (indispensable au casque)", Cabinet, [
        choice("model", "Modèle", &["4x10", "8x10", "1x15", "4x12", "2x12", "1x12"], 0.0),
        amount("bright", "Brillance", 0.5),
        amount("mix", "Mix", 1.0),
    ];
    Eq => "eq", "EQ 5 bandes", "Égaliseur graphique", GraphicEq, [
        knob("b80", "80 Hz", -12.0, 12.0, 0.0, "dB"),
        knob("b250", "250 Hz", -12.0, 12.0, 0.0, "dB"),
        knob("b800", "800 Hz", -12.0, 12.0, 0.0, "dB"),
        knob("b2k5", "2.5 kHz", -12.0, 12.0, 0.0, "dB"),
        knob("b6k", "6 kHz", -12.0, 12.0, 0.0, "dB"),
    ];
    Bitcrusher => "crush", "Bitcrusher", "Son 8-bit, numérique et sale", Bitcrusher, [
        knob("bits", "Bits", 2.0, 16.0, 8.0, ""),
        log_knob("downsample", "Réduction", 1.0, 40.0, 4.0, "x"),
        amount("mix", "Mix", 1.0),
    ];
    RingMod => "ring", "Ring Mod", "Sons métalliques, de cloche ou de robot", RingMod, [
        log_knob("freq", "Fréquence", 20.0, 2000.0, 220.0, "Hz"),
        amount("mix", "Mix", 0.5),
    ];
    Chorus => "chorus", "Chorus", "Son large et chatoyant (graves préservés)", Chorus, [
        log_knob("rate", "Vitesse", 0.05, 5.0, 0.8, "Hz"),
        amount("depth", "Profondeur", 0.5),
        log_knob("lowcut", "Coupe-bas", 50.0, 600.0, 200.0, "Hz"),
        amount("mix", "Mix", 0.5),
    ];
    Flanger => "flanger", "Flanger", "Effet « avion », balayage métallique", Flanger, [
        log_knob("rate", "Vitesse", 0.05, 5.0, 0.3, "Hz"),
        amount("depth", "Profondeur", 0.7),
        knob("feedback", "Réinjection", -0.95, 0.95, 0.5, ""),
        amount("mix", "Mix", 0.5),
    ];
    Phaser => "phaser", "Phaser", "Balayage tournoyant", Phaser, [
        log_knob("rate", "Vitesse", 0.05, 8.0, 0.5, "Hz"),
        amount("depth", "Profondeur", 0.7),
        knob("feedback", "Réinjection", 0.0, 0.9, 0.4, ""),
        choice("stages", "Étages", &["4", "6", "8"], 0.0),
        amount("mix", "Mix", 0.5),
    ];
    Vibrato => "vibrato", "Vibrato", "La hauteur ondule, façon vieil ampli ou cassette", Vibrato, [
        log_knob("rate", "Vitesse", 0.5, 12.0, 5.0, "Hz"),
        amount("depth", "Profondeur", 0.5),
        amount("mix", "Mix", 1.0),
    ];
    Rotary => "rotary", "Rotary", "Cabine rotative : tourbillon lent ou rapide (orgue, psyché)", Rotary, [
        choice("speed", "Vitesse", &["Lent", "Rapide"], 0.0),
        amount("depth", "Profondeur", 0.7),
        amount("mix", "Mix", 1.0),
    ];
    Tremolo => "trem", "Trémolo", "Variation rythmique du volume", Tremolo, [
        log_knob("rate", "Vitesse", 0.5, 15.0, 5.0, "Hz"),
        amount("depth", "Profondeur", 0.6),
        choice("shape", "Forme", &["Sinus", "Carré"], 0.0),
    ];
    Delay => "delay", "Delay", "Écho", Delay, [
        log_knob("time", "Temps", 20.0, 2000.0, 400.0, "ms"),
        knob("feedback", "Répétitions", 0.0, 0.95, 0.35, ""),
        amount("tone", "Tonalité", 0.6),
        amount("mix", "Mix", 0.3),
    ];
    Reverb => "reverb", "Reverb", "Réverbération (graves préservés)", Reverb, [
        amount("size", "Taille", 0.5),
        amount("damping", "Amorti", 0.5),
        log_knob("lowcut", "Coupe-bas", 20.0, 600.0, 150.0, "Hz"),
        amount("mix", "Mix", 0.25),
    ];
}

/// Nombre d'effets dans la chaîne.
pub const N_FX: usize = FxKind::ALL.len();

impl FxKind {
    /// Valeurs par défaut, complétées par des zéros jusqu'à [`MAX_PARAMS`].
    pub fn default_params(self) -> [f32; MAX_PARAMS] {
        let mut p = [0.0; MAX_PARAMS];
        for (slot, spec) in p.iter_mut().zip(self.params()) {
            *slot = spec.default;
        }
        p
    }

    /// Index d'un réglage à partir de son identifiant.
    pub fn param_index(self, id: &str) -> Option<usize> {
        self.params().iter().position(|s| s.id == id)
    }

    /// Position de l'effet dans la chaîne.
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }
}

// --- Adaptateurs pour les blocs existants -------------------------------------------

impl Effect for NoiseGate {
    fn prepare(&mut self, sample_rate: f32) {
        Processor::prepare(self, sample_rate);
    }
    fn reset(&mut self) {
        Processor::reset(self);
    }
    fn set_params(&mut self, p: &[f32]) {
        self.threshold_db = p[0];
        self.release_ms = p[1];
    }
    fn process_sample(&mut self, x: f32) -> f32 {
        Processor::process_sample(self, x)
    }
}

impl Effect for Fenrir {
    fn prepare(&mut self, sample_rate: f32) {
        Processor::prepare(self, sample_rate);
    }
    fn reset(&mut self) {
        Processor::reset(self);
    }
    fn set_params(&mut self, p: &[f32]) {
        self.set_settings(FenrirSettings {
            drive: p[0],
            blend: p[1],
            bass_db: p[2],
            mid_db: p[3],
            treble_db: p[4],
            volume_db: p[5],
        });
    }
    fn set_oversampling(&mut self, factor: Factor) {
        Fenrir::set_oversampling(self, factor);
    }
    fn process_sample(&mut self, x: f32) -> f32 {
        Processor::process_sample(self, x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(n: usize) -> f32 {
        // Sinus grave + un peu de bruit déterministe.
        let t = n as f32 / 48_000.0;
        let noise = ((n as u32).wrapping_mul(2_654_435_761) >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
        0.8 * (std::f32::consts::TAU * 55.0 * t).sin() + 0.05 * noise
    }

    fn run(kind: FxKind, params: &[f32]) {
        let mut fx = kind.create();
        fx.prepare(48_000.0);
        fx.set_params(params);
        for n in 0..48_000 {
            let y = fx.process_sample(signal(n));
            assert!(y.is_finite(), "{kind:?} sortie non finie à n={n} avec {params:?}");
            assert!(y.abs() < 20.0, "{kind:?} explose : {y} avec {params:?}");
        }
    }

    #[test]
    fn every_effect_is_stable_at_defaults_and_extremes() {
        for kind in FxKind::ALL {
            let specs = kind.params();
            assert!(specs.len() <= MAX_PARAMS, "{kind:?} a trop de réglages");
            run(kind, &kind.default_params());
            let mins: Vec<f32> = specs.iter().map(|s| s.min).collect();
            let maxs: Vec<f32> = specs.iter().map(|s| s.max).collect();
            run(kind, &mins);
            run(kind, &maxs);
        }
    }

    /// Fréquence estimée par comptage des passages par zéro montants (sur la 2ᵉ seconde).
    fn measured_freq(kind: FxKind, settings: &[(&str, f32)], input_hz: f32) -> f32 {
        let fs = 48_000.0;
        let mut fx = kind.create();
        fx.prepare(fs);
        let mut p = kind.default_params();
        for (id, v) in settings {
            p[kind.param_index(id).unwrap()] = *v;
        }
        fx.set_params(&p);
        let (mut prev, mut crossings) = (0.0f32, 0u32);
        for n in 0..96_000 {
            let x = 0.5 * (std::f32::consts::TAU * input_hz * n as f32 / fs).sin();
            let y = fx.process_sample(x);
            if n >= 48_000 && prev <= 0.0 && y > 0.0 {
                crossings += 1;
            }
            prev = y;
        }
        crossings as f32
    }

    #[test]
    fn octaver_sub_is_one_octave_down() {
        let f = measured_freq(FxKind::Octaver, &[("sub", 1.0), ("up", 0.0), ("dry", 0.0)], 110.0);
        assert!((f - 55.0).abs() < 3.0, "f = {f}");
    }

    /// Énergie d'un signal à une fréquence donnée (algorithme de Goertzel).
    fn energy_at(signal: &[f32], hz: f32, fs: f32) -> f32 {
        let coef = 2.0 * (std::f32::consts::TAU * hz / fs).cos();
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        for &x in signal {
            let s0 = x + coef * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        s1 * s1 + s2 * s2 - coef * s1 * s2
    }

    #[test]
    fn pitch_shift_transposes() {
        let fs = 48_000.0;
        let kind = FxKind::Pitch;
        let mut fx = kind.create();
        fx.prepare(fs);
        let mut p = kind.default_params();
        p[0] = 12.0;
        p[1] = 0.0;
        p[2] = 1.0;
        fx.set_params(&p);
        let out: Vec<f32> = (0..96_000)
            .map(|n| fx.process_sample(0.5 * (std::f32::consts::TAU * 110.0 * n as f32 / fs).sin()))
            .skip(48_000)
            .collect();
        let target = energy_at(&out, 220.0, fs);
        for other in [110.0, 207.65, 233.08] {
            assert!(target > 4.0 * energy_at(&out, other, fs), "pas d'octave nette (vs {other} Hz)");
        }
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = FxKind::ALL.iter().map(|k| k.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), N_FX);
    }

    #[test]
    fn normalize_roundtrip() {
        for kind in FxKind::ALL {
            for spec in kind.params() {
                let v = spec.default;
                let back = spec.denormalize(spec.normalize(v));
                assert!((back - v).abs() < 1e-2 * (spec.max - spec.min).abs().max(1.0), "{}.{}", kind.id(), spec.id);
            }
        }
    }
}
