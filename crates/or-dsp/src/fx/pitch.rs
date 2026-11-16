//! Effets de hauteur.
//!
//! - **Octaver** : façon pédale analogique. On isole la fondamentale (passe-bas), on
//!   détecte ses passages par zéro et on bascule un signal carré tous les deux cycles :
//!   on obtient une fréquence divisée par deux = une octave en dessous. Monophonique,
//!   parfait pour la basse.
//! - **Pitch Shift / Detune** : décalage granulaire. Deux têtes de lecture parcourent
//!   une ligne à retard à une vitesse différente de l'écriture (plus vite = plus aigu),
//!   et se relaient avec un fondu pour masquer les sauts.

use std::f32::consts::PI;

use super::util::{mix, DelayLine, EnvFollower};
use super::Effect;
use crate::filter::{Biquad, FilterKind};

// ------------------------------------------------------------------------- Octaver

#[derive(Debug, Clone, Default)]
pub struct Octaver {
    lp1: Biquad,
    lp2: Biquad,
    sub_lp: Biquad,
    up_hp: Biquad,
    env: EnvFollower,
    flip: f32,
    armed: bool,
    sub: f32,
    up: f32,
    dry: f32,
}

impl Effect for Octaver {
    fn prepare(&mut self, fs: f32) {
        let lp = FilterKind::LowPass { freq: 250.0, q: 0.707 };
        self.lp1.set(lp, fs);
        self.lp2.set(lp, fs);
        self.sub_lp.set(FilterKind::LowPass { freq: 300.0, q: 0.707 }, fs);
        self.up_hp.set(FilterKind::HighPass { freq: 40.0, q: 0.707 }, fs);
        self.env.set_times(2.0, 60.0, fs);
        self.reset();
    }

    fn reset(&mut self) {
        for f in [&mut self.lp1, &mut self.lp2, &mut self.sub_lp, &mut self.up_hp] {
            f.reset();
        }
        self.env.reset();
        self.flip = 1.0;
        self.armed = false;
    }

    fn set_params(&mut self, p: &[f32]) {
        self.sub = p[0];
        self.up = p[1];
        self.dry = p[2];
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let fundamental = self.lp2.process_sample(self.lp1.process_sample(x));
        let e = self.env.process(fundamental);

        // Bascule sur chaque passage par zéro montant (avec hystérésis anti-rebond).
        let hysteresis = e * 0.1 + 1e-4;
        if self.armed && fundamental > hysteresis {
            self.flip = -self.flip;
            self.armed = false;
        } else if fundamental < -hysteresis {
            self.armed = true;
        }

        let sub = self.sub_lp.process_sample(self.flip * e) * 1.5;
        // Redressement double alternance = fréquence doublée = octave au-dessus.
        let up = self.up_hp.process_sample(fundamental.abs()) * 2.0;
        x * self.dry + sub * self.sub + up * self.up
    }
}

// --------------------------------------------------------------- Pitch shifter core

/// Une tête de lecture : son retard courant et la longueur de fenêtre qu'elle utilise.
#[derive(Debug, Clone, Copy, Default)]
struct Head {
    delay: f32,
    window: f32,
}

/// Décaleur de hauteur granulaire à deux têtes, **synchronisé sur la période** de la
/// note jouée.
///
/// Chaque tête « saute » d'une fenêtre entière quand elle arrive au bout. Si cette
/// fenêtre est un multiple pair de la période de la note, le saut tombe pile en phase :
/// pas de battement ni de fréquence parasite. On détecte donc la période en continu
/// (passages par zéro de la fondamentale) et chaque tête adopte la nouvelle fenêtre à
/// son prochain saut, quand son volume est nul.
#[derive(Debug, Clone, Default)]
pub struct PitchCore {
    line: DelayLine,
    heads: [Head; 2],
    max_window: f32,
    window: f32,
    ratio: f32,
    // Détection de période.
    lp1: Biquad,
    lp2: Biquad,
    env: EnvFollower,
    armed: bool,
    since_crossing: f32,
    period: f32,
    min_period: f32,
    max_period: f32,
}

impl PitchCore {
    pub fn prepare(&mut self, sample_rate: f32, max_window_ms: f32) {
        self.max_window = max_window_ms * 0.001 * sample_rate;
        self.line.allocate(self.max_window as usize + 8);
        let lp = FilterKind::LowPass { freq: 500.0, q: 0.707 };
        self.lp1.set(lp, sample_rate);
        self.lp2.set(lp, sample_rate);
        self.env.set_times(1.0, 50.0, sample_rate);
        // Fondamentales détectables : ~30 Hz .. ~1 kHz.
        self.min_period = sample_rate / 1_000.0;
        self.max_period = sample_rate / 30.0;
        self.ratio = 1.0;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.line.clear();
        self.lp1.reset();
        self.lp2.reset();
        self.env.reset();
        self.armed = false;
        self.since_crossing = 0.0;
        self.period = 0.0;
        self.window = self.max_window;
        self.heads = [
            Head { delay: 0.0, window: self.max_window },
            Head { delay: self.max_window * 0.5, window: self.max_window },
        ];
    }

    /// Rapport de fréquence (2.0 = une octave au-dessus).
    pub fn set_ratio(&mut self, ratio: f32) {
        self.ratio = ratio;
    }

    /// Suit la période de la fondamentale et en déduit la fenêtre idéale.
    #[inline]
    fn track_period(&mut self, x: f32) {
        let f = self.lp2.process_sample(self.lp1.process_sample(x));
        let hysteresis = self.env.process(f) * 0.2 + 1e-4;
        self.since_crossing += 1.0;
        if self.armed && f > hysteresis {
            self.armed = false;
            let p = self.since_crossing;
            self.since_crossing = 0.0;
            if (self.min_period..=self.max_period).contains(&p) {
                self.period = if self.period == 0.0 { p } else { self.period + 0.3 * (p - self.period) };
                // Plus grand multiple pair de la période qui tient dans la fenêtre max.
                let two_p = 2.0 * self.period;
                self.window = (two_p * (self.max_window / two_p).floor()).max(two_p).min(self.max_window);
            }
        } else if f < -hysteresis {
            self.armed = true;
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.line.write(x);
        self.track_period(x);

        // Le retard varie de (1 - ratio) échantillon par échantillon.
        let step = 1.0 - self.ratio;
        let (mut out, mut gains) = (0.0, 0.0);
        for h in &mut self.heads {
            h.delay += step;
            if h.delay < 0.0 {
                h.delay += self.window;
                h.window = self.window;
            } else if h.delay >= h.window {
                h.delay -= h.window;
                h.window = self.window;
            }
            // Fenêtre sin² : volume nul au moment du saut.
            let g = (PI * h.delay / h.window).sin().powi(2);
            out += self.line.read(h.delay + 1.0) * g;
            gains += g;
        }
        // Normalisation : les deux fenêtres peuvent différer brièvement.
        out / gains.max(0.5)
    }
}

fn ratio(semitones: f32, cents: f32) -> f32 {
    2f32.powf((semitones + cents / 100.0) / 12.0)
}

// ---------------------------------------------------------------------- Pitch Shift

#[derive(Debug, Clone, Default)]
pub struct PitchShift {
    core: PitchCore,
    mix: f32,
}

impl Effect for PitchShift {
    fn prepare(&mut self, fs: f32) {
        // Fenêtre longue : nécessaire pour les fréquences graves de la basse.
        self.core.prepare(fs, 60.0);
    }
    fn reset(&mut self) {
        self.core.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.core.set_ratio(ratio(p[0].round(), p[1]));
        self.mix = p[2];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let wet = self.core.process(x);
        mix(x, wet, self.mix)
    }
}

// --------------------------------------------------------------------------- Detune

#[derive(Debug, Clone, Default)]
pub struct Detune {
    up: PitchCore,
    down: PitchCore,
    mix: f32,
}

impl Effect for Detune {
    fn prepare(&mut self, fs: f32) {
        self.up.prepare(fs, 40.0);
        self.down.prepare(fs, 47.0); // fenêtres différentes : moins de battements
    }
    fn reset(&mut self) {
        self.up.reset();
        self.down.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.up.set_ratio(ratio(0.0, p[0]));
        self.down.set_ratio(ratio(0.0, -p[0]));
        self.mix = p[1];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let wet = 0.5 * (self.up.process(x) + self.down.process(x));
        x * (1.0 - 0.5 * self.mix) + wet * self.mix
    }
}
