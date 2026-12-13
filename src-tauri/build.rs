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
    // macOS Local Network privacy fail-closes all LAN traffic of processes
    // whose responsible binary has no bundle identity: the system cannot
    // construct a consent prompt for a bare executable, so connecting,
    // pairing and mDNS discovery silently die with EHOSTUNREACH. Embedding
    // the Info.plist into the Mach-O `__TEXT,__info_plist` section gives the
    // bare binary a promptable identity — after the user grants access once,
    // the TCC entry is keyed by CFBundleIdentifier and survives rebuilds and
    // package-manager upgrades. The proxy is exempt because it only talks to
    // loopback, so only this binary needs the section.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let plist = concat!(env!("CARGO_MANIFEST_DIR"), "/Info.plist");
        println!("cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{plist}");
        println!("cargo:rerun-if-changed=Info.plist");
    }
    tauri_build::build();
}
