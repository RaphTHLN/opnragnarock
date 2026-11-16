//! La chaîne complète d'OpenRagnarock, partagée par le plugin et l'application autonome.
//!
//! ```text
//! gain d'entrée ─► [ effet 1 ] ─► [ effet 2 ] ─► … ─► [ effet N ] ─► gain de sortie
//! ```
//!
//! Les effets sont ceux de [`FxKind::ALL`], dans cet ordre. Chacun peut être activé ou
//! contourné (bypass). Les gains d'entrée/sortie sont lissés échantillon par échantillon ;
//! les réglages des effets sont appliqués par bloc, seulement quand ils changent.

use crate::fx::{Effect, FxKind, MAX_PARAMS, N_FX};
use crate::oversampling::Factor;
use crate::{db_to_gain, Processor};

/// État d'un effet : activé ou non, et ses réglages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxState {
    pub enabled: bool,
    pub params: [f32; MAX_PARAMS],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainSettings {
    pub input_gain_db: f32,
    pub output_gain_db: f32,
    pub oversampling: Factor,
    /// Indexé comme [`FxKind::ALL`].
    pub fx: [FxState; N_FX],
}

impl Default for ChainSettings {
    /// Tout aux valeurs par défaut ; seuls le gate, l'ampli et le baffle sont actifs.
    fn default() -> Self {
        let fx = FxKind::ALL.map(|k| FxState {
            enabled: matches!(k, FxKind::Gate | FxKind::Amp | FxKind::Cab),
            params: k.default_params(),
        });
        Self { input_gain_db: 0.0, output_gain_db: 0.0, oversampling: Factor::X4, fx }
    }
}

impl ChainSettings {
    /// Comme `default()` mais avec tous les effets coupés.
    pub fn all_off() -> Self {
        let mut s = Self::default();
        s.fx.iter_mut().for_each(|f| f.enabled = false);
        s
    }

    pub fn fx(&self, kind: FxKind) -> &FxState {
        &self.fx[kind.index()]
    }

    pub fn fx_mut(&mut self, kind: FxKind) -> &mut FxState {
        &mut self.fx[kind.index()]
    }

    /// Active un effet et règle quelques paramètres par identifiant.
    /// Ex. : `s.enable(FxKind::Delay, &[("time", 350.0), ("mix", 0.2)])`.
    pub fn enable(&mut self, kind: FxKind, values: &[(&str, f32)]) -> &mut Self {
        self.fx_mut(kind).enabled = true;
        for (id, v) in values {
            self.set(kind, id, *v);
        }
        self
    }

    /// Règle un paramètre par identifiant (ignoré si l'identifiant n'existe pas).
    pub fn set(&mut self, kind: FxKind, id: &str, value: f32) {
        if let Some(i) = kind.param_index(id) {
            let spec = &kind.params()[i];
            self.fx_mut(kind).params[i] = value.clamp(spec.min, spec.max);
        } else {
            debug_assert!(false, "paramètre inconnu {}.{id}", kind.id());
        }
    }

    pub fn get(&self, kind: FxKind, id: &str) -> f32 {
        kind.param_index(id).map_or(0.0, |i| self.fx(kind).params[i])
    }
}

/// Lissage exponentiel simple (≈ 20 ms) d'une valeur de gain.
#[derive(Debug, Clone, Copy)]
struct Smoothed {
    current: f32,
    target: f32,
    coef: f32,
}

impl Smoothed {
    fn new(v: f32) -> Self {
        Self { current: v, target: v, coef: 0.999 }
    }
    fn prepare(&mut self, sample_rate: f32) {
        self.coef = (-1.0 / (0.020 * sample_rate)).exp();
    }
    #[inline]
    fn next(&mut self) -> f32 {
        self.current = self.target + self.coef * (self.current - self.target);
        self.current
    }
}

pub struct Chain {
    settings: ChainSettings,
    slots: Vec<Box<dyn Effect>>,
    in_gain: Smoothed,
    out_gain: Smoothed,
    prepared: bool,
}

impl Default for Chain {
    /// Crée tous les effets (alloue : hors thread audio).
    fn default() -> Self {
        Self {
            settings: ChainSettings::default(),
            slots: FxKind::ALL.iter().map(|k| k.create()).collect(),
            prepared: false,
            in_gain: Smoothed::new(1.0),
            out_gain: Smoothed::new(1.0),
        }
    }
}

impl Chain {
    pub fn settings(&self) -> &ChainSettings {
        &self.settings
    }

    /// À appeler une fois par bloc. Ne transmet aux effets que ce qui a changé ;
    /// n'alloue jamais.
    pub fn set_settings(&mut self, s: &ChainSettings) {
        if s.oversampling != self.settings.oversampling {
            self.slots.iter_mut().for_each(|fx| fx.set_oversampling(s.oversampling));
        }
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let (old, new) = (&self.settings.fx[i], &s.fx[i]);
            // Avant `prepare()`, la fréquence d'échantillonnage est inconnue : les réglages
            // seront transmis par `prepare()` lui-même.
            if self.prepared && old.params != new.params {
                slot.set_params(&new.params);
            }
            if new.enabled && !old.enabled {
                // Repart d'un état propre (pas de vieille queue de delay qui ressurgit).
                slot.reset();
            }
        }
        self.in_gain.target = db_to_gain(s.input_gain_db);
        self.out_gain.target = db_to_gain(s.output_gain_db);
        self.settings = *s;
    }
}

impl Processor for Chain {
    fn prepare(&mut self, sample_rate: f32) {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            slot.set_oversampling(self.settings.oversampling);
            slot.prepare(sample_rate);
            slot.set_params(&self.settings.fx[i].params);
        }
        self.prepared = true;
        self.in_gain.prepare(sample_rate);
        self.out_gain.prepare(sample_rate);
        self.in_gain.current = db_to_gain(self.settings.input_gain_db);
        self.out_gain.current = db_to_gain(self.settings.output_gain_db);
    }

    fn reset(&mut self) {
        self.slots.iter_mut().for_each(|s| s.reset());
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let mut y = x * self.in_gain.next();
        for (slot, state) in self.slots.iter_mut().zip(&self.settings.fx) {
            if state.enabled {
                y = slot.process_sample(y);
            }
        }
        y * self.out_gain.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypassed_chain_is_transparent() {
        let mut c = Chain::default();
        c.set_settings(&ChainSettings::all_off());
        c.prepare(48_000.0);
        for n in 0..1000 {
            let x = (n as f32 * 0.01).sin();
            assert!((c.process_sample(x) - x).abs() < 1e-6);
        }
    }

    /// Mesure de charge CPU : `cargo test -p or-dsp --release -- --ignored --nocapture`
    #[test]
    #[ignore = "mesure de performance"]
    fn cpu_load_everything_on() {
        let fs = 48_000.0;
        let mut c = Chain::default();
        let mut s = ChainSettings::default();
        s.fx.iter_mut().for_each(|f| f.enabled = true);
        c.prepare(fs);
        c.set_settings(&s);
        let seconds = 10;
        let start = std::time::Instant::now();
        let mut acc = 0.0f32;
        for n in 0..(fs as usize * seconds) {
            acc += c.process_sample(0.5 * (n as f32 * 0.0072).sin());
        }
        let elapsed = start.elapsed().as_secs_f32();
        println!(
            "{} effets, oversampling 4x : {:.1} % d'un cœur (somme {acc:.1})",
            crate::fx::N_FX,
            elapsed / seconds as f32 * 100.0
        );
    }

    #[test]
    fn everything_on_is_stable() {
        let mut c = Chain::default();
        let mut s = ChainSettings::default();
        s.fx.iter_mut().for_each(|f| f.enabled = true);
        c.prepare(48_000.0);
        c.set_settings(&s);
        for n in 0..48_000 {
            let y = c.process_sample(0.8 * (n as f32 * 0.007).sin());
            assert!(y.is_finite() && y.abs() < 50.0, "y = {y}");
        }
    }
}
