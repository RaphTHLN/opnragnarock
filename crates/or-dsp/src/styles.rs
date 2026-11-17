//! Styles prêts à jouer : la roue du mode simple. Choisir un style règle toute la
//! chaîne d'un coup.
//!
//! Ce sont de simples fonctions qui construisent un [`ChainSettings`] : facile à lire,
//! à modifier et à compléter.

use crate::chain::ChainSettings;
use crate::fx::FxKind::*;

/// L'instrument pour lequel un style est pensé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    Bass,
    Guitar,
}

impl Instrument {
    pub const fn id(self) -> &'static str {
        match self {
            Instrument::Bass => "bass",
            Instrument::Guitar => "guitar",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "bass" => Some(Instrument::Bass),
            "guitar" => Some(Instrument::Guitar),
            _ => None,
        }
    }

    /// Premier style de cet instrument (style par défaut).
    pub fn default_style(self) -> &'static Style {
        STYLES.iter().find(|s| s.instrument == self).expect("au moins un style par instrument")
    }
}

pub struct Style {
    pub id: &'static str,
    pub instrument: Instrument,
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

/// Base commune basse : gate léger, ampli Fenrir et baffle actifs.
fn base() -> ChainSettings {
    let mut s = ChainSettings::all_off();
    s.enable(Gate, &[("threshold", -65.0)]);
    s.enable(Amp, &[]);
    s.enable(Cab, &[]);
    s
}

/// Base commune guitare : gate, ampli Skoll et baffle 4x12.
fn base_guitar() -> ChainSettings {
    let mut s = ChainSettings::all_off();
    s.enable(Gate, &[("threshold", -62.0)]);
    s.enable(GuitarAmp, &[]);
    s.enable(Cab, &[("model", 3.0), ("bright", 0.5)]);
    s
}

pub const STYLES: &[Style] = &[
    Style {
        id: "clean",
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
        instrument: Instrument::Bass,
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
    // ============================================================== GUITARE
    Style {
        id: "g-clean",
        instrument: Instrument::Guitar,
        name: "Clean",
        description: "Clair cristallin, une touche de chorus",
        color: [0x4f, 0xc3, 0xf7],
        build: || {
            let mut s = base_guitar();
            s.enable(Compressor, &[("threshold", -22.0), ("ratio", 3.0), ("makeup", 4.0)]);
            s.enable(GuitarAmp, &[("channel", 0.0), ("gain", 3.0), ("bass", 1.0), ("treble", 2.0), ("presence", 2.0)]);
            s.enable(Cab, &[("model", 4.0), ("bright", 0.6)]);
            s.enable(Chorus, &[("rate", 0.6), ("depth", 0.35), ("lowcut", 150.0), ("mix", 0.25)]);
            s.enable(Reverb, &[("size", 0.5), ("mix", 0.18), ("lowcut", 200.0)]);
            s
        },
    },
    Style {
        id: "g-blues",
        instrument: Instrument::Guitar,
        name: "Blues",
        description: "Crunch chaud et dynamique, combo 1x12",
        color: [0x5c, 0x6b, 0xc0],
        build: || {
            let mut s = base_guitar();
            s.enable(Drive, &[("mode", 0.0), ("gain", 3.5), ("tone", 0.55), ("blend", 0.8)]);
            s.enable(GuitarAmp, &[("channel", 1.0), ("gain", 3.5), ("mid", 3.0), ("treble", 1.0), ("presence", 1.0)]);
            s.enable(Cab, &[("model", 5.0), ("bright", 0.5)]);
            s.enable(Reverb, &[("size", 0.45), ("mix", 0.2), ("lowcut", 200.0)]);
            s
        },
    },
    Style {
        id: "g-funk",
        instrument: Instrument::Guitar,
        name: "Funk",
        description: "Clean compressé et wah qui claque",
        color: [0xff, 0xd5, 0x4f],
        build: || {
            let mut s = base_guitar();
            s.enable(Compressor, &[("threshold", -30.0), ("ratio", 6.0), ("attack", 5.0), ("makeup", 8.0)]);
            s.enable(EnvFilter, &[("sens", 0.7), ("range", 0.55), ("q", 5.0), ("mode", 1.0)]);
            s.enable(GuitarAmp, &[("channel", 0.0), ("gain", 2.5), ("bass", -2.0), ("treble", 4.0), ("presence", 3.0)]);
            s.enable(Cab, &[("model", 4.0), ("bright", 0.7)]);
            s
        },
    },
    Style {
        id: "g-rock",
        instrument: Instrument::Guitar,
        name: "Classic Rock",
        description: "Crunch de stack britannique, médiums en avant",
        color: [0xef, 0x53, 0x50],
        build: || {
            let mut s = base_guitar();
            s.enable(
                GuitarAmp,
                &[("channel", 1.0), ("gain", 6.5), ("bass", 1.0), ("mid", 3.0), ("treble", 2.0), ("presence", 3.0)],
            );
            s.enable(Delay, &[("time", 380.0), ("feedback", 0.25), ("mix", 0.12)]);
            s.enable(Reverb, &[("size", 0.4), ("mix", 0.12), ("lowcut", 250.0)]);
            s
        },
    },
    Style {
        id: "g-hard",
        instrument: Instrument::Guitar,
        name: "Hard Rock",
        description: "Canal lead poussé par un boost",
        color: [0xff, 0x70, 0x43],
        build: || {
            let mut s = base_guitar();
            s.enable(Boost, &[("gain", 8.0), ("treble", 3.0), ("bass", -3.0)]);
            s.enable(
                GuitarAmp,
                &[("channel", 2.0), ("gain", 5.0), ("bass", 2.0), ("mid", 1.0), ("treble", 2.0), ("presence", 3.0)],
            );
            s.enable(Delay, &[("time", 420.0), ("feedback", 0.3), ("mix", 0.15)]);
            s
        },
    },
    Style {
        id: "g-grunge",
        instrument: Instrument::Guitar,
        name: "Grunge",
        description: "Fuzz épaisse dans un ampli qui crunch",
        color: [0x8d, 0x6e, 0x63],
        build: || {
            let mut s = base_guitar();
            s.enable(Drive, &[("mode", 2.0), ("gain", 6.0), ("tone", 0.45), ("blend", 0.9), ("level", -4.0)]);
            s.enable(GuitarAmp, &[("channel", 1.0), ("gain", 5.0), ("bass", 3.0), ("mid", -2.0), ("presence", 1.0)]);
            s.enable(Chorus, &[("rate", 0.5), ("depth", 0.4), ("lowcut", 200.0), ("mix", 0.2)]);
            s
        },
    },
    Style {
        id: "g-metal",
        instrument: Instrument::Guitar,
        name: "Metal",
        description: "Lead saturé, boost serré, médiums creusés",
        color: [0x90, 0xa4, 0xae],
        build: || {
            let mut s = base_guitar();
            s.enable(Gate, &[("threshold", -50.0), ("release", 40.0)]);
            s.enable(Boost, &[("gain", 8.0), ("treble", 3.0), ("bass", -8.0)]);
            s.enable(
                GuitarAmp,
                &[("channel", 2.0), ("gain", 7.0), ("bass", 3.0), ("mid", -4.0), ("treble", 3.0), ("presence", 4.0)],
            );
            s
        },
    },
    Style {
        id: "g-thrash",
        instrument: Instrument::Guitar,
        name: "Thrash Metal",
        description: "Pédale Thrash, gate rapide, attaque chirurgicale",
        color: [0xd3, 0x2f, 0x2f],
        build: || {
            let mut s = base_guitar();
            s.enable(Gate, &[("threshold", -46.0), ("release", 25.0)]);
            s.enable(
                Thrash,
                &[("gain", 7.0), ("tight", 220.0), ("mid", -6.0), ("presence", 4.0), ("level", -6.0), ("blend", 1.0)],
            );
            s.enable(GuitarAmp, &[("channel", 1.0), ("gain", 3.0), ("bass", 2.0), ("treble", 2.0), ("presence", 3.0)]);
            s
        },
    },
    Style {
        id: "g-djent",
        instrument: Instrument::Guitar,
        name: "Djent",
        description: "Ultra serré et compressé, aigus tranchants",
        color: [0x7e, 0x57, 0xc2],
        build: || {
            let mut s = base_guitar();
            s.enable(Gate, &[("threshold", -42.0), ("release", 20.0)]);
            s.enable(
                Compressor,
                &[("threshold", -28.0), ("ratio", 8.0), ("attack", 1.0), ("release", 80.0), ("makeup", 6.0)],
            );
            s.enable(Boost, &[("gain", 10.0), ("treble", 4.0), ("bass", -10.0)]);
            s.enable(
                GuitarAmp,
                &[("channel", 2.0), ("gain", 6.5), ("bass", 2.0), ("mid", -2.0), ("treble", 4.0), ("presence", 6.0)],
            );
            s.enable(Eq, &[("b250", -3.0), ("b2k5", 3.0)]);
            s
        },
    },
    Style {
        id: "g-shoegaze",
        instrument: Instrument::Guitar,
        name: "Shoegaze",
        description: "Mur de fuzz, vibrato et reverb infinie",
        color: [0xba, 0x68, 0xc8],
        build: || {
            let mut s = base_guitar();
            s.enable(Drive, &[("mode", 2.0), ("gain", 7.0), ("tone", 0.4), ("blend", 1.0), ("level", -6.0)]);
            s.enable(GuitarAmp, &[("channel", 1.0), ("gain", 4.0), ("treble", -1.0)]);
            s.enable(Cab, &[("model", 4.0), ("bright", 0.4)]);
            s.enable(Vibrato, &[("rate", 4.0), ("depth", 0.3), ("mix", 0.6)]);
            s.enable(Delay, &[("time", 520.0), ("feedback", 0.55), ("tone", 0.4), ("mix", 0.3)]);
            s.enable(Reverb, &[("size", 0.95), ("damping", 0.3), ("mix", 0.5), ("lowcut", 200.0)]);
            s
        },
    },
    Style {
        id: "g-surf",
        instrument: Instrument::Guitar,
        name: "Surf",
        description: "Clean brillant, trémolo et reverb à ressort",
        color: [0x26, 0xc6, 0xda],
        build: || {
            let mut s = base_guitar();
            s.enable(GuitarAmp, &[("channel", 0.0), ("gain", 4.0), ("bass", -1.0), ("treble", 4.0), ("presence", 3.0)]);
            s.enable(Cab, &[("model", 5.0), ("bright", 0.8)]);
            s.enable(Tremolo, &[("rate", 6.0), ("depth", 0.5)]);
            s.enable(Reverb, &[("size", 0.6), ("damping", 0.2), ("mix", 0.35), ("lowcut", 250.0)]);
            s
        },
    },
    Style {
        id: "g-jazz",
        instrument: Instrument::Guitar,
        name: "Jazz",
        description: "Rond et doux, aigus arrondis",
        color: [0xa1, 0x88, 0x7f],
        build: || {
            let mut s = base_guitar();
            s.enable(Compressor, &[("threshold", -18.0), ("ratio", 2.0), ("attack", 20.0), ("makeup", 2.0)]);
            s.enable(
                GuitarAmp,
                &[("channel", 0.0), ("gain", 2.0), ("bass", 3.0), ("mid", 1.0), ("treble", -5.0), ("presence", -2.0)],
            );
            s.enable(Cab, &[("model", 5.0), ("bright", 0.2)]);
            s.enable(Reverb, &[("size", 0.35), ("damping", 0.7), ("mix", 0.12)]);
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
    fn styles_are_consistent() {
        let mut ids: Vec<_> = STYLES.iter().map(|s| s.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), STYLES.len(), "identifiants de styles en double");
        for instrument in [Instrument::Bass, Instrument::Guitar] {
            assert!(STYLES.iter().any(|s| s.instrument == instrument));
            // Chaque style active l'ampli de son instrument, et pas l'autre.
            for s in STYLES.iter().filter(|s| s.instrument == instrument) {
                let settings = s.settings();
                let (mine, other) = match instrument {
                    Instrument::Bass => (Amp, GuitarAmp),
                    Instrument::Guitar => (GuitarAmp, Amp),
                };
                assert!(settings.fx(mine).enabled && !settings.fx(other).enabled, "{}", s.id);
            }
        }
    }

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
