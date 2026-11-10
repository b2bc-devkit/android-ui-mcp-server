// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// MSVC prints "Creating library... and object..." to stdout when generating an
// import library for the Windows GUI binary. rustc captures this as a
// `linker_messages` warning — it is purely informational, so suppress it.
#![allow(
    linker_messages,
    reason = "silence benign Windows linker warnings in release builds"
)]

fn main() {
    // Entry-point glue: build the Wry app and run the OS event loop (never
    // returns). Kept here — the coverage gate's allowed entry-point file —
    // because `cargo test` cannot exercise a real event loop.
    app_lib::build_app::<tauri::Wry>()
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}
