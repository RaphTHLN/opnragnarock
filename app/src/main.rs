//! OpenRagnarock — application autonome.
//!
//! Interface minimale au style « éditeur de code » : choix des périphériques audio et
//! réglages de la chaîne. Lancer avec `cargo run -p openragnarock-app --release`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod shared;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("OpenRagnarock")
            .with_inner_size([760.0, 720.0])
            .with_min_inner_size([560.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("OpenRagnarock", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))))
}
