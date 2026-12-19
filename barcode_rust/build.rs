//! Bettet beim Bauen für Windows das Programmsymbol `assets/icon.ico` in `barcode.exe` ein.
//! Auf macOS und Linux tut dieses Skript nichts; dort setzt das Programm sein Symbol beim Start.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Programmsymbol konnte nicht eingebettet werden: {e}");
        }
    }
}
