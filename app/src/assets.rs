//! Fichiers de l'interface web, embarqués dans l'exécutable.
//!
//! Développement : `OPENRAGNAROCK_UI_DIR=app/ui` les lit depuis le disque à la place,
//! il suffit alors d'appuyer sur F5 dans la fenêtre pour voir ses modifications.

use std::borrow::Cow;

use wry::http::{header::CONTENT_TYPE, Request, Response};

const FILES: &[(&str, &str, &[u8])] = &[
    ("index.html", "text/html; charset=utf-8", include_bytes!("../ui/index.html")),
    ("style.css", "text/css; charset=utf-8", include_bytes!("../ui/style.css")),
    ("skins.css", "text/css; charset=utf-8", include_bytes!("../ui/skins.css")),
    ("app.js", "text/javascript; charset=utf-8", include_bytes!("../ui/app.js")),
    // Polices libres (SIL OFL, licences dans ui/fonts/) utilisées par le skin Inferno.
    ("fonts/cinzel.woff2", "font/woff2", include_bytes!("../ui/fonts/cinzel.woff2")),
    ("fonts/metal-mania.woff2", "font/woff2", include_bytes!("../ui/fonts/metal-mania.woff2")),
    ("fonts/silkscreen.woff2", "font/woff2", include_bytes!("../ui/fonts/silkscreen.woff2")),
];

/// Adresse de départ : sous Windows, WebView2 expose les protocoles personnalisés en
/// `http://<nom>.localhost`.
#[cfg(windows)]
pub const START_URL: &str = "http://or.localhost/";
#[cfg(not(windows))]
pub const START_URL: &str = "or://localhost/";

pub fn serve(req: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = req.uri().path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };

    let Some((name, mime, embedded)) = FILES.iter().find(|(n, _, _)| *n == path) else {
        return Response::builder().status(404).body(Cow::Borrowed(&b"introuvable"[..])).unwrap();
    };

    let body: Cow<'static, [u8]> = match std::env::var_os("OPENRAGNAROCK_UI_DIR") {
        Some(dir) => {
            std::fs::read(std::path::Path::new(&dir).join(name)).map(Cow::Owned).unwrap_or(Cow::Borrowed(embedded))
        }
        None => Cow::Borrowed(embedded),
    };
    Response::builder().header(CONTENT_TYPE, *mime).body(body).unwrap()
}
