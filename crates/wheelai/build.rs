//! On Windows, embeds the app's icon, version info and manifest in `wheelai.exe` (Explorer, the
//! taskbar and Alt+Tab show the icon; `main` hands it to Rune for the window). Elsewhere it does
//! nothing: the macOS bundle carries its own.
use rune_update::win_install::resources::{Resources, embed};
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=WHEELAI_VERSION");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = std::env::var("WHEELAI_VERSION")
        .or_else(|_| std::env::var("CARGO_PKG_VERSION"))
        .expect("CARGO_PKG_VERSION is set by Cargo");
    let resources = Resources::new(
        Path::new("../../assets/WheelAI.ico"),
        Path::new("wheelai.exe.manifest"),
        "wheelai.exe",
        &version,
    )
    .names("WheelAI", "WheelAI", "Yogesh and WheelAI contributors");
    if let Err(e) = embed(&resources) {
        panic!("{e}");
    }
}
