// Prevent additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Check for --uninstall flag (this exe is also the uninstaller)
    if args.iter().any(|a| a == "--uninstall") {
        installer_lib::uninstall::run_uninstall(&args);
        return;
    }

    // Check for --resume-install flag (elevated relaunch with a saved request).
    // The Tauri GUI will call get_installer_context() which calls
    // privilege::take_resume_request() to read and auto-resume the install.
    // No special handling needed here — the GUI detects the resume request
    // and auto-starts the install wizard at the appropriate step.

    // Normal install wizard — launch Tauri GUI
    installer_lib::run();
}
