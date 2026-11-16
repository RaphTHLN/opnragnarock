//! Filtres biquad (filtres du 2ᵉ ordre), d'après le « Audio EQ Cookbook » de Robert
//! Bristow-Johnson. C'est la brique de base de presque tous les égaliseurs.
//!
//! Un biquad calcule : `y[n] = b0·x[n] + b1·x[n-1] + b2·x[n-2] - a1·y[n-1] - a2·y[n-2]`.
//! On l'implémente en « forme directe II transposée », numériquement stable en f32.

use std::f32::consts::PI;

/// Type de filtre et ses réglages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilterKind {
    /// Coupe ce qui est sous `freq`.
    HighPass { freq: f32, q: f32 },
    /// Coupe ce qui est au-dessus de `freq`.
    LowPass { freq: f32, q: f32 },
    /// Monte/baisse les graves sous `freq` de `gain_db`.
    LowShelf { freq: f32, gain_db: f32 },
    /// Monte/baisse les aigus au-dessus de `freq` de `gain_db`.
    HighShelf { freq: f32, gain_db: f32 },
    /// Cloche centrée sur `freq`, largeur réglée par `q` (plus grand = plus étroit).
    Peak { freq: f32, q: f32, gain_db: f32 },
}

#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for Biquad {
    /// Filtre neutre (laisse tout passer).
    fn default() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }
}

impl Biquad {
    pub fn new(kind: FilterKind, sample_rate: f32) -> Self {
        let mut f = Self::default();
        f.set(kind, sample_rate);
        f
    }

    /// Recalcule les coefficients sans toucher à l'état (pas de clic).
    pub fn set(&mut self, kind: FilterKind, sample_rate: f32) {
        // On borne la fréquence sous Nyquist pour rester stable.
        let clamp = |f: f32| f.clamp(10.0, (sample_rate * 0.49).max(10.0));
        // Shelving avec pente S = 1 : alpha = sin(w0)/2 · sqrt((A + 1/A)(1/S - 1) + 2)
        // se simplifie en sin(w0)/2 · sqrt(2).
        let shelf_alpha = |w0: f32, _a: f32| (w0.sin() / 2.0) * std::f32::consts::SQRT_2;

        let (b0, b1, b2, a0, a1, a2) = match kind {
            FilterKind::LowPass { freq, q } => {
                let w0 = 2.0 * PI * clamp(freq) / sample_rate;
                let (s, c) = w0.sin_cos();
                let alpha = s / (2.0 * q);
                ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha)
            }
            FilterKind::HighPass { freq, q } => {
                let w0 = 2.0 * PI * clamp(freq) / sample_rate;
                let (s, c) = w0.sin_cos();
                let alpha = s / (2.0 * q);
                ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha)
            }
            FilterKind::Peak { freq, q, gain_db } => {
                let a = 10f32.powf(gain_db / 40.0);
                let w0 = 2.0 * PI * clamp(freq) / sample_rate;
                let (s, c) = w0.sin_cos();
                let alpha = s / (2.0 * q);
                (1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a)
            }
            FilterKind::LowShelf { freq, gain_db } => {
                let a = 10f32.powf(gain_db / 40.0);
                let w0 = 2.0 * PI * clamp(freq) / sample_rate;
                let (_, c) = w0.sin_cos();
                let alpha = shelf_alpha(w0, a);
                let sa = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * c + sa),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                    a * ((a + 1.0) - (a - 1.0) * c - sa),
                    (a + 1.0) + (a - 1.0) * c + sa,
                    -2.0 * ((a - 1.0) + (a + 1.0) * c),
                    (a + 1.0) + (a - 1.0) * c - sa,
                )
            }
            FilterKind::HighShelf { freq, gain_db } => {
                let a = 10f32.powf(gain_db / 40.0);
                let w0 = 2.0 * PI * clamp(freq) / sample_rate;
                let (_, c) = w0.sin_cos();
                let alpha = shelf_alpha(w0, a);
                let sa = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * c + sa),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                    a * ((a + 1.0) + (a - 1.0) * c - sa),
                    (a + 1.0) - (a - 1.0) * c + sa,
                    2.0 * ((a - 1.0) - (a + 1.0) * c),
                    (a + 1.0) - (a - 1.0) * c - sa,
                )
            }
        };

        // Normalisation par a0.
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gain mesuré d'un filtre sur un sinus de fréquence `freq`.
    fn measure(kind: FilterKind, freq: f32) -> f32 {
        let fs = 48_000.0;
        let mut f = Biquad::new(kind, fs);
        let mut peak: f32 = 0.0;
        for n in 0..48_000 {
            let x = (2.0 * PI * freq * n as f32 / fs).sin();
            let y = f.process_sample(x);
            if n > 24_000 {
                peak = peak.max(y.abs());
            }
        }
        peak
    }

    #[test]
    fn lowpass_passes_lows_cuts_highs() {
        let k = FilterKind::LowPass { freq: 1_000.0, q: 0.707 };
        assert!((measure(k, 100.0) - 1.0).abs() < 0.02);
        assert!(measure(k, 10_000.0) < 0.02);
    }

    #[test]
    fn peak_boost_matches_gain() {
        let k = FilterKind::Peak { freq: 1_000.0, q: 1.0, gain_db: 6.0 };
        let g = measure(k, 1_000.0);
        assert!((crate::gain_to_db(g) - 6.0).abs() < 0.2, "gain = {g}");
    }

    #[test]
    fn shelves_match_gain() {
        let low = FilterKind::LowShelf { freq: 200.0, gain_db: 9.0 };
        assert!((crate::gain_to_db(measure(low, 30.0)) - 9.0).abs() < 0.5);
        let high = FilterKind::HighShelf { freq: 2_000.0, gain_db: -9.0 };
        assert!((crate::gain_to_db(measure(high, 15_000.0)) + 9.0).abs() < 0.5);
    }
}
