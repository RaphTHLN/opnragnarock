//! Paramètres exposés à l'hôte (automatisables dans le DAW).
//!
//! Ils sont générés automatiquement à partir du catalogue d'effets (`or_dsp::fx`) :
//! chaque effet donne un interrupteur `<effet>_on` et un paramètre `<effet>_<réglage>`.
//! Ces identifiants ne doivent JAMAIS changer après une release : ils identifient les
//! paramètres dans les projets sauvegardés des utilisateurs.

use std::sync::Arc;

use nih_plug::prelude::*;
use or_dsp::chain::{ChainSettings, FxState};
use or_dsp::fx::{FxKind, ParamSpec, MAX_PARAMS};
use or_dsp::oversampling::Factor;

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingChoice {
    #[name = "1x"]
    X1,
    #[name = "2x"]
    X2,
    #[name = "4x"]
    X4,
}

impl From<OversamplingChoice> for Factor {
    fn from(c: OversamplingChoice) -> Self {
        match c {
            OversamplingChoice::X1 => Factor::X1,
            OversamplingChoice::X2 => Factor::X2,
            OversamplingChoice::X4 => Factor::X4,
        }
    }
}

fn db_param(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_unit(" dB")
        .with_step_size(0.1)
}

/// Crée le paramètre hôte correspondant à la description d'un réglage.
fn float_param(kind: FxKind, spec: &'static ParamSpec) -> FloatParam {
    let range = if spec.log {
        FloatRange::Skewed { min: spec.min, max: spec.max, factor: FloatRange::skew_factor(-1.5) }
    } else {
        FloatRange::Linear { min: spec.min, max: spec.max }
    };
    let mut p = FloatParam::new(format!("{} {}", kind.name(), spec.name), spec.default, range)
        .with_value_to_string(Arc::new(move |v| spec.format(v)));
    if !spec.choices.is_empty() {
        p = p.with_step_size(1.0);
    }
    p
}

pub struct FxParams {
    pub enabled: BoolParam,
    pub params: Vec<FloatParam>,
}

pub struct OrParams {
    pub input_gain: FloatParam,
    pub output_gain: FloatParam,
    pub oversampling: EnumParam<OversamplingChoice>,
    /// Indexé comme `FxKind::ALL`.
    pub fx: Vec<FxParams>,
}

impl Default for OrParams {
    fn default() -> Self {
        let defaults = ChainSettings::default();
        Self {
            input_gain: db_param("Input", 0.0, -24.0, 24.0),
            output_gain: db_param("Output", 0.0, -36.0, 12.0),
            oversampling: EnumParam::new("Oversampling", OversamplingChoice::X4),
            fx: FxKind::ALL
                .iter()
                .map(|&kind| FxParams {
                    enabled: BoolParam::new(kind.name(), defaults.fx(kind).enabled),
                    params: kind.params().iter().map(|spec| float_param(kind, spec)).collect(),
                })
                .collect(),
        }
    }
}

impl OrParams {
    /// Lit l'état complet des paramètres de l'hôte.
    pub fn to_settings(&self) -> ChainSettings {
        let mut s = ChainSettings::default();
        s.input_gain_db = self.input_gain.value();
        s.output_gain_db = self.output_gain.value();
        s.oversampling = self.oversampling.value().into();
        for (state, p) in s.fx.iter_mut().zip(&self.fx) {
            let mut params = [0.0; MAX_PARAMS];
            for (slot, fp) in params.iter_mut().zip(&p.params) {
                *slot = fp.value();
            }
            *state = FxState { enabled: p.enabled.value(), params };
        }
        s
    }
}

// SAFETY : les pointeurs renvoyés pointent vers des champs de `self`, qui vit dans un
// `Arc` pendant toute la vie du plugin et n'est jamais déplacé ni modifié structurellement.
unsafe impl Params for OrParams {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        let mut map = vec![
            ("in_gain".to_string(), self.input_gain.as_ptr(), String::new()),
            ("out_gain".to_string(), self.output_gain.as_ptr(), String::new()),
            ("os".to_string(), self.oversampling.as_ptr(), String::new()),
        ];
        for (kind, p) in FxKind::ALL.iter().zip(&self.fx) {
            let group = kind.name().to_string();
            map.push((format!("{}_on", kind.id()), p.enabled.as_ptr(), group.clone()));
            for (spec, fp) in kind.params().iter().zip(&p.params) {
                map.push((format!("{}_{}", kind.id(), spec.id), fp.as_ptr(), group.clone()));
            }
        }
        map
    }
}
