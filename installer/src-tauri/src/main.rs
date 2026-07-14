// Prevent additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Check for --uninstall flag (this exe is also the uninstaller)
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--uninstall") {
        installer_lib::uninstall::run_uninstall(&args);
        return;
    }

    // Normal install wizard — launch Tauri GUI
    installer_lib::run();
}
