//! Styles prêts à jouer : la roue du mode simple. Choisir un style règle toute la
//! chaîne d'un coup.
//!
//! Ce sont de simples fonctions qui construisent un [`ChainSettings`] : facile à lire,
//! à modifier et à compléter.

use crate::chain::ChainSettings;
use crate::fx::FxKind::*;

pub struct Style {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Couleur d'affichage (RVB).
    pub color: [u8; 3],
    pub build: fn() -> ChainSettings,
}

impl Style {
    pub fn settings(&self) -> ChainSettings {
        (self.build)()
    }
}

/// Base commune : gate léger, ampli et baffle actifs.
fn base() -> ChainSettings {
    let mut s = ChainSettings::all_off();
    s.enable(Gate, &[("threshold", -65.0)]);
    s.enable(Amp, &[]);
    s.enable(Cab, &[]);
    s
}

pub const STYLES: &[Style] = &[
    Style {
        id: "clean",
        name: "Clean",
        description: "Son clair, rond et défini",
        color: [0x4f, 0xc3, 0xf7],
        build: || {
            let mut s = base();
            s.enable(Compressor, &[("threshold", -20.0), ("ratio", 3.0), ("makeup", 4.0)]);
            s.enable(Amp, &[("drive", 1.5), ("blend", 0.1), ("bass", 2.0), ("treble", 1.0)]);
            s.enable(Cab, &[("model", 0.0), ("bright", 0.6)]);
            s
        },
    },
    Style {
        id: "slap",
        name: "Funk Slap",
        description: "Compressé, médiums creusés, attaque claquante",
        color: [0xff, 0xd5, 0x4f],
        build: || {
            let mut s = base();
            s.enable(
                Compressor,
                &[("threshold", -28.0), ("ratio", 6.0), ("attack", 15.0), ("release", 120.0), ("makeup", 8.0)],
            );
            s.enable(Amp, &[("drive", 1.0), ("blend", 0.1), ("bass", 4.0), ("mid", -6.0), ("treble", 6.0)]);
            s.enable(Cab, &[("model", 0.0), ("bright", 0.9)]);
            s
        },
    },
    Style {
        id: "motown",
        name: "Motown",
        description: "Vintage, chaud et sourd",
        color: [0xff, 0xab, 0x40],
        build: || {
            let mut s = base();
            s.enable(Compressor, &[("threshold", -18.0), ("ratio", 3.0), ("attack", 20.0), ("makeup", 3.0)]);
            s.enable(Amp, &[("drive", 3.0), ("blend", 0.4), ("bass", 4.0), ("mid", 2.0), ("treble", -6.0)]);
            s.enable(Cab, &[("model", 2.0), ("bright", 0.2)]);
            s
        },
    },
    Style {
        id: "rock",
        name: "Rock",
        description: "Grain d'ampli poussé, médiums présents",
        color: [0xef, 0x53, 0x50],
        build: || {
            let mut s = base();
            s.enable(Compressor, &[("threshold", -20.0), ("ratio", 4.0), ("makeup", 4.0)]);
            s.enable(
                Amp,
                &[("drive", 6.0), ("blend", 0.6), ("bass", 2.0), ("mid", 3.0), ("treble", 2.0), ("volume", -3.0)],
            );
            s.enable(Cab, &[("model", 1.0), ("bright", 0.5)]);
            s
        },
    },
    Style {
        id: "punk",
        name: "Punk",
        description: "Crunch agressif et médiums en avant",
        color: [0xec, 0x40, 0x7a],
        build: || {
            let mut s = base();
            s.enable(Drive, &[("mode", 0.0), ("gain", 6.5), ("tone", 0.6), ("blend", 0.7)]);
            s.enable(Amp, &[("drive", 5.0), ("blend", 0.5), ("mid", 5.0), ("treble", 3.0), ("volume", -4.0)]);
            s.enable(Cab, &[("model", 0.0), ("bright", 0.6)]);
            s
        },
    },
    Style {
        id: "metal",
        name: "Metal",
        description: "Saturation lourde, graves serrés, gate strict",
        color: [0x90, 0xa4, 0xae],
        build: || {
            let mut s = base();
            s.enable(Gate, &[("threshold", -50.0), ("release", 40.0)]);
            s.enable(Compressor, &[("threshold", -24.0), ("ratio", 6.0), ("attack", 3.0), ("makeup", 5.0)]);
            s.enable(Drive, &[("mode", 1.0), ("gain", 7.5), ("tone", 0.65), ("blend", 0.55), ("level", -3.0)]);
            s.enable(
                Amp,
                &[("drive", 5.0), ("blend", 0.5), ("bass", 3.0), ("mid", -4.0), ("treble", 4.0), ("volume", -5.0)],
            );
            s.enable(Cab, &[("model", 1.0), ("bright", 0.6)]);
            s
        },
    },
    Style {
        id: "thrash",
        name: "Thrash Metal",
        description: "Distorsion serrée et mordante, médiums creusés, gate rapide",
        color: [0xd3, 0x2f, 0x2f],
        build: || {
            let mut s = base();
            s.enable(Gate, &[("threshold", -48.0), ("release", 30.0)]);
            s.enable(
                Compressor,
                &[("threshold", -26.0), ("ratio", 5.0), ("attack", 2.0), ("release", 90.0), ("makeup", 5.0)],
            );
            s.enable(
                Thrash,
                &[("gain", 7.5), ("tight", 180.0), ("mid", -6.0), ("presence", 4.0), ("level", -8.0), ("blend", 0.45)],
            );
            s.enable(
                Amp,
                &[("drive", 2.5), ("blend", 0.3), ("bass", 3.0), ("mid", -3.0), ("treble", 3.0), ("volume", -3.0)],
            );
            s.enable(Cab, &[("model", 0.0), ("bright", 0.7)]);
            s
        },
    },
    Style {
        id: "djent",
        name: "Djent",
        description: "Ultra serré, claquant, moderne",
        color: [0x7e, 0x57, 0xc2],
        build: || {
            let mut s = base();
            s.enable(Gate, &[("threshold", -45.0), ("release", 25.0)]);
            s.enable(
                Compressor,
                &[("threshold", -30.0), ("ratio", 10.0), ("attack", 1.0), ("release", 80.0), ("makeup", 8.0)],
            );
            s.enable(Drive, &[("mode", 1.0), ("gain", 8.0), ("tone", 0.8), ("blend", 0.4), ("level", -4.0)]);
            s.enable(
                Amp,
                &[("drive", 3.0), ("blend", 0.4), ("bass", 2.0), ("mid", -6.0), ("treble", 6.0), ("volume", -4.0)],
            );
            s.enable(Eq, &[("b80", 2.0), ("b250", -3.0), ("b2k5", 4.0)]);
            s.enable(Cab, &[("model", 0.0), ("bright", 0.8)]);
            s
        },
    },
    Style {
        id: "dub",
        name: "Reggae / Dub",
        description: "Énormes graves, aigus coupés, écho",
        color: [0x66, 0xbb, 0x6a],
        build: || {
            let mut s = base();
            s.enable(Compressor, &[("threshold", -20.0), ("ratio", 3.0), ("makeup", 3.0)]);
            s.enable(Amp, &[("drive", 1.5), ("blend", 0.2), ("bass", 8.0), ("mid", -2.0), ("treble", -9.0)]);
            s.enable(Cab, &[("model", 2.0), ("bright", 0.1)]);
            s.enable(Delay, &[("time", 375.0), ("feedback", 0.45), ("tone", 0.3), ("mix", 0.2)]);
            s
        },
    },
    Style {
        id: "synth",
        name: "Synth Bass",
        description: "Sub-octave + filtre envelope : basse synthé",
        color: [0x26, 0xc6, 0xda],
        build: || {
            let mut s = base();
            s.enable(Compressor, &[("threshold", -26.0), ("ratio", 8.0), ("makeup", 6.0)]);
            s.enable(Octaver, &[("sub", 0.9), ("up", 0.0), ("dry", 0.5)]);
            s.enable(EnvFilter, &[("sens", 0.6), ("range", 0.7), ("q", 6.0), ("mode", 0.0), ("mix", 1.0)]);
            s.enable(Drive, &[("mode", 1.0), ("gain", 3.0), ("blend", 0.3)]);
            s.enable(Amp, &[("drive", 2.0), ("blend", 0.2), ("bass", 3.0)]);
            s.enable(Chorus, &[("rate", 0.4), ("depth", 0.4), ("mix", 0.3)]);
            s
        },
    },
    Style {
        id: "doom",
        name: "Fuzz Doom",
        description: "Fuzz massive, sub-octave, espace",
        color: [0x8d, 0x6e, 0x63],
        build: || {
            let mut s = base();
            s.enable(Octaver, &[("sub", 0.6), ("dry", 1.0)]);
            s.enable(Drive, &[("mode", 2.0), ("gain", 7.0), ("tone", 0.4), ("blend", 0.6), ("level", -6.0)]);
            s.enable(
                Amp,
                &[("drive", 6.0), ("blend", 0.6), ("bass", 4.0), ("mid", 2.0), ("treble", -2.0), ("volume", -5.0)],
            );
            s.enable(Cab, &[("model", 1.0), ("bright", 0.3)]);
            s.enable(Reverb, &[("size", 0.7), ("mix", 0.2)]);
            s
        },
    },
    Style {
        id: "jazz",
        name: "Jazz",
        description: "Doux, boisé, une touche d'espace",
        color: [0xa1, 0x88, 0x7f],
        build: || {
            let mut s = base();
            s.enable(Compressor, &[("threshold", -16.0), ("ratio", 2.0), ("attack", 25.0), ("makeup", 2.0)]);
            s.enable(Amp, &[("drive", 1.0), ("blend", 0.1), ("bass", 3.0), ("mid", 1.0), ("treble", -5.0)]);
            s.enable(Cab, &[("model", 2.0), ("bright", 0.3)]);
            s.enable(Reverb, &[("size", 0.35), ("damping", 0.7), ("mix", 0.12)]);
            s
        },
    },
    Style {
        id: "ambient",
        name: "Ambient",
        description: "Chorus, long delay et grande reverb",
        color: [0xba, 0x68, 0xc8],
        build: || {
            let mut s = base();
            s.enable(Compressor, &[("threshold", -22.0), ("ratio", 3.0), ("makeup", 3.0)]);
            s.enable(Amp, &[("drive", 1.5), ("blend", 0.2), ("treble", 2.0)]);
            s.enable(Chorus, &[("rate", 0.3), ("depth", 0.7), ("mix", 0.5)]);
            s.enable(Delay, &[("time", 600.0), ("feedback", 0.55), ("tone", 0.5), ("mix", 0.3)]);
            s.enable(Reverb, &[("size", 0.9), ("damping", 0.3), ("mix", 0.4)]);
            s
        },
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::Chain;
    use crate::Processor;

    #[test]
    fn every_style_builds_and_is_stable() {
        for style in STYLES {
            let mut chain = Chain::default();
            chain.set_settings(&style.settings());
            chain.prepare(48_000.0);
            for n in 0..24_000 {
                let y = chain.process_sample(0.7 * (n as f32 * 0.0072).sin());
                assert!(y.is_finite() && y.abs() < 20.0, "{} : {y}", style.id);
            }
        }
    }
}
