//! Écrans de l'application :
//! - **Simple** : la roue des styles + quelques gros potards + les effets en un clic ;
//! - **Avancé** : le pedalboard complet, chaque effet avec tous ses réglages ;
//! - **Audio** : fenêtre de choix des périphériques.

use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Color32, ComboBox, RichText, Stroke, Ui};
use or_dsp::chain::ChainSettings;
use or_dsp::fx::{FxKind, ParamSpec};
use or_dsp::oversampling::Factor;
use or_dsp::styles::STYLES;

use crate::engine::{self, Engine, EngineConfig, NamedDevice};
use crate::shared::Shared;
use crate::theme::{self, *};
use crate::widgets;

const SAMPLE_RATES: [u32; 3] = [44_100, 48_000, 96_000];
const BUFFER_SIZES: [Option<u32>; 6] = [None, Some(64), Some(128), Some(256), Some(512), Some(1024)];

/// Réglages globaux présentés comme des potards.
const INPUT_SPEC: ParamSpec = ParamSpec {
    id: "input",
    name: "Entrée",
    min: -24.0,
    max: 24.0,
    default: 0.0,
    unit: "dB",
    log: false,
    choices: &[],
};
const OUTPUT_SPEC: ParamSpec = ParamSpec { id: "output", name: "Volume", min: -36.0, max: 12.0, ..INPUT_SPEC };

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Simple,
    Advanced,
}

pub struct App {
    // Audio
    inputs: Vec<NamedDevice>,
    outputs: Vec<NamedDevice>,
    input_idx: Option<usize>,
    output_idx: Option<usize>,
    input_channel: usize,
    sample_rate: u32,
    buffer_size: Option<u32>,
    engine: Option<Engine>,
    status: Result<String, String>,
    show_audio: bool,

    // Son
    mode: Mode,
    style: Option<usize>,
    settings: ChainSettings,
    shared: Arc<Shared>,

    in_meter: f32,
    out_meter: f32,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let settings = STYLES[0].settings();
        let mut app = Self {
            inputs: Vec::new(),
            outputs: Vec::new(),
            input_idx: None,
            output_idx: None,
            input_channel: 0,
            sample_rate: 48_000,
            buffer_size: None,
            engine: None,
            status: Ok("arrêté".into()),
            show_audio: true,
            mode: Mode::Simple,
            style: Some(0),
            settings,
            shared: Arc::new(Shared::new(&settings)),
            in_meter: 0.0,
            out_meter: 0.0,
        };
        app.refresh_devices();
        // Développement : ouvrir directement une vue (`OPENRAGNAROCK_VIEW=simple|advanced`).
        match std::env::var("OPENRAGNAROCK_VIEW").as_deref() {
            Ok("simple") => app.show_audio = false,
            Ok("advanced") => {
                app.show_audio = false;
                app.mode = Mode::Advanced;
            }
            _ => {}
        }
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
            self.show_audio = true;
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
            Err(e) => {
                self.status = Err(format!("{e:#}"));
                self.show_audio = true;
            }
        }
    }

    fn stop(&mut self) {
        self.engine = None;
        self.status = Ok("arrêté".into());
    }

    fn apply_style(&mut self, idx: usize) {
        let mut s = STYLES[idx].settings();
        // On garde les réglages globaux de l'utilisateur.
        s.input_gain_db = self.settings.input_gain_db;
        s.output_gain_db = self.settings.output_gain_db;
        s.oversampling = self.settings.oversampling;
        self.settings = s;
        self.style = Some(idx);
    }

    /// Le style actif a-t-il été retouché ?
    fn style_modified(&self) -> bool {
        self.style.is_some_and(|i| STYLES[i].settings().fx != self.settings.fx)
    }

    // ===================================================================== en-tête

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("OpenRagnarock").heading().strong().color(ACCENT));
            ui.add_space(16.0);

            for (mode, label) in [(Mode::Simple, "Simple"), (Mode::Advanced, "Avancé")] {
                let selected = self.mode == mode;
                let btn = egui::Button::new(RichText::new(label).color(if selected { INK } else { TEXT }))
                    .fill(if selected { ACCENT } else { PANEL_HI })
                    .corner_radius(14.0);
                if ui.add(btn).clicked() {
                    self.mode = mode;
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new("Audio").corner_radius(14.0)).clicked() {
                    self.show_audio = !self.show_audio;
                }
                let running = self.engine.is_some();
                let (label, color) = if running { ("Arrêter", ERR) } else { ("Jouer", OK) };
                let btn = egui::Button::new(RichText::new(label).color(INK).strong()).fill(color).corner_radius(14.0);
                if ui.add(btn).clicked() {
                    if running { self.stop() } else { self.start() }
                }
                ui.add_space(8.0);
                widgets::meter(ui, "out", self.out_meter, 90.0);
                widgets::meter(ui, "in", self.in_meter, 90.0);
            });
        });
    }

    // ===================================================================== simple

    fn simple_view(&mut self, ui: &mut Ui) {
        let avail = ui.available_size();
        let wheel = (avail.y - 20.0).min(avail.x * 0.55).clamp(280.0, 560.0);

        ui.horizontal_top(|ui| {
            if let Some(i) = widgets::style_wheel(ui, STYLES, self.style, wheel) {
                self.apply_style(i);
            }
            ui.add_space(20.0);

            ui.vertical(|ui| {
                if let Some(i) = self.style {
                    let st = &STYLES[i];
                    ui.label(RichText::new(st.name).size(28.0).strong());
                    ui.label(RichText::new(st.description).color(DIM));
                    if self.style_modified() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("modifié").color(WARN).small());
                            if ui.small_button("rétablir").clicked() {
                                self.apply_style(i);
                            }
                        });
                    }
                }
                ui.add_space(16.0);

                // Les potards essentiels de l'ampli + volume général.
                let amp = FxKind::Amp;
                let color = Color32::from_rgb(
                    self.style.map_or(255, |i| STYLES[i].color[0]),
                    self.style.map_or(107, |i| STYLES[i].color[1]),
                    self.style.map_or(61, |i| STYLES[i].color[2]),
                );
                ui.horizontal_wrapped(|ui| {
                    for id in ["drive", "bass", "mid", "treble"] {
                        let idx = amp.param_index(id).unwrap_or(0);
                        let spec = &amp.params()[idx];
                        let value = &mut self.settings.fx_mut(amp).params[idx];
                        widgets::knob(ui, value, spec, color, 64.0);
                    }
                    widgets::knob(ui, &mut self.settings.output_gain_db, &OUTPUT_SPEC, color, 64.0);
                });

                ui.add_space(16.0);
                ui.label(RichText::new("Effets — clique pour activer/couper").small().color(DIM));
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for kind in FxKind::ALL {
                        let fx = self.settings.fx_mut(kind);
                        let c = fx_color(kind);
                        let text = RichText::new(kind.name()).color(if fx.enabled { INK } else { DIM });
                        let btn = egui::Button::new(text)
                            .fill(if fx.enabled { c } else { PANEL })
                            .stroke(Stroke::new(1.0, if fx.enabled { c } else { PANEL_HI }))
                            .corner_radius(12.0);
                        if ui.add(btn).on_hover_text(kind.description()).clicked() {
                            fx.enabled = !fx.enabled;
                        }
                    }
                });
                ui.add_space(8.0);
                if ui.link("Régler les effets en détail (mode Avancé) »").clicked() {
                    self.mode = Mode::Advanced;
                }
            });
        });
    }

    // ===================================================================== avancé

    fn advanced_view(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Chaîne").strong());
                ui.label(RichText::new("le signal traverse les pédales de gauche à droite, de haut en bas").small().color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Tout couper").clicked() {
                        self.settings.fx.iter_mut().for_each(|f| f.enabled = false);
                    }
                    let style_name = self.style.map_or("aucun", |i| STYLES[i].name);
                    ComboBox::from_id_salt("style_pick").selected_text(format!("Style : {style_name}")).show_ui(ui, |ui| {
                        for (i, st) in STYLES.iter().enumerate() {
                            if ui.selectable_label(self.style == Some(i), st.name).clicked() {
                                self.apply_style(i);
                            }
                        }
                    });
                });
            });
            ui.add_space(8.0);

            // Grille manuelle : autant de colonnes que la largeur le permet.
            let gap = 12.0;
            let columns = (((ui.available_width() + gap) / (CARD_WIDTH + 24.0 + gap)) as usize).max(1);
            let cards: Vec<Option<FxKind>> = std::iter::once(None).chain(FxKind::ALL.map(Some)).collect();
            for row in cards.chunks(columns) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for card in row {
                        match card {
                            None => self.global_card(ui),
                            Some(kind) => self.fx_card(ui, *kind),
                        }
                    }
                });
                ui.add_space(gap);
            }
        });
    }

    fn global_card(&mut self, ui: &mut Ui) {
        card(ui, ACCENT, true, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Entrée / Sortie").strong());
            });
            ui.horizontal_wrapped(|ui| {
                widgets::knob(ui, &mut self.settings.input_gain_db, &INPUT_SPEC, ACCENT, 48.0);
                widgets::knob(ui, &mut self.settings.output_gain_db, &OUTPUT_SPEC, ACCENT, 48.0);
            });
            ui.label(RichText::new("Qualité (oversampling)").small().color(DIM));
            ui.horizontal(|ui| {
                for (f, label) in [(Factor::X1, "1x"), (Factor::X2, "2x"), (Factor::X4, "4x")] {
                    ui.selectable_value(&mut self.settings.oversampling, f, label);
                }
            });
        });
    }

    fn fx_card(&mut self, ui: &mut Ui, kind: FxKind) {
        let color = fx_color(kind);
        let fx = self.settings.fx_mut(kind);
        let enabled = fx.enabled;
        card(ui, color, enabled, |ui| {
            ui.horizontal(|ui| {
                widgets::power_led(ui, &mut fx.enabled, color);
                ui.label(RichText::new(kind.name()).strong().color(if fx.enabled { TEXT } else { DIM }))
                    .on_hover_text(kind.description());
            });
            ui.add_enabled_ui(fx.enabled, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, spec) in kind.params().iter().enumerate() {
                        if spec.choices.is_empty() {
                            widgets::knob(ui, &mut fx.params[i], spec, color, 44.0);
                        }
                    }
                });
                for (i, spec) in kind.params().iter().enumerate() {
                    if !spec.choices.is_empty() {
                        widgets::choice(ui, &mut fx.params[i], spec, color);
                    }
                }
            });
        });
    }

    // ===================================================================== audio

    fn audio_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_audio;
        let mut restart = false;
        egui::Window::new("Réglages audio")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Grid::new("audio_grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                    ui.label("Entrée");
                    restart |= device_combo(ui, "in_dev", &self.inputs, &mut self.input_idx);
                    ui.end_row();

                    ui.label("Canal de la basse");
                    ui.horizontal(|ui| {
                        for (c, label) in ["Entrée 1 (G)", "Entrée 2 (D)"].iter().enumerate() {
                            restart |= ui.selectable_value(&mut self.input_channel, c, *label).changed();
                        }
                    });
                    ui.end_row();

                    ui.label("Sortie");
                    restart |= device_combo(ui, "out_dev", &self.outputs, &mut self.output_idx);
                    ui.end_row();

                    ui.label("Fréquence");
                    ui.horizontal(|ui| {
                        for r in SAMPLE_RATES {
                            restart |= ui.selectable_value(&mut self.sample_rate, r, format!("{} kHz", r as f32 / 1000.0)).changed();
                        }
                    });
                    ui.end_row();

                    ui.label("Buffer");
                    ui.horizontal(|ui| {
                        for b in BUFFER_SIZES {
                            let label = b.map_or("auto".to_string(), |n| n.to_string());
                            restart |= ui.selectable_value(&mut self.buffer_size, b, label).changed();
                        }
                    });
                    ui.end_row();
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if self.engine.is_none() {
                        let btn = egui::Button::new(RichText::new("Démarrer").color(INK).strong()).fill(OK);
                        if ui.add(btn).clicked() {
                            self.start();
                        }
                    } else if ui.add(egui::Button::new(RichText::new("Arrêter").color(INK)).fill(ERR)).clicked() {
                        self.stop();
                    }
                    if ui.button("Actualiser la liste").clicked() {
                        self.refresh_devices();
                    }
                });

                ui.add_space(6.0);
                match &self.status {
                    Ok(s) if self.engine.is_some() => {
                        ui.label(RichText::new(format!("En marche — {s}")).color(OK).small());
                    }
                    Ok(_) => {
                        ui.label(RichText::new("Arrêté").color(DIM).small());
                    }
                    Err(e) => {
                        ui.label(RichText::new(format!("Erreur : {e}")).color(ERR).small());
                    }
                }
                let underruns = self.shared.underruns.load(Relaxed);
                if self.engine.is_some() && underruns > 0 {
                    ui.label(RichText::new(format!("Attention : {underruns} décrochage(s), augmente le buffer")).color(WARN).small());
                }
                ui.label(
                    RichText::new("Astuce : branche ta basse sur l'entrée 1 et écoute au casque pour éviter le larsen.")
                        .small()
                        .color(DIM),
                );
            });
        self.show_audio = open;
        if restart && self.engine.is_some() {
            self.start();
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        BG.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Vu-mètres : crête depuis la dernière image, avec retombée douce.
        let decay = 0.85;
        self.in_meter = self.shared.in_peak.take().max(self.in_meter * decay);
        self.out_meter = self.shared.out_peak.take().max(self.out_meter * decay);
        ui.ctx().request_repaint_after(Duration::from_millis(33));

        egui::Panel::top("header")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(16, 10)))
            .show(ui, |ui| self.header(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(18.0))
            .show(ui, |ui| match self.mode {
                Mode::Simple => self.simple_view(ui),
                Mode::Advanced => self.advanced_view(ui),
            });

        let ctx = ui.ctx().clone();
        self.audio_window(&ctx);

        // Pousse les réglages vers le thread audio (quelques centaines d'écritures atomiques).
        self.shared.store(&self.settings);
    }
}

// ===================================================================== utilitaires

const CARD_WIDTH: f32 = 250.0;

/// Carte de pédale : cadre arrondi, liseré de la couleur de l'effet quand il est actif.
fn card(ui: &mut Ui, color: Color32, active: bool, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(if active { PANEL } else { Color32::from_rgb(0x17, 0x17, 0x21) })
        .stroke(Stroke::new(if active { 2.0 } else { 1.0 }, if active { color } else { PANEL_HI }))
        .corner_radius(14.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(CARD_WIDTH);
                ui.set_max_width(CARD_WIDTH);
                body(ui);
            });
        });
}

fn device_combo(ui: &mut Ui, id: &str, devices: &[NamedDevice], selected: &mut Option<usize>) -> bool {
    let current = selected.and_then(|i| devices.get(i)).map_or("<aucun>", |d| d.name.as_str()).to_string();
    let mut changed = false;
    ComboBox::from_id_salt(id).width(360.0).selected_text(current).show_ui(ui, |ui| {
        for (i, d) in devices.iter().enumerate() {
            changed |= ui.selectable_value(selected, Some(i), d.name.as_str()).changed();
        }
    });
    changed
}
