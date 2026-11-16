//! Suréchantillonnage (oversampling).
//!
//! Pourquoi : une saturation (`tanh`, etc.) crée des harmoniques au-dessus de Nyquist
//! qui se replient en fréquences parasites (aliasing, son « numérique » et sale).
//! En faisant tourner la saturation à 2× ou 4× la fréquence d'échantillonnage, ces
//! harmoniques ont la place d'exister, puis on les filtre avant de redescendre.
//!
//! Méthode (simple, à améliorer plus tard par des filtres polyphase demi-bande) :
//! 1. *montée* : on insère N-1 zéros entre chaque échantillon puis on filtre passe-bas ;
//! 2. *traitement* : on applique la non-linéarité à chaque sous-échantillon ;
//! 3. *descente* : on filtre passe-bas puis on ne garde qu'un échantillon sur N.
//!
//! Les passe-bas sont un Butterworth d'ordre 8 (4 biquads en cascade).
//! Note : ce filtre IIR introduit un déphasage. Si on mélange un signal suréchantillonné
//! avec un signal « sec », il faudra compenser (TODO v0.1).

use crate::filter::{Biquad, FilterKind};

/// Facteurs Q d'un Butterworth d'ordre 8 décomposé en 4 biquads.
const BUTTERWORTH_8_Q: [f32; 4] = [0.5098, 0.6013, 0.9000, 2.5629];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Factor {
    X1 = 1,
    X2 = 2,
    X4 = 4,
}

#[derive(Debug, Clone)]
pub struct Oversampler {
    factor: Factor,
    up: [Biquad; 4],
    down: [Biquad; 4],
}

impl Oversampler {
    pub fn new(factor: Factor) -> Self {
        Self { factor, up: [Biquad::default(); 4], down: [Biquad::default(); 4] }
    }

    pub fn factor(&self) -> Factor {
        self.factor
    }

    /// `sample_rate` est la fréquence de base (celle de l'hôte).
    pub fn prepare(&mut self, sample_rate: f32, factor: Factor) {
        self.factor = factor;
        let n = factor as usize as f32;
        let os_rate = sample_rate * n;
        // Coupure juste sous le Nyquist d'origine.
        let cutoff = sample_rate * 0.45;
        for (i, q) in BUTTERWORTH_8_Q.iter().enumerate() {
            let k = FilterKind::LowPass { freq: cutoff, q: *q };
            self.up[i].set(k, os_rate);
            self.down[i].set(k, os_rate);
        }
        self.reset();
    }

    pub fn reset(&mut self) {
        self.up.iter_mut().chain(self.down.iter_mut()).for_each(Biquad::reset);
    }

    /// Traite un échantillon : `f` est appelée N fois, à la fréquence suréchantillonnée.
    #[inline]
    pub fn process_sample(&mut self, x: f32, mut f: impl FnMut(f32) -> f32) -> f32 {
        let n = self.factor as usize;
        if n == 1 {
            return f(x);
        }
        let mut out = 0.0;
        for i in 0..n {
            // Insertion de zéros ; le ×n compense la perte d'énergie.
            let stuffed = if i == 0 { x * n as f32 } else { 0.0 };
            let up = self.up.iter_mut().fold(stuffed, |s, b| b.process_sample(s));
            let y = f(up);
            let down = self.down.iter_mut().fold(y, |s, b| b.process_sample(s));
            if i == n - 1 {
                out = down;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_passthrough_keeps_level() {
        for factor in [Factor::X1, Factor::X2, Factor::X4] {
            let fs = 48_000.0;
            let mut os = Oversampler::new(factor);
            os.prepare(fs, factor);
            let mut peak: f32 = 0.0;
            for n in 0..48_000 {
                let x = (2.0 * std::f32::consts::PI * 440.0 * n as f32 / fs).sin();
                let y = os.process_sample(x, |s| s);
                if n > 24_000 {
                    peak = peak.max(y.abs());
                }
            }
            assert!((peak - 1.0).abs() < 0.03, "{factor:?}: peak = {peak}");
        }
    }
}
