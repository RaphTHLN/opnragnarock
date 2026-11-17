//! Analyse spectrale pour le visualiseur : FFT + regroupement en bandes logarithmiques.
//!
//! La FFT (transformée de Fourier rapide) décompose un morceau de signal en fréquences.
//! On applique d'abord une fenêtre de Hann (adoucit les bords du morceau, sinon des
//! fréquences parasites apparaissent), puis on regroupe les résultats en bandes
//! espacées comme l'oreille les perçoit (logarithmiquement : autant de bandes entre
//! 50 et 100 Hz qu'entre 5 et 10 kHz).
//!
//! Tourne hors du thread audio (dans l'UI) : allocations autorisées dans `new`.

use std::f32::consts::PI;

/// FFT radix-2 en place (taille puissance de 2). `re`/`im` : parties réelle et imaginaire.
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    assert!(n.is_power_of_two() && im.len() == n);

    // Permutation par inversion des bits.
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    // Papillons.
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f32;
        let (w_re, w_im) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let a = start + k;
                let b = a + len / 2;
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * w_re - ci * w_im;
                ci = cr * w_im + ci * w_re;
                cr = next;
            }
        }
        len <<= 1;
    }
}

/// Analyseur : spectre en `bands` bandes, valeurs normalisées 0..1 (≈ -80..0 dBFS).
pub struct Analyzer {
    size: usize,
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    /// Pour chaque bande : plage d'indices FFT [début, fin).
    ranges: Vec<(usize, usize)>,
}

impl Analyzer {
    pub fn new(size: usize, sample_rate: f32, bands: usize, min_hz: f32, max_hz: f32) -> Self {
        assert!(size.is_power_of_two());
        let window = (0..size).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / size as f32).cos()).collect();
        let bin_hz = sample_rate / size as f32;
        let max_hz = max_hz.min(sample_rate * 0.5);
        let ranges = (0..bands)
            .map(|b| {
                let f0 = min_hz * (max_hz / min_hz).powf(b as f32 / bands as f32);
                let f1 = min_hz * (max_hz / min_hz).powf((b + 1) as f32 / bands as f32);
                let i0 = ((f0 / bin_hz).floor() as usize).max(1);
                let i1 = ((f1 / bin_hz).ceil() as usize).max(i0 + 1).min(size / 2);
                (i0, i1)
            })
            .collect();
        Self { size, window, re: vec![0.0; size], im: vec![0.0; size], ranges }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// Analyse les `size` derniers échantillons de `x` (complétés par des zéros).
    pub fn bands(&mut self, x: &[f32], out: &mut Vec<f32>) {
        let start = x.len().saturating_sub(self.size);
        let tail = &x[start..];
        for i in 0..self.size {
            self.re[i] = tail.get(i).copied().unwrap_or(0.0) * self.window[i];
            self.im[i] = 0.0;
        }
        fft(&mut self.re, &mut self.im);

        // Gain de la fenêtre de Hann (moyenne 0.5) : une sinusoïde d'amplitude 1
        // donne alors une valeur proche de 0 dB.
        let norm = 4.0 / self.size as f32;
        out.clear();
        for &(i0, i1) in &self.ranges {
            let peak =
                (i0..i1).map(|i| (self.re[i] * self.re[i] + self.im[i] * self.im[i]).sqrt()).fold(0.0f32, f32::max);
            let db = 20.0 * (peak * norm).max(1e-6).log10();
            out.push(((db + 80.0) / 80.0).clamp(0.0, 1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_lands_in_the_right_band() {
        let fs = 48_000.0;
        let mut a = Analyzer::new(2048, fs, 48, 30.0, 16_000.0);
        let x: Vec<f32> = (0..2048).map(|n| 0.5 * (2.0 * PI * 440.0 * n as f32 / fs).sin()).collect();
        let mut bands = Vec::new();
        a.bands(&x, &mut bands);
        let (best, &level) = bands.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
        let (i0, i1) = a.ranges[best];
        let bin_hz = fs / 2048.0;
        assert!(i0 as f32 * bin_hz <= 460.0 && i1 as f32 * bin_hz >= 420.0, "bande {best} : {i0}..{i1}");
        // 0.5 d'amplitude ≈ -6 dBFS → (80 - 6) / 80 ≈ 0.92
        assert!((level - 0.92).abs() < 0.05, "niveau {level}");
    }

    #[test]
    fn silence_is_zero() {
        let mut a = Analyzer::new(1024, 48_000.0, 32, 30.0, 16_000.0);
        let mut bands = Vec::new();
        a.bands(&[0.0; 1024], &mut bands);
        assert!(bands.iter().all(|&b| b == 0.0));
    }
}
