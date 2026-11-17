//! Intègre l'icône et les métadonnées dans l'exécutable Windows.

fn main() {
    println!("cargo:rerun-if-changed=../assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        // Identifiant 1 : relu par la fenêtre (voir `main.rs`).
        res.set_icon_with_id("../assets/icon.ico", "1");
        res.set("ProductName", "OpenRagnarock");
        res.set("FileDescription", "OpenRagnarock - open source bass amp simulator");
        res.set("LegalCopyright", "GPL-3.0-or-later - OpenRagnarock contributors");
        if let Err(e) = res.compile() {
            // Sans le SDK Windows (rc.exe), on construit quand même, sans icône.
            println!("cargo:warning=icône non intégrée : {e}");
        }
    }
}
