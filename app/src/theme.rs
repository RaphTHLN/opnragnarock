//! Couleurs et style global de l'interface.

use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, TextStyle};
use or_dsp::fx::FxKind;

pub const BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x1a);
pub const PANEL: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x28);
pub const PANEL_HI: Color32 = Color32::from_rgb(0x27, 0x27, 0x38);
pub const TRACK: Color32 = Color32::from_rgb(0x33, 0x33, 0x48);
pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xec, 0xf2);
pub const DIM: Color32 = Color32::from_rgb(0x8c, 0x8c, 0xa4);
pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0x6b, 0x3d);
pub const OK: Color32 = Color32::from_rgb(0x4c, 0xd9, 0x64);
pub const WARN: Color32 = Color32::from_rgb(0xff, 0xc1, 0x07);
pub const ERR: Color32 = Color32::from_rgb(0xff, 0x52, 0x52);
pub const INK: Color32 = Color32::from_rgb(0x14, 0x14, 0x1c);

/// Une couleur par effet, pour les reconnaître d'un coup d'œil.
pub fn fx_color(kind: FxKind) -> Color32 {
    const PALETTE: [Color32; 17] = [
        Color32::from_rgb(0x78, 0x90, 0x9c), // gate
        Color32::from_rgb(0x42, 0xa5, 0xf5), // comp
        Color32::from_rgb(0x5c, 0x6b, 0xc0), // octave
        Color32::from_rgb(0x26, 0xc6, 0xda), // auto-wah
        Color32::from_rgb(0xab, 0x47, 0xbc), // pitch
        Color32::from_rgb(0xba, 0x68, 0xc8), // detune
        Color32::from_rgb(0xff, 0x70, 0x43), // drive
        Color32::from_rgb(0xff, 0x6b, 0x3d), // ampli
        Color32::from_rgb(0x8d, 0x6e, 0x63), // baffle
        Color32::from_rgb(0x9c, 0xcc, 0x65), // eq
        Color32::from_rgb(0xec, 0x40, 0x7a), // bitcrusher
        Color32::from_rgb(0x4d, 0xd0, 0xe1), // chorus
        Color32::from_rgb(0x29, 0xb6, 0xf6), // flanger
        Color32::from_rgb(0x66, 0xbb, 0x6a), // phaser
        Color32::from_rgb(0xff, 0xca, 0x28), // trémolo
        Color32::from_rgb(0x7e, 0x57, 0xc2), // delay
        Color32::from_rgb(0x5e, 0x92, 0xf3), // reverb
    ];
    PALETTE[kind.index() % PALETTE.len()]
}

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0, PANEL_HI);
    v.extreme_bg_color = Color32::from_rgb(0x0c, 0x0c, 0x12);
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, INK);
    v.widgets.inactive.weak_bg_fill = PANEL_HI;
    v.widgets.inactive.bg_fill = PANEL_HI;
    v.widgets.hovered.weak_bg_fill = TRACK;
    v.widgets.active.weak_bg_fill = ACCENT;
    v.slider_trailing_fill = true;
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);

    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::new(22.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.slider_width = 220.0;
    });
}
