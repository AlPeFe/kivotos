//! Build script for kivotos-server.
//!
//! Ensures `ui/dist/` exists so `include_dir!("$CARGO_MANIFEST_DIR/../../ui/dist")`
//! doesn't panic at compile time before the SPA has been built.

use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ui_dist = manifest_dir
        .join("..")
        .join("..")
        .join("ui")
        .join("dist");
    if !ui_dist.exists() {
        std::fs::create_dir_all(&ui_dist).expect("create ui/dist placeholder dir");
        let placeholder = ui_dist.join(".gitkeep");
        if !placeholder.exists() {
            std::fs::write(&placeholder, b"").expect("write placeholder");
        }
    }
    println!("cargo:rerun-if-changed={}", ui_dist.display());
}
