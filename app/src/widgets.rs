//! Widgets dessinés à la main : potard rotatif, roue des styles, vu-mètre, interrupteur.

use std::f32::consts::{PI, TAU};

use eframe::egui::{
    self, Align2, Color32, FontId, Mesh, Pos2, Response, Sense, Shape, Stroke, Ui, Vec2,
};
use or_dsp::fx::ParamSpec;
use or_dsp::styles::Style;

use crate::theme::*;

/// Potard rotatif. Glisser verticalement (Maj = réglage fin), double-clic = valeur
/// par défaut. Renvoie une réponse marquée `changed()` si la valeur a bougé.
pub fn knob(ui: &mut Ui, value: &mut f32, spec: &ParamSpec, color: Color32, diameter: f32) -> Response {
    let size = egui::vec2(diameter.max(64.0) + 8.0, diameter + 40.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click_and_drag());

    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let delta = -resp.drag_delta().y / if fine { 800.0 } else { 160.0 };
        let new = spec.denormalize(spec.normalize(*value) + delta);
        if new != *value {
            *value = new;
            resp.mark_changed();
        }
    }
    if resp.double_clicked() {
        *value = spec.default;
        resp.mark_changed();
    }

    let painter = ui.painter_at(rect.expand(2.0));
    let r = diameter * 0.5;
    let center = egui::pos2(rect.center().x, rect.top() + r + 2.0);
    let hovered = resp.hovered() || resp.dragged();

    // Corps du potard.
    painter.circle_filled(center, r, if hovered { PANEL_HI } else { PANEL });
    // Piste : 270° de 135° (bas gauche) à 405° (bas droite).
    let start = 0.75 * PI;
    let sweep = 1.5 * PI;
    let n = spec.normalize(*value);
    painter.add(Shape::line(arc(center, r - 4.0, start, start + sweep), Stroke::new(4.0, TRACK)));
    if n > 0.001 {
        painter.add(Shape::line(arc(center, r - 4.0, start, start + sweep * n), Stroke::new(4.0, color)));
    }
    // Aiguille.
    let a = start + sweep * n;
    let dir = egui::vec2(a.cos(), a.sin());
    painter.line_segment([center + dir * (r * 0.25), center + dir * (r - 9.0)], Stroke::new(2.5, TEXT));

    // Valeur et nom.
    let value_color = if hovered { TEXT } else { DIM };
    painter.text(
        egui::pos2(center.x, center.y + r + 3.0),
        Align2::CENTER_TOP,
        spec.format(*value),
        FontId::proportional(12.0),
        value_color,
    );
    painter.text(
        egui::pos2(center.x, center.y + r + 19.0),
        Align2::CENTER_TOP,
        spec.name,
        FontId::proportional(13.0),
        TEXT,
    );

    resp.on_hover_text("Glisser pour régler - Maj = fin - Double-clic = défaut")
}

fn arc(center: Pos2, radius: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let steps = ((a1 - a0).abs() / TAU * 64.0).ceil().max(2.0) as usize;
    (0..=steps)
        .map(|k| {
            let t = a0 + (a1 - a0) * k as f32 / steps as f32;
            center + egui::vec2(t.cos(), t.sin()) * radius
        })
        .collect()
}

/// Sélecteur à boutons pour les réglages à choix.
pub fn choice(ui: &mut Ui, value: &mut f32, spec: &ParamSpec, color: Color32) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(spec.name).small().color(DIM));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);
            for (i, label) in spec.choices.iter().enumerate() {
                let selected = value.round() as usize == i;
                let text = egui::RichText::new(*label).color(if selected { INK } else { TEXT });
                let btn = egui::Button::new(text)
                    .fill(if selected { color } else { PANEL_HI })
                    .corner_radius(10.0);
                if ui.add(btn).clicked() && !selected {
                    *value = i as f32;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// Interrupteur rond façon LED de pédale. Renvoie `true` si on a cliqué.
pub fn power_led(ui: &mut Ui, on: &mut bool, color: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
    let c = rect.center();
    let painter = ui.painter();
    if *on {
        painter.circle_filled(c, 10.0, color.gamma_multiply(0.35));
        painter.circle_filled(c, 6.5, color);
    } else {
        painter.circle_stroke(c, 7.0, Stroke::new(2.0, DIM));
    }
    if resp.clicked() {
        *on = !*on;
    }
    resp.on_hover_text(if *on { "Désactiver" } else { "Activer" }).clicked()
}

/// La roue des styles. Renvoie l'index du style cliqué.
pub fn style_wheel(ui: &mut Ui, styles: &[Style], selected: Option<usize>, diameter: f32) -> Option<usize> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let painter = ui.painter_at(rect.expand(12.0));
    let center = rect.center();
    let r_out = diameter * 0.5 - 10.0;
    let r_in = r_out * 0.40;
    let n = styles.len();
    let seg = TAU / n as f32;
    let gap = 0.012;

    // Quel segment est sous la souris ?
    let index_at = |p: Pos2| -> Option<usize> {
        let v = p - center;
        let d = v.length();
        if d < r_in || d > r_out + 12.0 {
            return None;
        }
        let a = (v.y.atan2(v.x) + PI / 2.0 + seg / 2.0).rem_euclid(TAU);
        Some(((a / seg) as usize).min(n - 1))
    };
    let hovered = resp.hover_pos().and_then(index_at);

    for (i, style) in styles.iter().enumerate() {
        let base = Color32::from_rgb(style.color[0], style.color[1], style.color[2]);
        let is_sel = selected == Some(i);
        let is_hov = hovered == Some(i);
        let (outer, color) = match (is_sel, is_hov, selected.is_some()) {
            (true, _, _) => (r_out + 8.0, base),
            (false, true, _) => (r_out + 4.0, base),
            (false, false, true) => (r_out, base.gamma_multiply(0.45)),
            (false, false, false) => (r_out, base.gamma_multiply(0.8)),
        };
        // Le premier style est centré en haut.
        let a0 = -PI / 2.0 - seg / 2.0 + i as f32 * seg + gap;
        let a1 = a0 + seg - 2.0 * gap;
        painter.add(annular_sector(center, r_in, outer, a0, a1, color));

        // Étiquette au milieu du segment.
        let mid = (a0 + a1) * 0.5;
        let pos = center + egui::vec2(mid.cos(), mid.sin()) * ((r_in + outer) * 0.5);
        let label = style.name.replacen(' ', "\n", 1);
        painter.text(pos, Align2::CENTER_CENTER, label, FontId::proportional(13.0), INK);
    }

    // Moyeu central.
    painter.circle_filled(center, r_in - 6.0, PANEL);
    painter.circle_stroke(center, r_in - 6.0, Stroke::new(2.0, PANEL_HI));
    let (title, sub) = match selected.or(hovered) {
        Some(i) => (styles[i].name, if selected == Some(i) { "style actif" } else { "cliquer pour choisir" }),
        None => ("Choisis", "un style"),
    };
    painter.text(center - egui::vec2(0.0, 8.0), Align2::CENTER_CENTER, title, FontId::proportional(19.0), TEXT);
    painter.text(center + egui::vec2(0.0, 14.0), Align2::CENTER_CENTER, sub, FontId::proportional(12.0), DIM);

    if resp.clicked() {
        resp.interact_pointer_pos().and_then(index_at)
    } else {
        None
    }
}

/// Couronne angulaire remplie (les segments ne sont pas convexes : on les construit en
/// triangles).
fn annular_sector(center: Pos2, r_in: f32, r_out: f32, a0: f32, a1: f32, color: Color32) -> Shape {
    let steps = 24;
    let mut mesh = Mesh::default();
    for k in 0..=steps {
        let t = a0 + (a1 - a0) * k as f32 / steps as f32;
        let dir = egui::vec2(t.cos(), t.sin());
        mesh.colored_vertex(center + dir * r_in, color);
        mesh.colored_vertex(center + dir * r_out, color);
    }
    for k in 0..steps as u32 {
        let i = 2 * k;
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 3, i + 2);
    }
    Shape::mesh(mesh)
}

/// Vu-mètre horizontal en dBFS (-60 … 0 dB).
pub fn meter(ui: &mut Ui, label: &str, peak: f32, width: f32) {
    let db = or_dsp::gain_to_db(peak);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).small().color(DIM));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 8.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, TRACK);
        let frac = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
        let color = if db > -1.0 { ERR } else if db > -12.0 { WARN } else { OK };
        let mut fill = rect;
        fill.set_width(rect.width() * frac);
        painter.rect_filled(fill, 4.0, color);
    });
}
