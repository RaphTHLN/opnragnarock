//! Accordeur : détection de hauteur par l'algorithme **YIN** (de Cheveigné & Kawahara).
//!
//! Principe : on cherche le décalage `τ` pour lequel le signal ressemble le plus à
//! lui-même décalé de `τ` (= une période). YIN normalise cette « différence » pour
//! éviter de confondre une période avec ses multiples, puis affine par interpolation.
//!
//! Prévu pour tourner hors du thread audio (dans l'UI), sur ~80 ms de signal
//! sous-échantillonné.

/// Hauteur détectée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pitch {
    pub hz: f32,
    /// Confiance 0..1 (1 = signal parfaitement périodique).
    pub clarity: f32,
}

/// Note la plus proche d'une fréquence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    pub name: &'static str,
    pub octave: i32,
    /// Écart à la note juste, en cents (-50..50).
    pub cents: f32,
}

const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// Note la plus proche (La 4 = 440 Hz).
pub fn note_of(hz: f32) -> Note {
    let midi = 69.0 + 12.0 * (hz / 440.0).log2();
    let nearest = midi.round();
    let n = nearest as i32;
    Note { name: NAMES[n.rem_euclid(12) as usize], octave: n.div_euclid(12) - 1, cents: (midi - nearest) * 100.0 }
}

/// Détecte la fréquence fondamentale de `x` (échantillonné à `sample_rate`) entre
/// `min_hz` et `max_hz`. Renvoie `None` si le signal est trop faible ou pas assez
/// périodique.
pub fn detect(x: &[f32], sample_rate: f32, min_hz: f32, max_hz: f32) -> Option<Pitch> {
    let rms = (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt();
    if rms < 0.002 {
        return None;
    }

    let tau_min = (sample_rate / max_hz).floor().max(2.0) as usize;
    let tau_max = (sample_rate / min_hz).ceil() as usize;
    let window = x.len().checked_sub(tau_max + 1)?;
    if window < tau_max / 2 {
        return None;
    }

    // Fonction de différence cumulée normalisée (CMND).
    let mut cmnd = vec![1.0f32; tau_max + 2];
    let mut running = 0.0f32;
    for tau in 1..=tau_max + 1 {
        let d: f32 = (0..window)
            .map(|j| {
                let diff = x[j] - x[j + tau];
                diff * diff
            })
            .sum();
        running += d;
        cmnd[tau] = if running > 0.0 { d * tau as f32 / running } else { 1.0 };
    }

    // Premier creux sous le seuil, puis on descend jusqu'au minimum local.
    const THRESHOLD: f32 = 0.15;
    let mut tau = (tau_min..=tau_max).find(|&t| cmnd[t] < THRESHOLD).or_else(|| {
        // Sinon : minimum global (si raisonnablement net).
        let best = (tau_min..=tau_max).min_by(|&a, &b| cmnd[a].total_cmp(&cmnd[b]))?;
        (cmnd[best] < 0.35).then_some(best)
    })?;
    while tau < tau_max && cmnd[tau + 1] < cmnd[tau] {
        tau += 1;
    }

    // Interpolation parabolique autour du creux.
    let (a, b, c) = (cmnd[tau - 1], cmnd[tau], cmnd[tau + 1]);
    let denom = a - 2.0 * b + c;
    let shift = if denom.abs() > 1e-9 { 0.5 * (a - c) / denom } else { 0.0 };
    let period = tau as f32 + shift.clamp(-1.0, 1.0);

    Some(Pitch { hz: sample_rate / period, clarity: (1.0 - b).clamp(0.0, 1.0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, fs: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let t = i as f32 / fs;
                // Fondamentale + harmoniques, comme une vraie corde.
                0.5 * (std::f32::consts::TAU * hz * t).sin()
                    + 0.3 * (std::f32::consts::TAU * 2.0 * hz * t).sin()
                    + 0.2 * (std::f32::consts::TAU * 3.0 * hz * t).sin()
            })
            .collect()
    }

    #[test]
    fn detects_bass_strings() {
        // Mi grave (41.2 Hz), La, Ré, Sol d'une basse 4 cordes, et un Si grave (5 cordes).
        for hz in [30.87, 41.2, 55.0, 73.42, 98.0, 440.0] {
            let x = sine(hz, 12_000.0, 1024);
            let p = detect(&x, 12_000.0, 28.0, 1_000.0).expect("rien détecté");
            assert!((p.hz - hz).abs() / hz < 0.005, "{hz} Hz détecté à {}", p.hz);
        }
    }

    #[test]
    fn silence_is_none() {
        assert!(detect(&[0.0; 1024], 12_000.0, 28.0, 1_000.0).is_none());
    }

    #[test]
    fn note_names() {
        let n = note_of(41.2);
        assert_eq!((n.name, n.octave), ("E", 1));
        assert!(n.cents.abs() < 1.0);
        let a = note_of(445.0);
        assert_eq!((a.name, a.octave), ("A", 4));
        assert!((a.cents - 19.6).abs() < 0.5);
    }
}
