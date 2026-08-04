// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// MSVC prints "Creating library... and object..." to stdout when generating an
// import library for the Windows GUI binary. rustc captures this as a
// `linker_messages` warning — it is purely informational, so suppress it.
#![allow(linker_messages)]

fn main() {
    app_lib::run()
}
