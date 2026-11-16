//! Paramètres exposés à l'hôte (automatisables dans le DAW).
//! Les `#[id]` ne doivent JAMAIS changer après une release : ils identifient les
//! paramètres dans les projets sauvegardés des utilisateurs.

use nih_plug::prelude::*;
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
        .with_smoother(SmoothingStyle::Linear(30.0))
}

#[derive(Params)]
pub struct OrParams {
    // --- Entrée / sortie ---
    #[id = "in_gain"]
    pub input_gain: FloatParam,
    #[id = "out_gain"]
    pub output_gain: FloatParam,

    // --- Noise gate ---
    #[id = "gate_on"]
    pub gate_enabled: BoolParam,
    #[id = "gate_thr"]
    pub gate_threshold: FloatParam,

    // --- Fenrir ---
    #[id = "amp_on"]
    pub amp_enabled: BoolParam,
    #[id = "drive"]
    pub drive: FloatParam,
    #[id = "blend"]
    pub blend: FloatParam,
    #[id = "bass"]
    pub bass: FloatParam,
    #[id = "mid"]
    pub mid: FloatParam,
    #[id = "treble"]
    pub treble: FloatParam,
    #[id = "amp_vol"]
    pub amp_volume: FloatParam,

    // --- Qualité ---
    #[id = "os"]
    pub oversampling: EnumParam<OversamplingChoice>,
}

impl Default for OrParams {
    fn default() -> Self {
        Self {
            input_gain: db_param("Input", 0.0, -24.0, 24.0),
            output_gain: db_param("Output", 0.0, -36.0, 12.0),

            gate_enabled: BoolParam::new("Gate", true),
            gate_threshold: db_param("Gate Threshold", -60.0, -96.0, 0.0),

            amp_enabled: BoolParam::new("Amp", true),
            drive: FloatParam::new("Drive", 4.0, FloatRange::Linear { min: 0.0, max: 10.0 }).with_step_size(0.1),
            blend: FloatParam::new("Blend", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            bass: db_param("Bass", 0.0, -12.0, 12.0),
            mid: db_param("Mid", 0.0, -12.0, 12.0),
            treble: db_param("Treble", 0.0, -12.0, 12.0),
            amp_volume: db_param("Amp Volume", 0.0, -24.0, 12.0),

            oversampling: EnumParam::new("Oversampling", OversamplingChoice::X4),
        }
    }
}
