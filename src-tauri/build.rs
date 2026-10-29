fn main() {
    // Tauri embeds `frontendDist` into the application bundle. Cargo does not
    // otherwise know that changes under `ui/dist` require rebuilding this
    // crate, which can leave `cargo run` showing a stale/blank WebView.
    println!("cargo:rerun-if-changed=../ui/dist");
    // README files and tool documentation are embedded via `include_str!` /
    // `include_dir!` at compile time. Track them so Cargo rebuilds when they
    // change.
    println!("cargo:rerun-if-changed=../README.md");
    println!("cargo:rerun-if-changed=../README.ar.md");
    println!("cargo:rerun-if-changed=../README.de.md");
    println!("cargo:rerun-if-changed=../README.es.md");
    println!("cargo:rerun-if-changed=../README.fr.md");
    println!("cargo:rerun-if-changed=../README.hi.md");
    println!("cargo:rerun-if-changed=../README.ja.md");
    println!("cargo:rerun-if-changed=../README.ko.md");
    println!("cargo:rerun-if-changed=../README.pl.md");
    println!("cargo:rerun-if-changed=../README.pt.md");
    println!("cargo:rerun-if-changed=../README.ru.md");
    println!("cargo:rerun-if-changed=../README.zh.md");
    println!("cargo:rerun-if-changed=../docs/tools");
    tauri_build::build();
}
