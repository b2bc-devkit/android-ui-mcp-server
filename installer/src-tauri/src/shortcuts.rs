//! Shortcut creation — cross-platform.
//!
//! On Windows, creates `.lnk` shortcuts on the Desktop and in the Start Menu
//! via the `windows` crate COM API.
//!
//! On macOS/Linux, creates `.desktop` files (Linux) or symbolic links to the
//! `.app` bundle (macOS) in standard application menu locations.

#[cfg(windows)]
mod windows_impl {
    use crate::scope::InstallScope;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};

    /// Windows process creation flag that prevents a console window from appearing.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// Test-only redirect for shortcut locations — the AllUsers start-menu
    /// path is hardcoded to `C:\ProgramData`, which tests must not write.
    #[cfg(test)]
    fn test_dirs() -> Option<(PathBuf, PathBuf)> {
        crate::test_support::shortcut_dirs()
    }

    fn desktop_dir(scope: InstallScope) -> PathBuf {
        #[cfg(test)]
        if let Some((desktop, _)) = test_dirs() {
            return desktop;
        }
        match scope {
            InstallScope::CurrentUser => std::env::var_os("USERPROFILE")
                .map_or_else(|| PathBuf::from("C:\\Users\\Public"), PathBuf::from)
                .join("Desktop"),
            InstallScope::AllUsers => std::env::var_os("PUBLIC")
                .map_or_else(|| PathBuf::from("C:\\Users\\Public"), PathBuf::from)
                .join("Desktop"),
        }
    }

    fn start_menu_dir(scope: InstallScope) -> PathBuf {
        #[cfg(test)]
        if let Some((_, start_menu)) = test_dirs() {
            return start_menu;
        }
        match scope {
            InstallScope::CurrentUser => std::env::var_os("APPDATA")
                .map_or_else(
                    || PathBuf::from("C:\\Users\\Default\\AppData\\Roaming"),
                    PathBuf::from,
                )
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
            InstallScope::AllUsers => {
                PathBuf::from("C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs")
            }
        }
    }

    fn create_lnk(
        shortcut_path: &Path,
        target: &Path,
        arguments: &str,
        icon: &Path,
    ) -> Result<(), String> {
        use std::process::Command;
        let ps_script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{}'); \
             $s.TargetPath = '{}'; \
             $s.Arguments = '{}'; \
             $s.IconLocation = '{}'; \
             $s.Save()",
            shortcut_path.to_string_lossy(),
            target.to_string_lossy(),
            arguments,
            icon.to_string_lossy(),
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to launch PowerShell: {e}"))?;
        if !output.status.success() {
            let stderr = crate::console::decode_console_output(&output.stderr);
            return Err(format!("PowerShell failed to create shortcut: {stderr}"));
        }
        Ok(())
    }

    pub(crate) fn create_shortcuts(install_dir: &Path, scope: InstallScope) -> Result<(), String> {
        let exe = install_dir.join("Android UI MCP Server.exe");
        let icon = install_dir.join("Android UI MCP Server.exe");

        let desktop = desktop_dir(scope);
        std::fs::create_dir_all(&desktop)
            .map_err(|e| format!("Failed to create Desktop dir: {e}"))?;
        create_lnk(&desktop.join("Android UI MCP Server.lnk"), &exe, "", &icon)?;

        let start_menu = start_menu_dir(scope).join("Android UI MCP Server");
        std::fs::create_dir_all(&start_menu)
            .map_err(|e| format!("Failed to create Start Menu dir: {e}"))?;
        create_lnk(
            &start_menu.join("Android UI MCP Server.lnk"),
            &exe,
            "",
            &icon,
        )?;
        Ok(())
    }

    pub(crate) fn remove_shortcuts(scope: InstallScope) -> Result<(), String> {
        let desktop_link = desktop_dir(scope).join("Android UI MCP Server.lnk");
        if let Err(error) = std::fs::remove_file(&desktop_link)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(format!("Failed to remove Desktop shortcut: {error}"));
        }

        let start_menu = start_menu_dir(scope).join("Android UI MCP Server");
        if start_menu.exists() {
            std::fs::remove_dir_all(&start_menu)
                .map_err(|e| format!("Failed to remove Start Menu folder: {e}"))?;
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::test_support::{EnvVar, test_lock};

        /// Installs the shortcut-dir override pointing both roots at empty
        /// temp dirs; returns the dirs and their guard.
        fn override_dirs(tag: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
            let root = crate::test_support::temp_dir(tag);
            let desktop = root.path().join("desktop");
            let start_menu = root.path().join("start-menu");
            crate::test_support::set_shortcut_dirs(Some((desktop.clone(), start_menu.clone())));
            (root, desktop, start_menu)
        }

        fn clear_dirs() {
            crate::test_support::set_shortcut_dirs(None);
        }

        #[test]
        fn desktop_dir_uses_env_per_scope() {
            let _guard = test_lock();
            clear_dirs();
            let root = crate::test_support::temp_dir("shortcut-dirs");
            let _profile = EnvVar::set("USERPROFILE", root.path().join("user"));
            let _public = EnvVar::set("PUBLIC", root.path().join("public"));

            assert_eq!(
                desktop_dir(InstallScope::CurrentUser),
                root.path().join("user").join("Desktop")
            );
            assert_eq!(
                desktop_dir(InstallScope::AllUsers),
                root.path().join("public").join("Desktop")
            );
        }

        #[test]
        fn desktop_dir_falls_back_without_env() {
            let _guard = test_lock();
            clear_dirs();
            let _profile = EnvVar::unset("USERPROFILE");
            let _public = EnvVar::unset("PUBLIC");
            assert_eq!(
                desktop_dir(InstallScope::CurrentUser),
                PathBuf::from("C:\\Users\\Public").join("Desktop")
            );
            assert_eq!(
                desktop_dir(InstallScope::AllUsers),
                PathBuf::from("C:\\Users\\Public").join("Desktop")
            );
        }

        #[test]
        fn start_menu_dir_uses_env_for_current_user() {
            let _guard = test_lock();
            clear_dirs();
            let root = crate::test_support::temp_dir("shortcut-sm");
            let _appdata = EnvVar::set("APPDATA", root.path());
            assert_eq!(
                start_menu_dir(InstallScope::CurrentUser),
                root.path()
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs")
            );
        }

        #[test]
        fn start_menu_dir_current_user_falls_back() {
            let _guard = test_lock();
            clear_dirs();
            let _appdata = EnvVar::unset("APPDATA");
            assert_eq!(
                start_menu_dir(InstallScope::CurrentUser),
                PathBuf::from("C:\\Users\\Default\\AppData\\Roaming")
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs")
            );
        }

        #[test]
        fn start_menu_dir_all_users_is_programdata() {
            let _guard = test_lock();
            clear_dirs();
            assert_eq!(
                start_menu_dir(InstallScope::AllUsers),
                PathBuf::from("C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs")
            );
        }

        #[test]
        fn dirs_override_wins_over_env() {
            let _guard = test_lock();
            let (_root, desktop, start_menu) = override_dirs("shortcut-ovr");
            assert_eq!(desktop_dir(InstallScope::CurrentUser), desktop);
            assert_eq!(desktop_dir(InstallScope::AllUsers), desktop);
            assert_eq!(start_menu_dir(InstallScope::CurrentUser), start_menu);
            assert_eq!(start_menu_dir(InstallScope::AllUsers), start_menu);
            clear_dirs();
        }

        #[test]
        fn create_shortcuts_writes_lnk_files() {
            let _guard = test_lock();
            let (root, desktop, start_menu) = override_dirs("shortcut-create");
            let install = root.path().join("install");
            std::fs::create_dir_all(&install).unwrap();

            create_shortcuts(&install, InstallScope::CurrentUser)
                .expect("shortcut creation should succeed");

            assert!(desktop.join("Android UI MCP Server.lnk").exists());
            assert!(
                start_menu
                    .join("Android UI MCP Server")
                    .join("Android UI MCP Server.lnk")
                    .exists()
            );
            clear_dirs();
        }

        #[test]
        fn create_shortcuts_fails_when_desktop_dir_blocked() {
            let _guard = test_lock();
            let root = crate::test_support::temp_dir("shortcut-bad-desktop");
            // Desktop path is an existing FILE → create_dir_all fails.
            let blocker = root.path().join("blocker");
            std::fs::write(&blocker, b"x").unwrap();
            crate::test_support::set_shortcut_dirs(Some((
                blocker.join("desktop"),
                root.path().join("start-menu"),
            )));

            let install = root.path().join("install");
            let err =
                create_shortcuts(&install, InstallScope::CurrentUser).expect_err("should fail");
            assert!(err.contains("Desktop dir"), "unexpected error: {err}");
            clear_dirs();
        }

        #[test]
        fn create_shortcuts_fails_when_start_menu_dir_blocked() {
            let _guard = test_lock();
            let root = crate::test_support::temp_dir("shortcut-bad-sm");
            let blocker = root.path().join("blocker");
            std::fs::write(&blocker, b"x").unwrap();
            crate::test_support::set_shortcut_dirs(Some((
                root.path().join("desktop"),
                blocker.join("start-menu"),
            )));

            let install = root.path().join("install");
            let err =
                create_shortcuts(&install, InstallScope::CurrentUser).expect_err("should fail");
            assert!(err.contains("Start Menu dir"), "unexpected error: {err}");
            clear_dirs();
        }

        #[test]
        fn create_shortcuts_fails_when_desktop_lnk_fails() {
            let _guard = test_lock();
            let root = crate::test_support::temp_dir("shortcut-badlnk-desktop");
            // A quote in the desktop path breaks the PowerShell script for
            // the FIRST create_lnk.
            crate::test_support::set_shortcut_dirs(Some((
                root.path().join("it's-here").join("desktop"),
                root.path().join("start-menu"),
            )));

            let install = root.path().join("install");
            let err =
                create_shortcuts(&install, InstallScope::CurrentUser).expect_err("should fail");
            assert!(err.contains("PowerShell failed"), "unexpected error: {err}");
            clear_dirs();
        }

        #[test]
        fn create_shortcuts_fails_when_start_menu_lnk_fails() {
            let _guard = test_lock();
            let root = crate::test_support::temp_dir("shortcut-badlnk-sm");
            // Desktop succeeds; the quote in the start-menu path breaks the
            // SECOND create_lnk.
            crate::test_support::set_shortcut_dirs(Some((
                root.path().join("desktop"),
                root.path().join("it's-here").join("start-menu"),
            )));

            let install = root.path().join("install");
            let err =
                create_shortcuts(&install, InstallScope::CurrentUser).expect_err("should fail");
            assert!(err.contains("PowerShell failed"), "unexpected error: {err}");
            assert!(
                root.path()
                    .join("desktop")
                    .join("Android UI MCP Server.lnk")
                    .exists()
            );
            clear_dirs();
        }

        #[test]
        fn create_lnk_fails_on_bad_powershell_args() {
            let _guard = test_lock();
            let root = crate::test_support::temp_dir("shortcut-badlnk");
            // A single quote in the target path breaks the generated
            // PowerShell script → non-zero exit → error branch.
            let weird = root.path().join("it's-here");
            std::fs::create_dir_all(&weird).unwrap();
            let err = create_lnk(
                &root.path().join("link.lnk"),
                &weird.join("target.exe"),
                "",
                &weird.join("icon.exe"),
            )
            .expect_err("should fail");
            assert!(err.contains("PowerShell failed"), "unexpected error: {err}");
        }

        #[test]
        fn create_lnk_fails_when_powershell_missing() {
            let _guard = test_lock();
            // Empty PATH → CreateProcess cannot find powershell.exe.
            let _path = EnvVar::set("PATH", "");
            let root = crate::test_support::temp_dir("shortcut-nops");
            let err = create_lnk(
                &root.path().join("link.lnk"),
                &root.path().join("target.exe"),
                "",
                &root.path().join("icon.exe"),
            )
            .expect_err("should fail");
            assert!(
                err.contains("Failed to launch PowerShell"),
                "unexpected error: {err}"
            );
        }

        #[test]
        fn remove_shortcuts_is_ok_when_nothing_exists() {
            let _guard = test_lock();
            let (root, _desktop, _start_menu) = override_dirs("shortcut-rm-none");
            remove_shortcuts(InstallScope::CurrentUser).expect("should succeed");
            remove_shortcuts(InstallScope::AllUsers).expect("should succeed");
            let _ = root;
            clear_dirs();
        }

        #[test]
        fn remove_shortcuts_deletes_lnk_and_menu_folder() {
            let _guard = test_lock();
            let (_root, desktop, start_menu) = override_dirs("shortcut-rm");
            std::fs::create_dir_all(&desktop).unwrap();
            std::fs::write(desktop.join("Android UI MCP Server.lnk"), b"lnk").unwrap();
            let menu = start_menu.join("Android UI MCP Server");
            std::fs::create_dir_all(&menu).unwrap();
            std::fs::write(menu.join("extra.txt"), b"x").unwrap();

            remove_shortcuts(InstallScope::CurrentUser).expect("should succeed");
            assert!(!desktop.join("Android UI MCP Server.lnk").exists());
            assert!(!menu.exists());
            clear_dirs();
        }

        #[test]
        fn remove_shortcuts_fails_when_desktop_link_is_dir() {
            let _guard = test_lock();
            let (root, desktop, _start_menu) = override_dirs("shortcut-rm-bad");
            // A directory named *.lnk → remove_file fails with a non-NotFound error.
            std::fs::create_dir_all(desktop.join("Android UI MCP Server.lnk")).unwrap();

            let err = remove_shortcuts(InstallScope::CurrentUser).expect_err("should fail");
            assert!(err.contains("Desktop shortcut"), "unexpected error: {err}");
            let _ = root;
            clear_dirs();
        }

        #[test]
        fn remove_shortcuts_fails_when_start_menu_is_file() {
            let _guard = test_lock();
            let (root, desktop, start_menu) = override_dirs("shortcut-rm-badsm");
            std::fs::create_dir_all(&desktop).unwrap();
            std::fs::create_dir_all(&start_menu).unwrap();
            // Start-menu entry exists but is a FILE → remove_dir_all fails.
            std::fs::write(start_menu.join("Android UI MCP Server"), b"x").unwrap();

            let err = remove_shortcuts(InstallScope::CurrentUser).expect_err("should fail");
            assert!(err.contains("Start Menu folder"), "unexpected error: {err}");
            let _ = root;
            clear_dirs();
        }
    }
}

#[cfg(not(windows))]
mod unix_impl {
    use crate::scope::InstallScope;
    use std::path::{Path, PathBuf};

    /// On macOS, returns `~/Applications` (user) or `/Applications` (all users).
    /// On Linux, returns `~/.local/share/applications` (user) or
    /// `/usr/share/applications` (all users).
    fn applications_dir(scope: InstallScope) -> PathBuf {
        match scope {
            InstallScope::CurrentUser => {
                #[cfg(target_os = "macos")]
                {
                    std::env::var_os("HOME")
                        .map_or_else(|| PathBuf::from("/Applications"), PathBuf::from)
                        .join("Applications")
                }
                #[cfg(all(unix, not(target_os = "macos")))]
                {
                    std::env::var_os("HOME")
                        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from)
                        .join(".local")
                        .join("share")
                        .join("applications")
                }
            }
            InstallScope::AllUsers => {
                #[cfg(target_os = "macos")]
                {
                    PathBuf::from("/Applications")
                }
                #[cfg(all(unix, not(target_os = "macos")))]
                {
                    PathBuf::from("/usr/share/applications")
                }
            }
        }
    }

    /// On macOS, creates a symbolic link to the .app bundle in /Applications.
    /// On Linux, creates a `.desktop` file with the application metadata.
    pub(crate) fn create_shortcuts(install_dir: &Path, scope: InstallScope) -> Result<(), String> {
        let apps_dir = applications_dir(scope);
        std::fs::create_dir_all(&apps_dir)
            .map_err(|e| format!("Failed to create applications dir: {e}"))?;

        #[cfg(target_os = "macos")]
        {
            // On macOS, the install_dir should contain the .app bundle.
            // Create a symlink in the applications directory.
            let app_bundle = install_dir.join("Android UI MCP Server.app");
            let link_path = apps_dir.join("Android UI MCP Server.app");
            if app_bundle.exists() {
                let _ = std::fs::remove_file(&link_path);
                std::os::unix::fs::symlink(&app_bundle, &link_path)
                    .map_err(|e| format!("Failed to create app symlink: {e}"))?;
            }
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            // On Linux, create a .desktop file.
            let exe = install_dir.join("android-ui-mcp-server");
            let desktop_entry = format!(
                "[Desktop Entry]\n\
                 Type=Application\n\
                 Name=Android UI MCP Server\n\
                 Exec={}\n\
                 Path={}\n\
                 Icon=android-ui-mcp-server\n\
                 Categories=Development;\n",
                exe.display(),
                install_dir.display()
            );
            let desktop_path = apps_dir.join("android-ui-mcp-server.desktop");
            std::fs::write(&desktop_path, desktop_entry)
                .map_err(|e| format!("Failed to write .desktop file: {e}"))?;
            // Make it executable.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ =
                    std::fs::set_permissions(&desktop_path, std::fs::Permissions::from_mode(0o755));
            }
        }

        Ok(())
    }

    /// Removes the shortcut/symlink/.desktop file created by `create_shortcuts`.
    pub(crate) fn remove_shortcuts(scope: InstallScope) -> Result<(), String> {
        let apps_dir = applications_dir(scope);

        #[cfg(target_os = "macos")]
        {
            let link_path = apps_dir.join("Android UI MCP Server.app");
            if let Err(e) = std::fs::remove_file(&link_path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(format!("Failed to remove app symlink: {e}"));
                }
            }
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let desktop_path = apps_dir.join("android-ui-mcp-server.desktop");
            if let Err(e) = std::fs::remove_file(&desktop_path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(format!("Failed to remove .desktop file: {e}"));
                }
            }
        }

        Ok(())
    }
}

#[cfg(not(windows))]
pub(crate) use unix_impl::*;
#[cfg(windows)]
pub(crate) use windows_impl::*;
