//! OpenRagnarock — application autonome.
//!
//! L'interface est une page web (HTML/CSS/JS dans `app/ui/`) affichée par une WebView
//! native (wry : WebView2 sous Windows). Le son, lui, est entièrement en Rust.
//! Lancer avec `cargo run -p openragnarock-app --release`.
//!
//! Développement :
//! - `OPENRAGNAROCK_UI_DIR=app/ui` : lit l'interface depuis le disque (F5 pour recharger) ;
//! - `openragnarock --dump-ui-mock app/ui/dev-mock.js` : génère l'état factice qui permet
//!   d'ouvrir `app/ui/index.html` directement dans un navigateur.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod bridge;
mod engine;
mod shared;
mod state;

use std::time::Duration;

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::http::Request;
use wry::{WebContext, WebViewBuilder};

enum UserEvent {
    /// Message reçu de l'interface.
    Ipc(String),
    /// Rafraîchissement périodique (vu-mètres, accordeur…).
    Tick,
}

fn main() -> wry::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if let [_, flag, path] = args.as_slice() {
        if flag == "--dump-ui-mock" {
            let ctl = bridge::Controller::new();
            std::fs::write(
                path,
                format!("// Généré par --dump-ui-mock : état factice pour le navigateur.\n{};\n", ctl.mock_state_js()),
            )
            .expect("écriture du mock");
            return Ok(());
        }
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    #[allow(unused_mut)]
    let mut builder = WindowBuilder::new();
    #[cfg(windows)]
    {
        use tao::platform::windows::IconExtWindows;
        // Icône intégrée par build.rs (ressource n° 1).
        if let Ok(icon) = tao::window::Icon::from_resource(1, None) {
            builder = builder.with_window_icon(Some(icon));
        }
    }
    let window = builder
        .with_title("OpenRagnarock")
        .with_inner_size(LogicalSize::new(1360.0, 880.0))
        .with_min_inner_size(LogicalSize::new(1120.0, 760.0))
        .build(&event_loop)
        .expect("création de la fenêtre");

    // Données de la WebView (cache…) dans le dossier de l'utilisateur, et non à côté
    // de l'exécutable : sinon un dossier « .WebView2 » apparaîtrait dans Téléchargements.
    let mut web_context = WebContext::new(state::data_dir().map(|d| d.join("WebView2")));

    let ipc_proxy = event_loop.create_proxy();
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_custom_protocol("or".into(), |_id, req| assets::serve(req))
        .with_url(assets::START_URL)
        .with_ipc_handler(move |req: Request<String>| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(req.into_body()));
        })
        .with_background_color((11, 13, 18, 255))
        .with_devtools(cfg!(debug_assertions))
        .build(&window)?;

    let tick_proxy = event_loop.create_proxy();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(33));
        if tick_proxy.send_event(UserEvent::Tick).is_err() {
            break;
        }
    });

    let mut ctl = bridge::Controller::new();
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Ipc(msg)) => {
                for js in ctl.handle(&msg) {
                    let _ = webview.evaluate_script(&js);
                }
            }
            Event::UserEvent(UserEvent::Tick) => {
                if let Some(js) = ctl.tick() {
                    let _ = webview.evaluate_script(&js);
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                ctl.save();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
