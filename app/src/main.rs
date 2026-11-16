//! OpenRagnarock — application autonome.
//!
//! Mode simple (roue des styles) et mode avancé (pedalboard de 17 effets).
//! Lancer avec `cargo run -p openragnarock-app --release`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod shared;
mod theme;
mod ui;
mod widgets;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("OpenRagnarock")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([820.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("OpenRagnarock", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))))
}
