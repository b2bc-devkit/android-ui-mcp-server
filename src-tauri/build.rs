fn main() {
    // Tauri embeds `frontendDist` into the application bundle. Cargo does not
    // otherwise know that changes under `ui/dist` require rebuilding this
    // crate, which can leave `cargo run` showing a stale/blank WebView.
    println!("cargo:rerun-if-changed=../ui/dist");
    tauri_build::build()
}
