//! Effets temporels : delay et reverb.

use super::util::{DelayLine, OnePole};
use super::Effect;
use crate::filter::{Biquad, FilterKind};

// ---------------------------------------------------------------------------- Delay

/// Écho avec filtre dans la boucle (chaque répétition est un peu plus sombre, comme
/// un delay à bande).
#[derive(Debug, Clone, Default)]
pub struct Delay {
    sample_rate: f32,
    line: DelayLine,
    tone: OnePole,
    target: f32,
    current: f32,
    feedback: f32,
    mix: f32,
}

impl Effect for Delay {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        self.line.allocate((2.1 * fs) as usize);
        self.current = self.target.max(1.0);
        self.reset();
    }
    fn reset(&mut self) {
        self.line.clear();
        self.tone.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.target = p[0] * 0.001 * self.sample_rate;
        self.feedback = p[1];
        // Tonalité 0..1 → coupure 800 Hz .. 12 kHz.
        self.tone.set_cutoff(800.0 * 15f32.powf(p[2]), self.sample_rate);
        self.mix = p[3];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        // Glissement doux du temps de retard (pas de craquement quand on tourne le potard).
        self.current += (self.target - self.current) * 0.0005;
        let wet = self.line.read(self.current);
        let fb = self.tone.lowpass(wet) * self.feedback;
        self.line.write(x + fb);
        x + wet * self.mix
    }
}

// ---------------------------------------------------------------------------- Reverb

/// Filtre en peigne avec amortissement (élément de base de la reverb Freeverb).
#[derive(Debug, Clone, Default)]
struct Comb {
    buf: Vec<f32>,
    idx: usize,
    store: f32,
}

impl Comb {
    #[inline]
    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.store = out * (1.0 - damp) + self.store * damp;
        self.buf[self.idx] = x + self.store * feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

/// Passe-tout de diffusion.
#[derive(Debug, Clone, Default)]
struct AllPass {
    buf: Vec<f32>,
    idx: usize,
}

impl AllPass {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let buffered = self.buf[self.idx];
        let out = buffered - x;
        self.buf[self.idx] = x + buffered * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

/// Longueurs (en échantillons à 44,1 kHz) de l'algorithme Freeverb.
const COMB_TUNING: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_TUNING: [usize; 4] = [556, 441, 341, 225];

/// Reverb de type Freeverb (domaine public, Jezar). Le signal entrant est filtré en
/// passe-haut : réverbérer les graves d'une basse donne vite de la bouillie.
#[derive(Debug, Clone, Default)]
pub struct Reverb {
    sample_rate: f32,
    combs: Vec<Comb>,
    allpasses: Vec<AllPass>,
    lowcut: Biquad,
    feedback: f32,
    damp: f32,
    mix: f32,
}

impl Effect for Reverb {
    fn prepare(&mut self, fs: f32) {
        self.sample_rate = fs;
        let scale = fs / 44_100.0;
        self.combs = COMB_TUNING
            .iter()
            .map(|&n| Comb { buf: vec![0.0; ((n as f32 * scale) as usize).max(1)], ..Default::default() })
            .collect();
        self.allpasses = ALLPASS_TUNING
            .iter()
            .map(|&n| AllPass { buf: vec![0.0; ((n as f32 * scale) as usize).max(1)], idx: 0 })
            .collect();
        self.reset();
    }
    fn reset(&mut self) {
        for c in &mut self.combs {
            c.buf.iter_mut().for_each(|s| *s = 0.0);
            c.store = 0.0;
        }
        for a in &mut self.allpasses {
            a.buf.iter_mut().for_each(|s| *s = 0.0);
        }
        self.lowcut.reset();
    }
    fn set_params(&mut self, p: &[f32]) {
        self.feedback = 0.7 + p[0] * 0.28;
        self.damp = p[1] * 0.4;
        self.lowcut.set(FilterKind::HighPass { freq: p[2], q: 0.707 }, self.sample_rate);
        self.mix = p[3];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let input = self.lowcut.process_sample(x) * 0.015;
        let (fb, damp) = (self.feedback, self.damp);
        let mut wet: f32 = self.combs.iter_mut().map(|c| c.process(input, fb, damp)).sum();
        for a in &mut self.allpasses {
            wet = a.process(wet);
        }
        x + wet * self.mix * 3.0
    }
}
