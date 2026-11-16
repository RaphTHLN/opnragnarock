//! Interface egui façon éditeur de code (thème sombre, police monospace, coloration
//! « syntaxique » : les blocs sont des fonctions, les réglages des variables).

use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    self, Color32, ComboBox, FontFamily, RichText, Sense, Slider, Stroke, TextStyle, Ui,
};
use or_dsp::chain::ChainSettings;
use or_dsp::oversampling::Factor;

use crate::engine::{self, Engine, EngineConfig, NamedDevice};
use crate::shared::Shared;

// Palette « éditeur sombre ».
const BG: Color32 = Color32::from_rgb(0x0d, 0x11, 0x17);
const PANEL: Color32 = Color32::from_rgb(0x16, 0x1b, 0x22);
const TEXT: Color32 = Color32::from_rgb(0xc9, 0xd1, 0xd9);
const COMMENT: Color32 = Color32::from_rgb(0x8b, 0x94, 0x9e);
const KEYWORD: Color32 = Color32::from_rgb(0xff, 0x7b, 0x72);
const FUNC: Color32 = Color32::from_rgb(0xd2, 0xa8, 0xff);
const VAR: Color32 = Color32::from_rgb(0x79, 0xc0, 0xff);
const OK: Color32 = Color32::from_rgb(0x3f, 0xb9, 0x50);
const WARN: Color32 = Color32::from_rgb(0xd2, 0x99, 0x22);
const ERR: Color32 = Color32::from_rgb(0xf8, 0x51, 0x49);

const SAMPLE_RATES: [u32; 3] = [44_100, 48_000, 96_000];
const BUFFER_SIZES: [Option<u32>; 6] = [None, Some(64), Some(128), Some(256), Some(512), Some(1024)];

pub struct App {
    inputs: Vec<NamedDevice>,
    outputs: Vec<NamedDevice>,
    input_idx: Option<usize>,
    output_idx: Option<usize>,
    input_channel: usize,
    sample_rate: u32,
    buffer_size: Option<u32>,

    settings: ChainSettings,
    shared: Arc<Shared>,
    engine: Option<Engine>,
    status: Result<String, String>,

    in_meter: f32,
    out_meter: f32,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);
        let settings = ChainSettings::default();
        let mut app = Self {
            inputs: Vec::new(),
            outputs: Vec::new(),
            input_idx: None,
            output_idx: None,
            input_channel: 0,
            sample_rate: 48_000,
            buffer_size: Some(128),
            settings,
            shared: Arc::new(Shared::new(&settings)),
            engine: None,
            status: Ok("arrêté".into()),
            in_meter: 0.0,
            out_meter: 0.0,
        };
        app.refresh_devices();
        app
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
            self.status = Err("choisis une entrée et une sortie".into());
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
                self.status = Ok(engine.description.clone());
                self.engine = Some(engine);
            }
            Err(e) => self.status = Err(format!("{e:#}")),
        }
    }

    fn stop(&mut self) {
        self.engine = None;
        self.status = Ok("arrêté".into());
    }

    // ------------------------------------------------------------------ audio { }

    fn audio_section(&mut self, ui: &mut Ui) {
        let mut restart = false;

        block(ui, "audio", None, |ui| {
            egui::Grid::new("audio_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                var(ui, "input");
                restart |= device_combo(ui, "in_dev", &self.inputs, &mut self.input_idx);
                ui.end_row();

                var(ui, "channel");
                ui.horizontal(|ui| {
                    for (c, label) in ["1 (L)", "2 (R)"].iter().enumerate() {
                        restart |= ui.selectable_value(&mut self.input_channel, c, *label).changed();
                    }
                    ui.label(RichText::new("// entrée où est branchée la basse").color(COMMENT));
                });
                ui.end_row();

                var(ui, "output");
                restart |= device_combo(ui, "out_dev", &self.outputs, &mut self.output_idx);
                ui.end_row();

                var(ui, "sample_rate");
                ui.horizontal(|ui| {
                    for r in SAMPLE_RATES {
                        restart |= ui.selectable_value(&mut self.sample_rate, r, format!("{r}")).changed();
                    }
                });
                ui.end_row();

                var(ui, "buffer");
                ui.horizontal(|ui| {
                    for b in BUFFER_SIZES {
                        let label = b.map_or("auto".to_string(), |n| n.to_string());
                        restart |= ui.selectable_value(&mut self.buffer_size, b, label).changed();
                    }
                });
                ui.end_row();
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if self.engine.is_none() {
                    if ui.button(RichText::new("start()").color(OK)).clicked() {
                        self.start();
                    }
                } else if ui.button(RichText::new("stop()").color(KEYWORD)).clicked() {
                    self.stop();
                }
                if ui.button(RichText::new("refresh_devices()").color(FUNC)).clicked() {
                    self.refresh_devices();
                }
            });

            ui.add_space(4.0);
            match &self.status {
                Ok(s) if self.engine.is_some() => {
                    ui.label(RichText::new(format!("// ● running: {s}")).color(OK));
                }
                Ok(s) => {
                    ui.label(RichText::new(format!("// ○ {s}")).color(COMMENT));
                }
                Err(e) => {
                    ui.label(RichText::new(format!("// ✖ error: {e}")).color(ERR));
                }
            }
            let underruns = self.shared.underruns.load(Relaxed);
            if self.engine.is_some() && underruns > 0 {
                ui.label(
                    RichText::new(format!("// ⚠ {underruns} décrochage(s) : augmente le buffer si ça craque")).color(WARN),
                );
            }

            ui.add_space(4.0);
            meter(ui, "in ", self.in_meter);
            meter(ui, "out", self.out_meter);
        });

        if restart && self.engine.is_some() {
            self.start();
        }
    }

    // ------------------------------------------------------------------ chaîne

    fn chain_section(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;

        ui.label(
            RichText::new("let chain = input() -> gate() -> fenrir() -> output();").color(TEXT),
        );
        ui.add_space(6.0);

        block(ui, "input", None, |ui| {
            param(ui, "gain", &mut s.input_gain_db, -24.0..=24.0, " dB");
        });

        block(ui, "gate", Some(&mut s.gate_enabled), |ui| {
            param(ui, "threshold", &mut s.gate_threshold_db, -96.0..=0.0, " dB");
        });

        block(ui, "fenrir", Some(&mut s.amp_enabled), |ui| {
            ui.label(RichText::new("// ampli basse : drive + blend clair/saturé + EQ 3 bandes").color(COMMENT));
            param(ui, "drive", &mut s.amp.drive, 0.0..=10.0, "");
            let mut blend_pct = s.amp.blend * 100.0;
            if param(ui, "blend", &mut blend_pct, 0.0..=100.0, " %") {
                s.amp.blend = blend_pct / 100.0;
            }
            param(ui, "bass", &mut s.amp.bass_db, -12.0..=12.0, " dB");
            param(ui, "mid", &mut s.amp.mid_db, -12.0..=12.0, " dB");
            param(ui, "treble", &mut s.amp.treble_db, -12.0..=12.0, " dB");
            param(ui, "volume", &mut s.amp.volume_db, -24.0..=12.0, " dB");
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:<12}", "oversampling")).color(VAR));
                ui.label("=");
                for (f, label) in [(Factor::X1, "1x"), (Factor::X2, "2x"), (Factor::X4, "4x")] {
                    ui.selectable_value(&mut s.oversampling, f, label);
                }
            });
        });

        block(ui, "output", None, |ui| {
            param(ui, "gain", &mut s.output_gain_db, -36.0..=12.0, " dB");
        });

        ui.add_space(4.0);
        if ui.button(RichText::new("reset_defaults()").color(FUNC)).clicked() {
            *s = ChainSettings::default();
        }

        // Pousse les réglages vers le thread audio (quelques écritures atomiques).
        self.shared.store(&self.settings);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Vu-mètres : on prend la crête depuis la dernière image, avec une retombée douce.
        let decay = 0.85;
        self.in_meter = self.shared.in_peak.take().max(self.in_meter * decay);
        self.out_meter = self.shared.out_peak.take().max(self.out_meter * decay);
        ui.ctx().request_repaint_after(Duration::from_millis(33));

        egui::Panel::top("header").frame(egui::Frame::new().fill(PANEL).inner_margin(10.0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("// openragnarock").color(OK).strong());
                ui.label(RichText::new(format!("v{} — fenrir bass amp", env!("CARGO_PKG_VERSION"))).color(COMMENT));
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(14.0)).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.audio_section(ui);
                ui.add_space(10.0);
                self.chain_section(ui);
            });
        });
    }
}

// ---------------------------------------------------------------------- widgets

fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(0x01, 0x04, 0x09);
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = Color32::from_rgb(0x23, 0x86, 0x36);
    visuals.selection.stroke = Stroke::new(1.0, OK);
    visuals.widgets.inactive.weak_bg_fill = PANEL;
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x21, 0x26, 0x2d);
    visuals.slider_trailing_fill = true;
    ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
    ctx.set_visuals_of(egui::Theme::Light, visuals);

    ctx.all_styles_mut(|style| {
        for (text_style, font) in style.text_styles.iter_mut() {
            font.family = FontFamily::Monospace;
            font.size = match text_style {
                TextStyle::Heading => 18.0,
                TextStyle::Small => 11.0,
                _ => 14.0,
            };
        }
        style.spacing.slider_width = 280.0;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    });
}

/// Un bloc `nom(enabled) { ... }` façon code.
fn block(ui: &mut Ui, name: &str, enabled: Option<&mut bool>, body: impl FnOnce(&mut Ui)) {
    let active = enabled.as_ref().map_or(true, |e| **e);
    ui.horizontal(|ui| {
        ui.label(RichText::new("fn").color(KEYWORD));
        ui.label(RichText::new(name).color(FUNC).strong());
        if let Some(e) = enabled {
            ui.checkbox(e, RichText::new("enabled").color(VAR));
        }
        ui.label("{");
    });
    ui.indent(name, |ui| {
        ui.add_enabled_ui(active, body);
    });
    ui.label("}");
    ui.add_space(4.0);
}

/// Étiquette de variable alignée.
fn var(ui: &mut Ui, name: &str) {
    ui.label(RichText::new(name).color(VAR));
}

/// Une ligne `nom = [slider]`. Renvoie `true` si la valeur a changé.
fn param(ui: &mut Ui, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{name:<12}")).color(VAR));
        ui.label("=");
        ui.add(Slider::new(value, range).suffix(suffix).fixed_decimals(1)).changed()
    })
    .inner
}

fn device_combo(ui: &mut Ui, id: &str, devices: &[NamedDevice], selected: &mut Option<usize>) -> bool {
    let current = selected.and_then(|i| devices.get(i)).map_or("<aucun>", |d| d.name.as_str()).to_string();
    let mut changed = false;
    ComboBox::from_id_salt(id).width(420.0).selected_text(current).show_ui(ui, |ui| {
        for (i, d) in devices.iter().enumerate() {
            changed |= ui.selectable_value(selected, Some(i), d.name.as_str()).changed();
        }
    });
    changed
}

/// Vu-mètre horizontal en dBFS (-60 … 0 dB).
fn meter(ui: &mut Ui, label: &str, peak: f32) {
    let db = or_dsp::gain_to_db(peak);
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(VAR));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(300.0, 12.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, Color32::from_rgb(0x21, 0x26, 0x2d));
        let frac = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
        let color = if db > -1.0 { ERR } else if db > -12.0 { WARN } else { OK };
        let mut fill = rect;
        fill.set_width(rect.width() * frac);
        painter.rect_filled(fill, 2.0, color);
        let txt = if db <= -119.0 { "-inf dB".to_string() } else { format!("{db:6.1} dB") };
        ui.label(RichText::new(txt).color(COMMENT));
    });
}
