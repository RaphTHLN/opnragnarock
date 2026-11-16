//! Petites briques réutilisées par les effets : ligne à retard, LFO, suiveur d'enveloppe,
//! filtres à un pôle.

use std::f32::consts::{PI, TAU};

/// Coefficient d'un lissage exponentiel de durée `ms`.
#[inline]
pub fn time_coef(ms: f32, sample_rate: f32) -> f32 {
    (-1.0 / (ms.max(0.01) * 0.001 * sample_rate)).exp()
}

/// Ligne à retard circulaire avec lecture interpolée (retards fractionnaires).
/// Indispensable pour chorus, flanger, delay, pitch shifter…
#[derive(Debug, Clone, Default)]
pub struct DelayLine {
    buf: Vec<f32>,
    mask: usize,
    pos: usize,
}

impl DelayLine {
    /// Alloue de quoi retarder jusqu'à `max_samples`. Hors thread audio uniquement.
    pub fn allocate(&mut self, max_samples: usize) {
        let len = (max_samples + 4).next_power_of_two();
        self.buf = vec![0.0; len];
        self.mask = len - 1;
        self.pos = 0;
    }

    pub fn clear(&mut self) {
        self.buf.iter_mut().for_each(|s| *s = 0.0);
    }

    /// Retard maximal lisible (en échantillons).
    pub fn max_delay(&self) -> f32 {
        self.buf.len().saturating_sub(3) as f32
    }

    #[inline]
    pub fn write(&mut self, x: f32) {
        self.pos = (self.pos + 1) & self.mask;
        self.buf[self.pos] = x;
    }

    /// Lit l'échantillon écrit il y a `delay` échantillons (0 = le dernier écrit).
    #[inline]
    pub fn read(&self, delay: f32) -> f32 {
        let d = delay.clamp(0.0, self.max_delay());
        let i = d as usize;
        let frac = d - i as f32;
        let a = self.buf[self.pos.wrapping_sub(i) & self.mask];
        let b = self.buf[self.pos.wrapping_sub(i + 1) & self.mask];
        a + (b - a) * frac
    }
}

/// Oscillateur basse fréquence (modulations : chorus, phaser, trémolo…).
#[derive(Debug, Clone, Copy, Default)]
pub struct Lfo {
    phase: f32,
    inc: f32,
}

impl Lfo {
    pub fn set_rate(&mut self, hz: f32, sample_rate: f32) {
        self.inc = hz / sample_rate;
    }
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }
    #[inline]
    fn advance(&mut self) -> f32 {
        let p = self.phase;
        self.phase += self.inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        p
    }
    /// Sinus entre -1 et 1.
    #[inline]
    pub fn sine(&mut self) -> f32 {
        (self.advance() * TAU).sin()
    }
    /// Triangle entre -1 et 1.
    #[inline]
    pub fn triangle(&mut self) -> f32 {
        let p = self.advance();
        4.0 * (p - 0.5).abs() - 1.0
    }
}

/// Suiveur d'enveloppe : estime le volume instantané du signal.
#[derive(Debug, Clone, Copy, Default)]
pub struct EnvFollower {
    env: f32,
    att: f32,
    rel: f32,
}

impl EnvFollower {
    pub fn set_times(&mut self, attack_ms: f32, release_ms: f32, sample_rate: f32) {
        self.att = time_coef(attack_ms, sample_rate);
        self.rel = time_coef(release_ms, sample_rate);
    }
    pub fn reset(&mut self) {
        self.env = 0.0;
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let level = x.abs();
        let c = if level > self.env { self.att } else { self.rel };
        self.env = level + c * (self.env - level);
        self.env
    }
}

/// Passe-bas à un pôle (pente douce, 6 dB/octave). Le passe-haut s'obtient par `x - lp`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OnePole {
    a: f32,
    y: f32,
}

impl OnePole {
    pub fn set_cutoff(&mut self, hz: f32, sample_rate: f32) {
        self.a = 1.0 - (-TAU * hz.min(sample_rate * 0.45) / sample_rate).exp();
    }
    pub fn reset(&mut self) {
        self.y = 0.0;
    }
    #[inline]
    pub fn lowpass(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
    #[inline]
    pub fn highpass(&mut self, x: f32) -> f32 {
        x - self.lowpass(x)
    }
}

/// `tan(π·f/fs)` borné : utilisé par les filtres à fréquence modulée.
#[inline]
pub fn prewarp(freq: f32, sample_rate: f32) -> f32 {
    (PI * freq.clamp(10.0, sample_rate * 0.45) / sample_rate).tan()
}

/// Mélange sec / traité.
#[inline]
pub fn mix(dry: f32, wet: f32, amount: f32) -> f32 {
    dry + (wet - dry) * amount
}
