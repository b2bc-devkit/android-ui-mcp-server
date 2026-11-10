use crate::scope::InstallScope;
use std::path::{Path, PathBuf};

fn desktop_dir(scope: InstallScope) -> PathBuf {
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
        InstallScope::AllUsers => std::env::var_os("PROGRAMDATA")
            .map_or_else(|| PathBuf::from("C:\\ProgramData"), PathBuf::from)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs"),
    }
}

fn create_lnk(
    lnk_path: &Path,
    target: &Path,
    arguments: &str,
    icon_path: &Path,
) -> Result<(), String> {
    let escape = |value: &str| value.replace('\'', "''");
    let target_string = target.display().to_string();
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell\n\
         $shortcut = $ws.CreateShortcut('{}')\n\
         $shortcut.TargetPath = '{}'\n\
         $shortcut.Arguments = '{}'\n\
         $shortcut.IconLocation = '{}'\n\
         $shortcut.WorkingDirectory = '{}'\n\
         $shortcut.Save()",
        escape(&lnk_path.display().to_string()),
        escape(&target_string),
        escape(arguments),
        escape(&icon_path.display().to_string()),
        escape(
            &target
                .parent()
                .map(|path| path.display().to_string())
                .unwrap_or_default()
        ),
    );
    let output = crate::process::silent_command("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| format!("Failed to run PowerShell for shortcut creation: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Failed to create shortcut: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Create Desktop and Start Menu shortcuts for the Tauri app.
/// `exe_path` is the main application executable (e.g. "Android UI MCP Server.exe").
/// `icon_path` is the .ico file for the shortcut icon.
///
/// # Errors
/// Returns an error when a shortcut directory or .lnk file cannot be created.
pub fn create_shortcuts(
    exe_path: &Path,
    icon_path: &Path,
    scope: InstallScope,
) -> Result<(), String> {
    let desktop = desktop_dir(scope);
    std::fs::create_dir_all(&desktop)
        .map_err(|e| format!("Failed to create Desktop shortcut directory: {e}"))?;
    create_lnk(
        &desktop.join("Android UI MCP Server.lnk"),
        exe_path,
        "",
        icon_path,
    )?;

    let start_menu = start_menu_dir(scope).join("Android UI MCP Server");
    std::fs::create_dir_all(&start_menu)
        .map_err(|e| format!("Failed to create Start Menu folder: {e}"))?;
    create_lnk(
        &start_menu.join("Android UI MCP Server.lnk"),
        exe_path,
        "",
        icon_path,
    )
}

/// Removes the Desktop and Start Menu shortcuts for the given scope.
///
/// # Errors
/// Returns an error when a shortcut cannot be removed (missing files are ignored).
pub fn remove_shortcuts(scope: InstallScope) -> Result<(), String> {
    let desktop_link = desktop_dir(scope).join("Android UI MCP Server.lnk");
    if let Err(error) = std::fs::remove_file(&desktop_link)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(format!("Failed to remove Desktop shortcut: {error}"));
    }

    let start_menu = start_menu_dir(scope).join("Android UI MCP Server");
    if let Err(error) = std::fs::remove_dir_all(&start_menu)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(format!("Failed to remove Start Menu shortcuts: {error}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::EnvGuard;

    /// Redirect every environment variable consulted by `desktop_dir` and
    /// `start_menu_dir` into `root` so tests never touch the real Desktop
    /// or Start Menu.
    fn redirect_dirs(env: &mut EnvGuard, root: &Path) {
        env.set("USERPROFILE", root.join("userprofile"));
        env.set("PUBLIC", root.join("public"));
        env.set("APPDATA", root.join("appdata"));
        env.set("PROGRAMDATA", root.join("programdata"));
    }

    fn desktop_link(root: &Path, scope: InstallScope) -> PathBuf {
        let base = match scope {
            InstallScope::CurrentUser => root.join("userprofile"),
            InstallScope::AllUsers => root.join("public"),
        };
        base.join("Desktop").join("Android UI MCP Server.lnk")
    }

    fn start_menu_link(root: &Path, scope: InstallScope) -> PathBuf {
        let base = match scope {
            InstallScope::CurrentUser => root.join("appdata"),
            InstallScope::AllUsers => root.join("programdata"),
        };
        base.join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Android UI MCP Server")
            .join("Android UI MCP Server.lnk")
    }

    #[test]
    fn desktop_dir_uses_scope_env_vars() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        env.set("USERPROFILE", root.path().join("user"));
        env.set("PUBLIC", root.path().join("public"));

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
    fn desktop_dir_falls_back_to_public_default() {
        let mut env = EnvGuard::new();
        env.remove("USERPROFILE");
        env.remove("PUBLIC");

        let expected = PathBuf::from("C:\\Users\\Public").join("Desktop");
        assert_eq!(desktop_dir(InstallScope::CurrentUser), expected);
        assert_eq!(desktop_dir(InstallScope::AllUsers), expected);
    }

    #[test]
    fn start_menu_dir_uses_scope_env_vars() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        env.set("APPDATA", root.path().join("appdata"));
        env.set("PROGRAMDATA", root.path().join("programdata"));

        let suffix = Path::new("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        assert_eq!(
            start_menu_dir(InstallScope::CurrentUser),
            root.path().join("appdata").join(&suffix)
        );
        assert_eq!(
            start_menu_dir(InstallScope::AllUsers),
            root.path().join("programdata").join(&suffix)
        );
    }

    #[test]
    fn start_menu_dir_falls_back_to_defaults() {
        let mut env = EnvGuard::new();
        env.remove("APPDATA");
        env.remove("PROGRAMDATA");

        let suffix = Path::new("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        assert_eq!(
            start_menu_dir(InstallScope::CurrentUser),
            PathBuf::from("C:\\Users\\Default\\AppData\\Roaming").join(&suffix)
        );
        assert_eq!(
            start_menu_dir(InstallScope::AllUsers),
            PathBuf::from("C:\\ProgramData").join(&suffix)
        );
    }

    #[test]
    fn create_lnk_creates_shortcut_file() {
        let _guard = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        let lnk = dir.path().join("test.lnk");
        let target = dir.path().join("app.exe");
        let icon = dir.path().join("icon.ico");

        create_lnk(&lnk, &target, "--flag value", &icon).unwrap();

        assert!(lnk.exists());
        assert!(std::fs::metadata(&lnk).unwrap().len() > 0);
    }

    #[test]
    fn create_lnk_escapes_single_quotes() {
        let _guard = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        let quoted = dir.path().join("it's here");
        std::fs::create_dir_all(&quoted).unwrap();
        let lnk = quoted.join("q.lnk");
        let target = quoted.join("a'b.exe");
        let icon = quoted.join("i'c.ico");

        create_lnk(&lnk, &target, "it's --arg 'x'", &icon).unwrap();

        assert!(lnk.exists());
    }

    #[test]
    fn create_lnk_supports_parentless_target() {
        let _guard = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        // `C:\` has no parent → exercises the `unwrap_or_default` arm.
        create_lnk(
            &dir.path().join("root.lnk"),
            Path::new("C:\\"),
            "",
            Path::new("C:\\"),
        )
        .unwrap();
        assert!(dir.path().join("root.lnk").exists());
    }

    #[test]
    fn create_lnk_fails_when_powershell_fails() {
        let _guard = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        // A .lnk path whose parent is a regular file makes Save() fail.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let lnk = blocker.join("x.lnk");

        let error =
            create_lnk(&lnk, Path::new("C:\\app.exe"), "", Path::new("C:\\i.ico")).unwrap_err();
        assert!(error.contains("Failed to create shortcut"));
    }

    #[test]
    fn create_lnk_fails_when_powershell_missing() {
        let mut env = EnvGuard::new();
        env.set("PATH", "");
        let dir = tempfile::tempdir().unwrap();

        let error = create_lnk(
            &dir.path().join("x.lnk"),
            Path::new("app.exe"),
            "",
            Path::new("icon.ico"),
        )
        .unwrap_err();
        assert!(error.contains("Failed to run PowerShell"));
    }

    #[test]
    fn create_shortcuts_creates_links_for_both_scopes() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_dirs(&mut env, root.path());
        let exe = root.path().join("app.exe");
        let icon = root.path().join("icon.ico");
        std::fs::write(&exe, b"bin").unwrap();

        create_shortcuts(&exe, &icon, InstallScope::CurrentUser).unwrap();
        assert!(desktop_link(root.path(), InstallScope::CurrentUser).exists());
        assert!(start_menu_link(root.path(), InstallScope::CurrentUser).exists());

        create_shortcuts(&exe, &icon, InstallScope::AllUsers).unwrap();
        assert!(desktop_link(root.path(), InstallScope::AllUsers).exists());
        assert!(start_menu_link(root.path(), InstallScope::AllUsers).exists());
    }

    #[test]
    fn create_shortcuts_fails_when_desktop_dir_cannot_be_created() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_dirs(&mut env, root.path());
        // USERPROFILE points at a regular file → Desktop dir creation fails.
        let blocker = root.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        env.set("USERPROFILE", &blocker);

        let error = create_shortcuts(
            Path::new("app.exe"),
            Path::new("icon.ico"),
            InstallScope::CurrentUser,
        )
        .unwrap_err();
        assert!(error.contains("Failed to create Desktop shortcut directory"));
    }

    #[test]
    fn create_shortcuts_fails_when_start_menu_dir_cannot_be_created() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_dirs(&mut env, root.path());
        // APPDATA points at a regular file → Start Menu dir creation fails
        // after the Desktop shortcut was already created.
        let blocker = root.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        env.set("APPDATA", &blocker);

        let error = create_shortcuts(
            Path::new("app.exe"),
            Path::new("icon.ico"),
            InstallScope::CurrentUser,
        )
        .unwrap_err();
        assert!(error.contains("Failed to create Start Menu folder"));
    }

    #[test]
    fn create_shortcuts_fails_when_lnk_creation_fails() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_dirs(&mut env, root.path());
        // Directories are created fine, but `powershell` cannot be spawned
        // with an empty PATH → the first create_lnk call fails.
        env.set("PATH", "");

        let error = create_shortcuts(
            Path::new("app.exe"),
            Path::new("icon.ico"),
            InstallScope::CurrentUser,
        )
        .unwrap_err();
        assert!(error.contains("Failed to run PowerShell"));
    }

    #[test]
    fn remove_shortcuts_removes_links_when_present() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_dirs(&mut env, root.path());

        for scope in [InstallScope::CurrentUser, InstallScope::AllUsers] {
            let desktop = desktop_link(root.path(), scope);
            let start_menu = start_menu_link(root.path(), scope);
            std::fs::create_dir_all(desktop.parent().unwrap()).unwrap();
            std::fs::create_dir_all(start_menu.parent().unwrap()).unwrap();
            std::fs::write(&desktop, b"lnk").unwrap();
            std::fs::write(&start_menu, b"lnk").unwrap();

            remove_shortcuts(scope).unwrap();
            assert!(!desktop.exists());
            assert!(!start_menu.exists());
        }
    }

    #[test]
    fn remove_shortcuts_ignores_missing_files() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_dirs(&mut env, root.path());

        assert!(remove_shortcuts(InstallScope::CurrentUser).is_ok());
        assert!(remove_shortcuts(InstallScope::AllUsers).is_ok());
    }

    #[test]
    fn remove_shortcuts_fails_when_desktop_link_is_a_directory() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_dirs(&mut env, root.path());

        let desktop = desktop_link(root.path(), InstallScope::CurrentUser);
        std::fs::create_dir_all(&desktop).unwrap();

        let error = remove_shortcuts(InstallScope::CurrentUser).unwrap_err();
        assert!(error.contains("Failed to remove Desktop shortcut"));
    }

    #[test]
    fn remove_shortcuts_fails_when_start_menu_path_is_a_file() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_dirs(&mut env, root.path());

        // Desktop link is absent (NotFound tolerated); the Start Menu
        // "Android UI MCP Server" path is a regular file → remove_dir_all
        // fails with a non-NotFound error.
        let start_menu_dir = start_menu_link(root.path(), InstallScope::CurrentUser)
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        std::fs::create_dir_all(&start_menu_dir).unwrap();
        std::fs::write(start_menu_dir.join("Android UI MCP Server"), b"x").unwrap();

        let error = remove_shortcuts(InstallScope::CurrentUser).unwrap_err();
        assert!(error.contains("Failed to remove Start Menu shortcuts"));
    }
}
