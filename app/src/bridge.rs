//! Le « contrôleur » : reçoit les messages JSON de l'interface web, pilote le moteur
//! audio et renvoie l'état à afficher.
//!
//! Messages JS → Rust : `window.ipc.postMessage(JSON.stringify({type: "...", ...}))`.
//! Messages Rust → JS : `OR.receive({type: "state" | "meters", ...})`.

use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, Instant};

use or_dsp::chain::ChainSettings;
use or_dsp::fx::FxKind;
use or_dsp::styles::{Instrument, Style, STYLES};
use or_dsp::{spectrum, tuner};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::engine::{self, Engine, EngineConfig, NamedDevice};
use crate::shared::Shared;
use crate::state::{self, Persisted};

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Msg {
    Ready,
    SetParam { fx: String, param: String, value: f32 },
    SetEnabled { fx: String, enabled: bool },
    SetGlobal { key: String, value: f32 },
    SetStyle { id: String },
    AudioConfig { input: Option<usize>, output: Option<usize>, channel: usize, sample_rate: u32, buffer: Option<u32> },
    Start,
    Stop,
    RefreshDevices,
    Metronome { on: bool, bpm: f32, volume: f32 },
    SetSkin { id: String },
    SetInstrument { id: String },
    Visualizer { on: bool },
}

/// Données du visualiseur : spectre et forme d'onde du son de sortie.
#[derive(Default)]
struct VizState {
    on: bool,
    buf: Vec<f32>,
    analyzer: Option<(u32, spectrum::Analyzer)>,
    bands: Vec<f32>,
}

const VIZ_FFT: usize = 2048;
const VIZ_BANDS: usize = 64;
const VIZ_WAVE: usize = 160;

/// Arrondi à 3 décimales : allège le JSON envoyé 30 fois par seconde.
fn r3(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}

impl VizState {
    fn payload(&mut self, engine: &mut Engine) -> Value {
        while let Ok(s) = engine.viz_feed.pop() {
            self.buf.push(s);
        }
        if self.buf.len() > VIZ_FFT {
            self.buf.drain(..self.buf.len() - VIZ_FFT);
        }
        let rate = engine.sample_rate;
        if self.analyzer.as_ref().is_none_or(|(r, _)| *r != rate) {
            self.analyzer = Some((rate, spectrum::Analyzer::new(VIZ_FFT, rate as f32, VIZ_BANDS, 30.0, 16_000.0)));
        }
        let (_, analyzer) = self.analyzer.as_mut().expect("créé juste au-dessus");
        analyzer.bands(&self.buf, &mut self.bands);

        // Forme d'onde : les ~20 dernières ms, sous-échantillonnées.
        let tail = &self.buf[self.buf.len().saturating_sub(1024)..];
        let step = (tail.len() / VIZ_WAVE).max(1);
        let wave: Vec<f32> = tail.iter().step_by(step).take(VIZ_WAVE).map(|&s| r3(s)).collect();
        json!({ "bands": self.bands.iter().map(|&b| r3(b)).collect::<Vec<_>>(), "wave": wave })
    }
}

/// Détection de hauteur pour l'accordeur, alimentée par le moteur.
#[derive(Default)]
struct TunerState {
    /// Signal sous-échantillonné (~12 kHz), fenêtre glissante.
    buf: Vec<f32>,
    acc: f32,
    acc_n: usize,
    last: Option<(tuner::Note, f32)>,
    last_seen: Option<Instant>,
}

const TUNER_LEN: usize = 1024;

impl TunerState {
    fn feed(&mut self, engine: &mut Engine) {
        let decim = ((engine.sample_rate as f32 / 12_000.0).round() as usize).max(1);
        while let Ok(s) = engine.tuner_feed.pop() {
            self.acc += s;
            self.acc_n += 1;
            if self.acc_n == decim {
                self.buf.push(self.acc / decim as f32);
                self.acc = 0.0;
                self.acc_n = 0;
            }
        }
        if self.buf.len() > TUNER_LEN {
            self.buf.drain(..self.buf.len() - TUNER_LEN);
        }
        if self.buf.len() == TUNER_LEN {
            let rate = engine.sample_rate as f32 / decim as f32;
            if let Some(p) = tuner::detect(&self.buf, rate, 28.0, 1_000.0).filter(|p| p.clarity > 0.75) {
                self.last = Some((tuner::note_of(p.hz), p.hz));
                self.last_seen = Some(Instant::now());
            }
        }
        // On garde l'affichage un court instant après la fin de la note.
        if self.last_seen.is_some_and(|t| t.elapsed() > Duration::from_millis(600)) {
            self.last = None;
        }
    }
}

pub struct Controller {
    inputs: Vec<NamedDevice>,
    outputs: Vec<NamedDevice>,
    input_idx: Option<usize>,
    output_idx: Option<usize>,
    input_channel: usize,
    sample_rate: u32,
    buffer_size: Option<u32>,
    engine: Option<Engine>,
    error: Option<String>,

    settings: ChainSettings,
    style: Option<String>,
    shared: Arc<Shared>,
    tuner: TunerState,
    ui_ready: bool,
    dirty_since: Option<Instant>,
    skin: String,
    viz: VizState,
    instrument: Instrument,
}

impl Controller {
    /// Applique un style (en gardant les gains d'entrée/sortie et la qualité choisis).
    fn apply_style(&mut self, style: &Style) {
        let mut s = style.settings();
        s.input_gain_db = self.settings.input_gain_db;
        s.output_gain_db = self.settings.output_gain_db;
        s.oversampling = self.settings.oversampling;
        self.settings = s;
        self.style = Some(style.id.to_string());
        self.instrument = style.instrument;
    }

    pub fn new() -> Self {
        let saved = Persisted::load();
        let style = saved.style.clone().filter(|id| STYLES.iter().any(|s| s.id == id));
        let settings = match (&saved.settings, &style) {
            (Some(v), _) => state::settings_from_json(v),
            (None, Some(id)) => STYLES.iter().find(|s| s.id == id).map(|s| s.settings()).unwrap_or_default(),
            (None, None) => STYLES[0].settings(),
        };
        let shared = Arc::new(Shared::new(&settings));
        shared.metro_bpm.set(saved.metro_bpm);
        shared.metro_volume.set(saved.metro_volume);

        let mut ctl = Self {
            inputs: Vec::new(),
            outputs: Vec::new(),
            input_idx: None,
            output_idx: None,
            input_channel: saved.input_channel,
            sample_rate: saved.sample_rate,
            buffer_size: saved.buffer_size,
            engine: None,
            error: None,
            settings,
            style,
            shared,
            tuner: TunerState::default(),
            ui_ready: false,
            dirty_since: None,
            skin: saved.skin.clone(),
            viz: VizState::default(),
            // L'instrument suit le style sauvegardé (à défaut, le choix enregistré).
            instrument: STYLES
                .iter()
                .find(|s| Some(s.id) == saved.style.as_deref())
                .map(|s| s.instrument)
                .or_else(|| Instrument::from_id(&saved.instrument))
                .unwrap_or(Instrument::Bass),
        };
        ctl.refresh_devices();
        // Restaure les périphériques choisis la dernière fois.
        if let Some(name) = &saved.input_device {
            ctl.input_idx = ctl.inputs.iter().position(|d| &d.name == name).or(ctl.input_idx);
        }
        if let Some(name) = &saved.output_device {
            ctl.output_idx = ctl.outputs.iter().position(|d| &d.name == name).or(ctl.output_idx);
        }
        if saved.autostart {
            ctl.start();
        }
        ctl
    }

    fn refresh_devices(&mut self) {
        let keep_in = self.input_idx.and_then(|i| self.inputs.get(i)).map(|d| d.name.clone());
        let keep_out = self.output_idx.and_then(|i| self.outputs.get(i)).map(|d| d.name.clone());
        let (inputs, outputs) = engine::list_devices();
        let (def_in, def_out) = engine::default_indices(&inputs, &outputs);
        self.input_idx = keep_in.and_then(|n| inputs.iter().position(|d| d.name == n)).or(def_in);
        self.output_idx = keep_out.and_then(|n| outputs.iter().position(|d| d.name == n)).or(def_out);
        self.inputs = inputs;
        self.outputs = outputs;
    }

    fn start(&mut self) {
        self.engine = None; // ferme les anciens flux d'abord
        let (Some(i), Some(o)) = (self.input_idx, self.output_idx) else {
            self.error = Some("Choisis une entrée et une sortie.".into());
            return;
        };
        let cfg = EngineConfig {
            input_channel: self.input_channel,
            sample_rate: self.sample_rate,
            buffer_size: self.buffer_size,
        };
        self.shared.underruns.store(0, Relaxed);
        match Engine::start(&self.inputs[i], &self.outputs[o], &cfg, self.shared.clone()) {
            Ok(engine) => {
                self.engine = Some(engine);
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{e:#}")),
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty_since.get_or_insert_with(Instant::now);
    }

    /// Traite un message de l'interface ; renvoie les scripts à exécuter en retour.
    pub fn handle(&mut self, raw: &str) -> Vec<String> {
        let msg: Msg = match serde_json::from_str(raw) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("message UI invalide ({e}) : {raw}");
                return Vec::new();
            }
        };
        let mut send_state = false;
        match msg {
            Msg::Ready => {
                self.ui_ready = true;
                send_state = true;
            }
            Msg::SetParam { fx, param, value } => {
                if let Some(kind) = FxKind::ALL.iter().find(|k| k.id() == fx) {
                    if kind.param_index(&param).is_some() {
                        self.settings.set(*kind, &param, value);
                    }
                }
            }
            Msg::SetEnabled { fx, enabled } => {
                if let Some(kind) = FxKind::ALL.iter().find(|k| k.id() == fx) {
                    self.settings.fx_mut(*kind).enabled = enabled;
                }
            }
            Msg::SetGlobal { key, value } => match key.as_str() {
                "input_gain_db" => self.settings.input_gain_db = value.clamp(-24.0, 24.0),
                "output_gain_db" => self.settings.output_gain_db = value.clamp(-36.0, 12.0),
                "oversampling" => self.settings.oversampling = state::factor(value as u32),
                _ => eprintln!("réglage global inconnu : {key}"),
            },
            Msg::SetStyle { id } => {
                if let Some(style) = STYLES.iter().find(|s| s.id == id) {
                    self.apply_style(style);
                    send_state = true;
                }
            }
            Msg::SetInstrument { id } => {
                if let Some(instrument) = Instrument::from_id(&id) {
                    if instrument != self.instrument {
                        self.apply_style(instrument.default_style());
                    }
                    send_state = true;
                }
            }
            Msg::AudioConfig { input, output, channel, sample_rate, buffer } => {
                self.input_idx = input.filter(|&i| i < self.inputs.len());
                self.output_idx = output.filter(|&i| i < self.outputs.len());
                self.input_channel = channel.min(1);
                self.sample_rate = sample_rate;
                self.buffer_size = buffer;
                if self.engine.is_some() {
                    self.start();
                }
                send_state = true;
            }
            Msg::Start => {
                self.start();
                send_state = true;
            }
            Msg::Stop => {
                self.engine = None;
                send_state = true;
            }
            Msg::RefreshDevices => {
                self.refresh_devices();
                send_state = true;
            }
            Msg::Metronome { on, bpm, volume } => {
                self.shared.metro_on.store(on, Relaxed);
                self.shared.metro_bpm.set(bpm.clamp(30.0, 300.0));
                self.shared.metro_volume.set(volume.clamp(0.0, 1.0));
            }
            Msg::Visualizer { on } => {
                self.viz.on = on;
                self.viz.buf.clear();
                return Vec::new(); // rien à sauvegarder
            }
            Msg::SetSkin { id } => {
                // L'identifiant n'est utilisé que comme attribut CSS : on le filtre.
                if !id.is_empty() && id.len() < 32 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                    self.skin = id;
                }
            }
        }
        self.shared.store(&self.settings);
        self.mark_dirty();
        if send_state {
            vec![self.state_script()]
        } else {
            Vec::new()
        }
    }

    fn state_script(&self) -> String {
        let names = |l: &[NamedDevice]| l.iter().map(|d| d.name.clone()).collect::<Vec<_>>();
        let input_channels =
            self.input_idx.and_then(|i| self.inputs.get(i)).map(|d| engine::max_input_channels(&d.device));
        let payload = json!({
            "type": "state",
            "catalog": state::catalog(),
            "settings": state::settings_to_json(&self.settings),
            "style": self.style,
            "skin": self.skin,
            "instrument": self.instrument.id(),
            "audio": {
                "inputs": names(&self.inputs),
                "outputs": names(&self.outputs),
                "input": self.input_idx,
                "output": self.output_idx,
                "channel": self.input_channel,
                // 1 = carte mono : l'interface désactive alors « Entrée 2 ».
                "input_channels": input_channels,
                "sample_rate": self.sample_rate,
                "buffer": self.buffer_size,
                "running": self.engine.is_some(),
                "status": self.engine.as_ref().map(|e| e.description.clone()),
                "error": self.error,
            },
            "metronome": {
                "on": self.shared.metro_on.load(Relaxed),
                "bpm": self.shared.metro_bpm.get(),
                "volume": self.shared.metro_volume.get(),
                "beats": self.shared.metro_beats.load(Relaxed),
            },
        });
        format!("window.OR && OR.receive({payload})")
    }

    /// Appelé ~30 fois par seconde : vu-mètres, accordeur, métronome, sauvegarde.
    pub fn tick(&mut self) -> Option<String> {
        if self.dirty_since.is_some_and(|t| t.elapsed() > Duration::from_secs(1)) {
            self.save();
        }
        if !self.ui_ready {
            return None;
        }
        if let Some(engine) = self.engine.as_mut() {
            self.tuner.feed(engine);
        } else {
            self.tuner.last = None;
        }
        let viz = match (self.viz.on, self.engine.as_mut()) {
            (true, Some(engine)) => self.viz.payload(engine),
            _ => Value::Null,
        };
        let tuner: Value = match self.tuner.last {
            Some((n, hz)) => json!({ "note": n.name, "octave": n.octave, "cents": n.cents, "hz": hz }),
            None => Value::Null,
        };
        let payload = json!({
            "type": "meters",
            "in": self.shared.in_peak.take(),
            "out": self.shared.out_peak.take(),
            "tuner": tuner,
            "beat": self.shared.metro_beat.load(Relaxed),
            "tick": self.shared.metro_tick.load(Relaxed),
            "underruns": self.shared.underruns.load(Relaxed),
            "viz": viz,
        });
        Some(format!("window.OR && OR.receive({payload})"))
    }

    pub fn save(&mut self) {
        self.dirty_since = None;
        let name = |l: &[NamedDevice], i: Option<usize>| i.and_then(|i| l.get(i)).map(|d| d.name.clone());
        Persisted {
            input_device: name(&self.inputs, self.input_idx),
            output_device: name(&self.outputs, self.output_idx),
            input_channel: self.input_channel,
            sample_rate: self.sample_rate,
            buffer_size: self.buffer_size,
            autostart: self.engine.is_some(),
            style: self.style.clone(),
            settings: Some(state::settings_to_json(&self.settings)),
            metro_bpm: self.shared.metro_bpm.get(),
            metro_volume: self.shared.metro_volume.get(),
            skin: self.skin.clone(),
            instrument: self.instrument.id().to_string(),
        }
        .save();
    }

    /// État initial complet, pour prévisualiser l'interface dans un navigateur.
    pub fn mock_state_js(&self) -> String {
        self.state_script().replacen("window.OR && OR.receive(", "window.OR_MOCK_STATE = (", 1)
    }
}
