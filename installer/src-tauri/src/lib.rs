#![allow(
    linker_messages,
    reason = "silence benign Windows linker warnings in release builds"
)]

mod adb;
mod console;
mod detect;
#[cfg(feature = "online")]
mod download;
mod extract;
mod install;
mod mcp_clients;
mod privilege;
mod registry;
mod scope;
mod setup_runner;
mod shortcuts;
pub mod uninstall;

#[cfg(test)]
pub(crate) mod test_support;

use install::{InstallRequest, InstallState};
use scope::InstallScope;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Runtime, State, Window};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallerContext {
    current_user_path: String,
    all_users_path: String,
    is_elevated: bool,
    cleanup_requires_elevation: bool,
    resume_request: Option<InstallRequest>,
}

#[tauri::command]
fn get_installer_context() -> Result<InstallerContext, String> {
    Ok(InstallerContext {
        current_user_path: InstallScope::CurrentUser
            .default_install_dir()
            .display()
            .to_string(),
        all_users_path: InstallScope::AllUsers
            .default_install_dir()
            .display()
            .to_string(),
        is_elevated: privilege::is_elevated(),
        cleanup_requires_elevation: detect::has_per_machine_installation(),
        resume_request: privilege::take_resume_request()?,
    })
}

#[tauri::command]
fn detect_mcp_clients() -> Vec<mcp_clients::McpClient> {
    mcp_clients::detect_clients()
}

#[tauri::command]
#[expect(
    clippy::unnecessary_wraps,
    reason = "Tauri command handlers keep a uniform Result<T, String> IPC contract"
)]
fn check_adb() -> Result<adb::AdbCheckResult, String> {
    Ok(adb::check_adb())
}

#[tauri::command]
async fn install_adb<R: Runtime>(window: Window<R>) -> Result<String, String> {
    let window = window.clone();
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(test)]
        assert!(
            !crate::test_support::take_spawn_blocking_panic(),
            "test-injected spawn_blocking panic"
        );
        adb::install_adb(&window)
    })
    .await
    .map_err(|e| format!("ADB install task panicked: {e}"))?
}

#[tauri::command]
async fn relaunch_elevated<R: Runtime>(
    app: AppHandle<R>,
    request: InstallRequest,
) -> Result<(), String> {
    privilege::relaunch_installer_elevated(&request)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn start_install<R: Runtime>(
    window: Window<R>,
    state: State<'_, Arc<Mutex<InstallState>>>,
    request: InstallRequest,
) -> Result<(), String> {
    // run_install does blocking I/O (zip extraction, file copies, registry
    // writes, possibly a download). Run it in spawn_blocking so we don't
    // stall Tauri's async runtime (which would freeze the installer UI).
    let window = window.clone();
    let state = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(test)]
        assert!(
            !crate::test_support::take_spawn_blocking_panic(),
            "test-injected spawn_blocking panic"
        );
        install::run_install(&window, &state, &request)
    })
    .await
    .map_err(|e| format!("Install task panicked: {e}"))?
}

#[tauri::command]
fn close_app<R: Runtime>(app: AppHandle<R>) {
    app.exit(0);
}

#[tauri::command]
#[expect(
    clippy::unnecessary_wraps,
    reason = "Tauri command handlers keep a uniform Result<T, String> IPC contract"
)]
fn launch_app(install_path: String) -> Result<(), String> {
    install::launch_application(&std::path::PathBuf::from(install_path));
    Ok(())
}

/// Runs the installer GUI application (never returns).
///
/// # Panics
/// Panics when the Tauri application fails to build or run.
///
/// Compiled out of test builds — it is application entry glue (like
/// `main`), which unit tests must never launch.
#[cfg(not(test))]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(Mutex::new(InstallState::default())))
        .invoke_handler(tauri::generate_handler![
            get_installer_context,
            detect_mcp_clients,
            check_adb,
            install_adb,
            relaunch_elevated,
            start_install,
            close_app,
            launch_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{temp_dir, test_lock};
    use tauri::Manager;

    #[test]
    fn installer_context_returns_expected_shape() {
        let _guard = test_lock();
        crate::test_support::clean_resume_requests();
        crate::test_support::set_elevated_override(Some(true));
        crate::test_support::set_existing_installations(Some(vec![
            crate::detect::ExistingInstall {
                install_dir: std::path::PathBuf::from("C:\\Program Files\\Android UI MCP Server"),
                scope: InstallScope::AllUsers,
            },
        ]));

        let ctx = get_installer_context().expect("context should succeed");
        assert!(ctx.is_elevated);
        assert!(ctx.cleanup_requires_elevation);
        assert!(ctx.resume_request.is_none());
        assert_ne!(ctx.current_user_path, "");
        assert_ne!(ctx.all_users_path, "");

        crate::test_support::set_elevated_override(None);
        crate::test_support::set_existing_installations(None);
    }

    #[cfg(windows)]
    #[test]
    fn installer_context_picks_up_resume_request() {
        let _guard = test_lock();
        crate::test_support::clean_resume_requests();
        crate::test_support::set_elevated_override(Some(false));
        crate::test_support::set_existing_installations(Some(vec![]));

        let request = InstallRequest {
            path: "C:\\Temp\\Install".to_string(),
            mcp_client_ids: vec!["cursor".to_string()],
            launch_after: true,
            scope: InstallScope::CurrentUser,
        };
        privilege::write_resume_request(&request).unwrap();

        let ctx = get_installer_context().expect("context should succeed");
        let resumed = ctx.resume_request.expect("resume request expected");
        assert_eq!(resumed.path, request.path);
        assert!(!ctx.is_elevated);
        assert!(!ctx.cleanup_requires_elevation);

        crate::test_support::clean_resume_requests();
        crate::test_support::set_elevated_override(None);
        crate::test_support::set_existing_installations(None);
    }

    #[cfg(windows)]
    #[test]
    fn installer_context_surfaces_resume_parse_failure() {
        let _guard = test_lock();
        crate::test_support::clean_resume_requests();
        // A corrupt resume request makes take_resume_request fail → the
        // `?` in get_installer_context propagates the error.
        let temp = std::env::temp_dir();
        std::fs::write(
            temp.join(format!(
                "android-ui-mcp-installer-resume-{}-bad.json",
                std::process::id()
            )),
            b"{ not valid json",
        )
        .unwrap();

        let err = get_installer_context()
            .err()
            .expect("bad resume json should fail");
        assert!(err.contains("resume request"), "got: {err}");
        crate::test_support::clean_resume_requests();
    }

    #[test]
    fn async_commands_surface_spawn_blocking_panics() {
        let _guard = test_lock();
        let app = crate::test_support::mock_app();
        let window = crate::test_support::mock_window(&app);

        // A panicking spawn_blocking task surfaces as JoinError → the
        // map_err closures on the async command wrappers run.
        crate::test_support::arm_spawn_blocking_panic();
        let err = tauri::async_runtime::block_on(install_adb(window.clone()))
            .expect_err("expected JoinError");
        assert!(err.contains("panicked"), "got: {err}");

        let state = app.state::<Arc<Mutex<InstallState>>>();
        let request = InstallRequest {
            path: "C:\\Temp\\Install".to_string(),
            mcp_client_ids: vec![],
            launch_after: false,
            scope: InstallScope::CurrentUser,
        };
        crate::test_support::arm_spawn_blocking_panic();
        let err = tauri::async_runtime::block_on(start_install(window, state, request))
            .expect_err("expected JoinError");
        assert!(err.contains("panicked"), "got: {err}");
    }

    #[test]
    fn detect_mcp_clients_command_returns_clients() {
        let _guard = test_lock();
        let root = temp_dir("lib-clients");
        let _ag = crate::test_support::EnvVar::set("APPDATA", root.path().join("appdata"));
        let _pg = crate::test_support::EnvVar::set("USERPROFILE", root.path().join("profile"));
        // Unix detection reads HOME (and XDG_CONFIG_HOME on Linux), not the
        // Windows vars above — redirect those too or real client installs
        // on the host leak into the assertions.
        let home = root.path().join("home");
        let _hg = crate::test_support::EnvVar::set("HOME", &home);
        #[cfg(all(unix, not(target_os = "macos")))]
        let _xg =
            crate::test_support::EnvVar::set("XDG_CONFIG_HOME", root.path().join("xdg-config"));
        let clients = detect_mcp_clients();
        assert_eq!(clients.len(), 11);
        assert!(clients.iter().all(|c| !c.installed));
    }

    #[test]
    fn check_adb_command_wraps_result() {
        let _guard = test_lock();
        let result = check_adb().expect("check_adb should succeed");
        // found depends on the machine — just verify the shape.
        assert_eq!(result.found, result.path.is_some());
    }

    #[test]
    fn install_adb_command_runs_blocking_install() {
        let _guard = test_lock();
        let app = crate::test_support::mock_app();
        let window = crate::test_support::mock_window(&app);
        let root = temp_dir("lib-adbdl");
        let install_dir = root.path().join("adb-install");
        crate::test_support::set_adb_dir(Some(install_dir));
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Disabled,
        ));

        // Serve a real platform-tools zip from a local HTTP server.
        let zip_path = root.path().join("pt.zip");
        {
            use std::io::Write;
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            #[cfg(windows)]
            let exe = "adb.exe";
            #[cfg(not(windows))]
            let exe = "adb";
            zip.start_file(format!("platform-tools/{exe}"), options)
                .unwrap();
            zip.write_all(b"fake").unwrap();
            zip.finish().unwrap();
        }
        let body = std::fs::read(&zip_path).unwrap();
        let len = u64::try_from(body.len()).unwrap();
        let port = crate::test_support::spawn_http_server("200 OK", &[], body, Some(len));
        crate::test_support::set_adb_url(Some(format!("http://127.0.0.1:{port}/pt.zip")));

        let result = tauri::async_runtime::block_on(install_adb(window));
        crate::test_support::set_adb_dir(None);
        crate::test_support::set_adb_url(None);
        crate::test_support::set_adb_pm_override(None);

        let path = result.expect("download should succeed");
        assert!(std::path::Path::new(&path).exists());
    }

    #[cfg(windows)]
    #[test]
    fn relaunch_elevated_command_uses_stubbed_runas() {
        let _guard = test_lock();
        crate::test_support::clean_resume_requests();
        crate::test_support::set_runas_result(usize::MAX);
        let app = crate::test_support::mock_app();
        let handle = app.handle().clone();
        let request = InstallRequest {
            path: "C:\\Temp\\Install".to_string(),
            mcp_client_ids: vec![],
            launch_after: false,
            scope: InstallScope::CurrentUser,
        };
        // MockRuntime::exit is unimplemented and panics — catch it so the
        // command line still executes (and is covered) without killing the
        // test process.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            tauri::async_runtime::block_on(relaunch_elevated(handle, request))
        }));
        assert!(result.is_err(), "expected MockRuntime::exit panic");
        crate::test_support::clean_resume_requests();
        crate::test_support::set_runas_result(usize::MAX);
    }

    #[test]
    fn start_install_command_runs_full_install() {
        let _guard = test_lock();
        let app = crate::test_support::mock_app();
        let window = crate::test_support::mock_window(&app);
        let state = app.state::<Arc<Mutex<InstallState>>>();
        let root = temp_dir("lib-install");
        let install_dir = root.path().join("dest");

        crate::test_support::set_elevated_override(Some(true));
        crate::test_support::set_existing_installations(Some(vec![]));
        crate::test_support::set_shortcut_dirs(Some((
            root.path().join("desktop"),
            root.path().join("start-menu"),
        )));
        // Bundled zip override → tiny valid zip.
        let zip_path = root.path().join("app-package.zip");
        {
            use std::io::Write;
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("Android UI MCP Server.exe", options)
                .unwrap();
            zip.write_all(b"fake").unwrap();
            zip.finish().unwrap();
        }
        // Online builds download the package instead — serve the same zip.
        #[cfg(feature = "online")]
        {
            let body = std::fs::read(&zip_path).unwrap();
            let len = u64::try_from(body.len()).unwrap();
            let port = crate::test_support::spawn_http_server("200 OK", &[], body, Some(len));
            crate::test_support::set_download_url(Some(format!(
                "http://127.0.0.1:{port}/app-package.zip"
            )));
            crate::test_support::set_expected_sha256(None);
        }
        crate::test_support::set_bundled_zip(Some(zip_path));

        let request = InstallRequest {
            path: install_dir.display().to_string(),
            mcp_client_ids: vec![],
            launch_after: false,
            scope: InstallScope::CurrentUser,
        };
        tauri::async_runtime::block_on(start_install(window, state, request))
            .expect("install should succeed");

        assert!(install_dir.join("Android UI MCP Server.exe").exists());

        let _ = registry::remove_uninstall_entry(InstallScope::CurrentUser);
        let _ = registry::remove_uninstall_entry(InstallScope::AllUsers);
        crate::test_support::set_elevated_override(None);
        crate::test_support::set_existing_installations(None);
        crate::test_support::set_shortcut_dirs(None);
        crate::test_support::set_bundled_zip(None);
        #[cfg(feature = "online")]
        {
            crate::test_support::set_download_url(None);
            crate::test_support::set_expected_sha256(None);
        }
    }

    #[test]
    fn close_app_command_exits_mock_runtime() {
        let _guard = test_lock();
        let app = crate::test_support::mock_app();
        let handle = app.handle().clone();
        // MockRuntime::exit panics ("not implemented") — catch it so the
        // command body still runs for coverage.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            close_app(handle);
        }));
        assert!(result.is_err(), "expected MockRuntime::exit panic");
    }

    #[test]
    fn launch_app_command_returns_ok() {
        let _guard = test_lock();
        let dir = temp_dir("lib-launch");
        // launch_application only logs on failure → command always Ok.
        launch_app(dir.path().display().to_string()).expect("should succeed");
    }

    /// Builds a mock app whose invoke handler drives each command's
    /// `#[tauri::command]`-generated wrapper macro directly, so the tests can
    /// exercise the generated IPC wrappers via `tauri::test::get_ipc_response`
    /// — coverage that direct command calls skip.
    ///
    /// `install_adb` is intentionally absent: its wrapper is the smallest of
    /// the three (single injected `Window` arg, no JSON params), so LLVM
    /// inlines it at every callsite and the outlined copy the coverage map
    /// attributes to the `#[tauri::command]` line is unreachable dead code.
    /// The command body itself is covered by
    /// `install_adb_command_runs_blocking_install`, and the identical
    /// wrapper pattern is exercised through the other two commands.
    fn ipc_app() -> tauri::App<tauri::test::MockRuntime> {
        tauri::test::mock_builder()
            .manage(Arc::new(Mutex::new(InstallState::default())))
            .invoke_handler(move |invoke| {
                let cmd = invoke.message.command().to_string();
                match cmd.as_str() {
                    "relaunch_elevated" => {
                        crate::__cmd__relaunch_elevated!(relaunch_elevated, invoke)
                    }
                    "start_install" => crate::__cmd__start_install!(start_install, invoke),
                    _ => false,
                }
            })
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("failed to build ipc mock app")
    }

    fn ipc_request(cmd: &str, args: serde_json::Value) -> tauri::webview::InvokeRequest {
        tauri::webview::InvokeRequest {
            cmd: cmd.to_string(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: "http://tauri.localhost".parse().unwrap(),
            body: tauri::ipc::InvokeBody::Json(args),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: tauri::test::INVOKE_KEY.to_string(),
        }
    }

    /// Drives the IPC-routed async commands through the real IPC dispatch
    /// path (`install_adb` is covered by a direct call — see `ipc_app`).
    /// Each uses a fast-failure branch so no downloads, elevation prompts,
    /// or full installs are needed — the goal is wrapper coverage only.
    #[test]
    fn async_commands_dispatch_through_ipc() {
        let _guard = test_lock();
        crate::test_support::clean_resume_requests();

        let app = ipc_app();
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
            .build()
            .expect("failed to build webview");

        // relaunch_elevated → stubbed ShellExecute returns an error code
        // (<= 32) → command returns Err before app.exit can panic on the
        // mock runtime.
        crate::test_support::set_runas_result(2);
        let res = tauri::test::get_ipc_response(
            &webview,
            ipc_request(
                "relaunch_elevated",
                serde_json::json!({"request": {
                    "path": "C:\\Temp\\Install",
                    "mcpClientIds": [],
                    "launchAfter": false,
                    "scope": "currentUser",
                }}),
            ),
        );
        assert!(res.is_err(), "expected relaunch_elevated to fail");
        crate::test_support::set_runas_result(usize::MAX);
        crate::test_support::clean_resume_requests();

        // start_install → empty path fails validation inside run_install.
        let res = tauri::test::get_ipc_response(
            &webview,
            ipc_request(
                "start_install",
                serde_json::json!({"request": {
                    "path": "",
                    "mcpClientIds": [],
                    "launchAfter": false,
                    "scope": "currentUser",
                }}),
            ),
        );
        assert!(res.is_err(), "expected start_install to fail validation");

        // Malformed arguments → the generated wrapper's arg-parse error
        // path responds with an error before the command body runs.
        let res = tauri::test::get_ipc_response(
            &webview,
            ipc_request(
                "start_install",
                serde_json::json!({"request": "not-an-object"}),
            ),
        );
        assert!(res.is_err(), "expected arg parse error");
        let res = tauri::test::get_ipc_response(
            &webview,
            ipc_request("relaunch_elevated", serde_json::json!({"request": 42})),
        );
        assert!(res.is_err(), "expected arg parse error");
        // A raw (non-JSON) body also fails argument decoding.
        let mut raw = ipc_request("start_install", serde_json::json!({}));
        raw.body = tauri::ipc::InvokeBody::Raw(b"not json".to_vec());
        let res = tauri::test::get_ipc_response(&webview, raw);
        assert!(res.is_err(), "expected body decode error");

        // Unknown command → the handler declines and on_message rejects.
        let res = tauri::test::get_ipc_response(
            &webview,
            ipc_request("no_such_command", serde_json::json!({})),
        );
        assert!(res.is_err(), "expected unknown command error");
    }
}
