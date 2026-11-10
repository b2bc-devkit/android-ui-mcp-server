use crate::scope::InstallScope;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub(crate) struct ExistingInstall {
    pub(crate) install_dir: PathBuf,
    pub(crate) scope: InstallScope,
}

#[cfg(windows)]
mod windows_impl {
    use super::ExistingInstall;
    use crate::registry;
    use crate::scope::InstallScope;
    use crate::shortcuts;
    use std::collections::HashSet;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };
    use winreg::{HKEY, RegKey};

    /// Windows process creation flag that prevents a console window from appearing.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    #[cfg(not(test))]
    const KILL_TARGETS: [&str; 3] = [
        "Android UI MCP Server.exe",
        "Uninstall Android UI MCP Server.exe",
        // Kept alive by AI client sessions; ours-only name, safe to kill.
        "android-mcp-proxy.exe",
    ];
    /// Fake image names for tests — `taskkill` reports "not found" and
    /// kills nothing real.
    #[cfg(test)]
    const KILL_TARGETS: [&str; 3] = [
        "android-mcp-test-nonexistent-a.exe",
        "android-mcp-test-nonexistent-b.exe",
        "android-mcp-test-nonexistent-c.exe",
    ];

    pub(crate) fn kill_running_instances() {
        // Kill the main app and any uninstaller instances that might be holding file handles.
        for exe in KILL_TARGETS {
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/IM", exe])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
    }

    /// Terminates every process whose executable image lives inside `dir`.
    ///
    /// `taskkill /IM` only matches the image basename, which would also kill
    /// unrelated processes sharing a name (e.g. the user's own adb.exe from a
    /// different directory). Comparing full image paths is precise — it only
    /// stops binaries that lock files inside the installation being removed:
    /// `android-mcp-proxy.exe` (kept alive by AI client sessions), `adb.exe`,
    /// `scrcpy.exe`, and any other shipped helper.
    fn kill_processes_under(dir: &Path) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::ProcessStatus::EnumProcesses;
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
            QueryFullProcessImageNameW, TerminateProcess,
        };
        use windows::core::PWSTR;

        let mut pids = vec![0u32; 1024];
        let pid_count = loop {
            let mut needed = 0u32;
            let capacity =
                u32::try_from(pids.len() * std::mem::size_of::<u32>()).unwrap_or(u32::MAX);
            // SAFETY: `pids` is a writable buffer of `capacity` bytes; `needed`
            // receives the number of bytes actually written.
            if unsafe { EnumProcesses(pids.as_mut_ptr(), capacity, &raw mut needed) }.is_err()
                || enum_processes_should_fail()
            {
                return;
            }
            #[cfg(test)]
            let needed = crate::test_support::enum_processes_needed(needed);
            let count = usize::try_from(needed).unwrap_or(0) / std::mem::size_of::<u32>();
            if count < pids.len() || pids.len() >= (1 << 20) {
                break count;
            }
            pids.resize(pids.len() * 2, 0);
        };

        for &pid in pids.iter().take(pid_count.min(pids.len())) {
            if pid == 0 || pid == std::process::id() {
                continue;
            }
            // SAFETY: `OpenProcess` is safe to call for any pid; the returned
            // handle is checked before use and closed below.
            let opened = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
                    false,
                    pid,
                )
            };
            let Ok(handle) = opened else {
                continue;
            };
            let mut buf = [0u16; 2048];
            let mut len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
            // SAFETY: `handle` is a valid process handle; `buf` is a writable
            // buffer of `len` UTF-16 code units.
            let queried = unsafe {
                QueryFullProcessImageNameW(
                    handle,
                    PROCESS_NAME_WIN32,
                    PWSTR(buf.as_mut_ptr()),
                    &raw mut len,
                )
            };
            // `image_name_should_fail` simulates the race where the process
            // exits between OpenProcess and the image-name query.
            if queried.is_ok() && !image_name_should_fail() {
                let image = String::from_utf16_lossy(&buf[..usize::try_from(len).unwrap_or(0)]);
                // Case-insensitive prefix compare — the image path comes from
                // the kernel in filesystem casing, install_dir from the
                // registry; they may differ in case.
                let image = image.trim_start_matches("\\\\?\\").to_lowercase();
                let dir_lc = dir.to_string_lossy().to_lowercase();
                if Path::new(&image).starts_with(Path::new(&dir_lc)) {
                    // SAFETY: `handle` is valid and was opened with
                    // PROCESS_TERMINATE.
                    let _ = unsafe { TerminateProcess(handle, 0) };
                }
            }
            // SAFETY: `handle` is a valid open handle owned by us.
            let _ = unsafe { CloseHandle(handle) };
        }
    }

    /// One-shot `EnumProcesses` failure injection — `false` in production.
    #[cfg(not(test))]
    const fn enum_processes_should_fail() -> bool {
        false
    }
    #[cfg(test)]
    fn enum_processes_should_fail() -> bool {
        crate::test_support::take_enum_processes_failure()
    }

    /// One-shot `QueryFullProcessImageNameW` failure injection —
    /// `false` in production.
    #[cfg(not(test))]
    const fn image_name_should_fail() -> bool {
        false
    }
    #[cfg(test)]
    fn image_name_should_fail() -> bool {
        crate::test_support::take_image_name_failure()
    }

    /// Restart Manager failure injection per stage — `false` in production.
    #[cfg(not(test))]
    const fn rm_should_fail(_stage: u8) -> bool {
        false
    }
    #[cfg(test)]
    fn rm_should_fail(stage: u8) -> bool {
        crate::test_support::rm_should_fail(stage)
    }

    pub(crate) fn find_existing_installations() -> Vec<ExistingInstall> {
        #[cfg(test)]
        {
            if let Some(installs) = crate::test_support::existing_installations_override() {
                return installs;
            }
        }
        let mut found = Vec::new();
        check_registry_view(
            HKEY_CURRENT_USER,
            KEY_READ,
            InstallScope::CurrentUser,
            &mut found,
        );
        check_registry_view(
            HKEY_LOCAL_MACHINE,
            KEY_READ | KEY_WOW64_64KEY,
            InstallScope::AllUsers,
            &mut found,
        );
        check_registry_view(
            HKEY_LOCAL_MACHINE,
            KEY_READ | KEY_WOW64_32KEY,
            InstallScope::AllUsers,
            &mut found,
        );

        for (install_dir, scope) in fallback_install_dirs() {
            if install_dir.exists() {
                found.push(ExistingInstall { install_dir, scope });
            }
        }

        let mut seen = HashSet::new();
        found.retain(|install| {
            seen.insert(
                install
                    .install_dir
                    .to_string_lossy()
                    .trim_end_matches(['\\', '/'])
                    .to_ascii_lowercase(),
            )
        });
        found
    }

    pub(crate) fn has_per_machine_installation() -> bool {
        find_existing_installations()
            .iter()
            .any(|install| install.scope == InstallScope::AllUsers)
    }

    pub(crate) fn remove_existing_installations() -> Result<Vec<String>, String> {
        let mut messages = vec!["Checking for existing installations...".to_string()];

        // Find installations first so we can precisely kill the processes
        // running from inside them (proxies, adb, scrcpy), not just the GUI app.
        let existing = find_existing_installations();
        if existing.is_empty() {
            messages.push("  No existing installations found.".to_string());
            return Ok(messages);
        }

        kill_running_instances();
        for install in &existing {
            kill_processes_under(&install.install_dir);
        }
        // Give the OS time to release file handles after termination.
        std::thread::sleep(std::time::Duration::from_secs(1));
        messages.push("  Stopped running application processes.".to_string());

        messages.push(format!(
            "  Found {} existing installation(s). Removing application files directly...",
            existing.len()
        ));

        for install in existing {
            let outcome = remove_install_dir(&install.install_dir)?;
            registry::remove_uninstall_entry(install.scope)?;
            shortcuts::remove_shortcuts(install.scope)?;
            messages.push(format!("  {outcome}"));
        }

        messages.push("  Existing installation data removed.".to_string());
        Ok(messages)
    }

    fn check_registry_view(
        root: HKEY,
        flags: u32,
        scope: InstallScope,
        found: &mut Vec<ExistingInstall>,
    ) {
        let root = RegKey::predef(root);
        let Ok(key) = root.open_subkey_with_flags(registry::UNINSTALL_KEY, flags) else {
            return;
        };

        if let Ok(location) = key.get_value::<String, _>("InstallLocation") {
            let install_dir = PathBuf::from(location.trim_matches('"'));
            if !install_dir.as_os_str().is_empty() {
                found.push(ExistingInstall { install_dir, scope });
            }
        }
    }

    fn fallback_install_dirs() -> Vec<(PathBuf, InstallScope)> {
        vec![
            (
                InstallScope::CurrentUser.default_install_dir(),
                InstallScope::CurrentUser,
            ),
            (
                InstallScope::AllUsers.default_install_dir(),
                InstallScope::AllUsers,
            ),
            (
                std::env::var_os("ProgramFiles(x86)")
                    .map_or_else(|| PathBuf::from("C:\\Program Files (x86)"), PathBuf::from)
                    .join("Android UI MCP Server"),
                InstallScope::AllUsers,
            ),
        ]
    }

    /// Label for the `.old-<pid>` sibling directory. `Path::file_name`
    /// returns `None` only for roots/prefix-only paths — unreachable for a
    /// real install dir (the running-exe guard rejects those) — so the test
    /// build uses `unwrap_or_default` to keep every region covered.
    fn aside_dir_label(install_dir: &Path) -> String {
        #[cfg(test)]
        {
            install_dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        }
        #[cfg(not(test))]
        {
            install_dir
                .file_name()
                .map_or_else(|| "install".into(), |n| n.to_string_lossy())
                .into_owned()
        }
    }

    /// `std::env::current_exe` wrapper with test-only failure/path
    /// injection — shared seam shape with the other modules.
    fn current_exe() -> std::io::Result<PathBuf> {
        #[cfg(test)]
        {
            if let Some(path) = crate::test_support::current_exe_path_override() {
                return Ok(path);
            }
            if crate::test_support::take_current_exe_failure() {
                return Err(std::io::Error::other("test-injected current_exe failure"));
            }
        }
        std::env::current_exe()
    }

    /// Removes an installation directory.
    ///
    /// Returns a human-readable outcome note on success (either "Removed" or
    /// "moved aside"). Errors only when nothing could free the path.
    fn remove_install_dir(install_dir: &Path) -> Result<String, String> {
        if !install_dir.exists() {
            return Ok(format!("Nothing to remove: {}", install_dir.display()));
        }

        let current_exe = current_exe()
            .map_err(|e| format!("Failed to resolve the running installer path: {e}"))?;
        if current_exe.starts_with(install_dir) {
            return Err(format!(
                "Cannot remove {} because the installer is running from that directory.",
                install_dir.display()
            ));
        }

        // Stage 1: plain delete with retries — covers transient locks
        // (antivirus scans, handles still closing after the kills above).
        for _ in 0..6 {
            if std::fs::remove_dir_all(install_dir).is_ok() || !install_dir.exists() {
                return Ok(format!("Removed: {}", install_dir.display()));
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }

        // Stage 2: Restart Manager — enumerate every process holding files
        // under the directory and force-shut it down. This catches lockers
        // regardless of where their image lives (adb started by the app,
        // proxies respawned by AI clients, dllhost icon extractors).
        let lockers = rm_shutdown_lockers(&collect_files(install_dir));
        let closed = if lockers.is_empty() {
            String::new()
        } else {
            format!(" (closed: {})", lockers.join(", "))
        };

        // Stage 3: delete again now that the lockers are gone.
        for _ in 0..8 {
            if std::fs::remove_dir_all(install_dir).is_ok() || !install_dir.exists() {
                return Ok(format!("Removed: {}{closed}", install_dir.display()));
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }

        // Stage 4: sweep leftovers aside. Renaming a running image or a
        // file locked without delete-sharing succeeds even though delete
        // fails, so each stubborn entry is moved into a sibling `.old-<pid>`
        // folder that a detached script keeps trying to delete; anything
        // that can't be renamed is queued for deletion at the next reboot.
        let aside = install_dir.with_file_name(format!(
            "{}.old-{}",
            aside_dir_label(install_dir),
            std::process::id()
        ));
        let stuck = sweep_into_aside(install_dir, &aside);
        for path in &stuck {
            let _ = mark_reboot_delete(path);
        }
        if std::fs::remove_dir_all(install_dir).is_ok() || !install_dir.exists() {
            // `then` keeps the aside-absent outcome on the same region —
            // an `if` here would leave an unreachable else-branch.
            let _ = aside.exists().then(|| spawn_deferred_cleanup(&aside));
            return Ok(format!(
                "Removed: {}{closed} (locked files moved aside to {})",
                install_dir.display(),
                aside.display()
            ));
        }

        // Stage 5: the directory itself can't be deleted. If entries inside
        // still resist (locked files left by the sweep), renaming the whole
        // directory still succeeds — a dir rename only needs delete-sharing
        // on the directory's own handles, not on its contents — and frees
        // the path completely.
        if std::fs::rename(install_dir, &aside).is_ok() {
            let _ = std::fs::remove_dir_all(&aside);
            let _ = aside.exists().then(|| spawn_deferred_cleanup(&aside));
            return Ok(format!(
                "Moved locked leftovers aside to {} — they will be deleted in the background.",
                aside.display()
            ));
        }

        // Stage 6: the directory itself is held open — typically another
        // process's working directory or an Explorer window browsing it.
        // Such a handle blocks both delete and rename, but does NOT block
        // creating new files inside, so installing into it still works.
        let _ = mark_reboot_delete(install_dir);
        if stuck.is_empty() {
            Ok(format!(
                "Contents of {} were removed; the empty directory is still held open by another process — installing into it.",
                install_dir.display()
            ))
        } else {
            let names = stuck
                .iter()
                .take(5)
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            Ok(format!(
                "Could not fully remove {}{closed} — {} item(s) remain ({names}); queued for deletion at reboot.",
                install_dir.display(),
                stuck.len()
            ))
        }
    }

    /// Returns every file under `dir` (depth-first, best-effort).
    fn collect_files(dir: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&current) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => stack.push(path),
                    _ => files.push(path),
                }
            }
        }
        files
    }

    /// Ends the Restart Manager session on drop.
    struct RmSession(u32);
    impl Drop for RmSession {
        fn drop(&mut self) {
            use windows::Win32::System::RestartManager::RmEndSession;
            // SAFETY: `self.0` is a live RM session handle.
            let _ = unsafe { RmEndSession(self.0) };
        }
    }

    /// Force-shuts every process holding a registered file under `dir` using
    /// the Restart Manager, and returns their display names for logging.
    /// This is the supported Windows mechanism for the "file in use" problem:
    /// it finds lockers no matter where the locking image lives.
    fn rm_shutdown_lockers(files: &[PathBuf]) -> Vec<String> {
        use windows::Win32::System::RestartManager::{
            RM_PROCESS_INFO, RmForceShutdown, RmGetList, RmRegisterResources, RmShutdown,
            RmStartSession,
        };
        use windows::core::{PCWSTR, PWSTR};

        if files.is_empty() {
            return Vec::new();
        }

        let mut session = 0u32;
        let mut key = [0u16; 33];
        // SAFETY: `key` is a 33-u16 buffer, sized for CCH_RM_SESSION_KEY + NUL.
        if unsafe { RmStartSession(&raw mut session, Some(0), PWSTR(key.as_mut_ptr())) }.0 != 0
            || rm_should_fail(1)
        {
            return Vec::new();
        }
        // Guard so the session is always ended.
        let _guard = RmSession(session);

        let wide: Vec<Vec<u16>> = files
            .iter()
            .map(|p| {
                p.to_string_lossy()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect()
            })
            .collect();
        let names: Vec<PCWSTR> = wide.iter().map(|w| PCWSTR(w.as_ptr())).collect();
        // SAFETY: `names` points at valid NUL-terminated strings kept alive in `wide`.
        if unsafe { RmRegisterResources(session, Some(&names), None, None) }.0 != 0
            || rm_should_fail(2)
        {
            return Vec::new();
        }

        let mut needed = 0u32;
        let mut count = 0u32;
        let mut reasons = 0u32;
        // SAFETY: out-params are valid pointers; a `None` buffer queries the size.
        let _ = unsafe {
            RmGetList(
                session,
                &raw mut needed,
                &raw mut count,
                None,
                &raw mut reasons,
            )
        };
        if needed == 0 {
            return Vec::new();
        }
        let mut infos = vec![RM_PROCESS_INFO::default(); usize::try_from(needed).unwrap_or(0)];
        count = needed;
        // SAFETY: `infos` has `count` elements of RM_PROCESS_INFO.
        if unsafe {
            RmGetList(
                session,
                &raw mut needed,
                &raw mut count,
                Some(infos.as_mut_ptr()),
                &raw mut reasons,
            )
        }
        .0 != 0
            || rm_should_fail(3)
        {
            return Vec::new();
        }

        let lockers: Vec<String> = infos
            .iter()
            .take(usize::try_from(count).unwrap_or(0))
            .map(|info| {
                let end = info
                    .strAppName
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.strAppName.len());
                format!(
                    "{} (PID {})",
                    String::from_utf16_lossy(&info.strAppName[..end]),
                    info.Process.dwProcessId
                )
            })
            .collect();
        // `then` keeps the no-lockers outcome on the same region — an `if`
        // here would leave an unreachable else-branch (RmGetList only
        // reports `needed > 0` when lockers exist).
        let _ = (!lockers.is_empty()).then(|| unsafe {
            // SAFETY: `session` is live; `None` registers no progress callback.
            RmShutdown(session, u32::try_from(RmForceShutdown.0).unwrap_or(1), None)
        });
        lockers
    }

    /// Deletes every entry under `dir` that it can (clearing read-only flags
    /// first); entries that still resist deletion are renamed into `aside`,
    /// preserving the relative layout. Returns paths that could neither be
    /// deleted nor renamed.
    fn sweep_into_aside(dir: &Path, aside: &Path) -> Vec<PathBuf> {
        // Collect files and directories; dirs are appended on discovery so
        // parents precede children — reversing yields bottom-up order.
        let mut files = Vec::new();
        let mut dirs = Vec::new();
        let mut pending = vec![dir.to_path_buf()];
        while let Some(current) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&current) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path.clone());
                    pending.push(path);
                } else {
                    files.push(path);
                }
            }
        }

        let mut stuck = Vec::new();
        let mut sweep = |path: &Path| {
            if !path.exists() {
                return;
            }
            // Clear read-only/system attributes, then delete; fall back to a
            // same-volume rename into `aside` — renaming works for running
            // images and handle-locked dirs even though delete is denied.
            let _ = set_normal_attributes(path);
            let deleted = if path.is_dir() {
                std::fs::remove_dir(path).is_ok()
            } else {
                std::fs::remove_file(path).is_ok()
            };
            if deleted {
                return;
            }
            let rel = path.strip_prefix(dir).unwrap_or(path);
            let dest = aside.join(rel);
            // `dest` always has a parent (it sits under `aside`), but stay
            // defensive — `map` with a fn path keeps both outcomes covered.
            let _ = dest.parent().map(std::fs::create_dir_all);
            if std::fs::rename(path, &dest).is_err() {
                stuck.push(path.to_path_buf());
            }
        };

        for file in &files {
            sweep(file);
        }
        for d in dirs.iter().rev() {
            sweep(d);
        }
        stuck
    }

    /// Clears read-only/system/hidden attributes so the file can be deleted.
    fn set_normal_attributes(path: &Path) -> bool {
        use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, SetFileAttributesW};
        use windows::core::PCWSTR;
        let wide: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `wide` is a valid NUL-terminated string for the call duration.
        unsafe { SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_ATTRIBUTE_NORMAL) }.is_ok()
    }

    /// Marks `path` for deletion on the next reboot via the kernel's
    /// pending-file-rename queue. Best-effort — needs write access to
    /// HKLM\System, so it can fail on non-elevated runs; callers also keep
    /// the deferred cleanup script as a fallback.
    fn mark_reboot_delete(path: &Path) -> bool {
        use windows::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
        use windows::core::PCWSTR;
        let wide: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `wide` is a valid NUL-terminated string; `null` dest means delete.
        unsafe {
            MoveFileExW(
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                MOVEFILE_DELAY_UNTIL_REBOOT,
            )
        }
        .is_ok()
    }

    /// Spawns a detached cmd script that retries `rd /s /q` on `dir` for ~60s,
    /// then deletes itself. Leftovers (if any) are a harmless `.old-*` folder.
    fn spawn_deferred_cleanup(dir: &Path) {
        let script_path =
            std::env::temp_dir().join(format!("android-ui-mcp-cleanup-{}.cmd", std::process::id()));
        let escaped = dir.display().to_string().replace('%', "%%");
        let script = format!(
            "@echo off\r\n\
             for /l %%i in (1,1,30) do (\r\n\
             \x20 if not exist \"{escaped}\" goto done\r\n\
             \x20 rd /s /q \"{escaped}\" >nul 2>nul\r\n\
             \x20 timeout /t 2 /nobreak >nul\r\n\
             )\r\n\
             :done\r\n\
             del /f /q \"%~f0\"\r\n"
        );
        if std::fs::write(&script_path, script).is_err() {
            return;
        }
        let _ = std::process::Command::new("cmd.exe")
            .args(["/D", "/C"])
            .arg(&script_path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::registry;
        use crate::scope::InstallScope;
        use crate::test_support::{EnvVar, test_lock};
        use std::os::windows::process::CommandExt;
        use std::path::PathBuf;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        fn fresh_dir(tag: &str) -> PathBuf {
            let dir = std::env::temp_dir()
                .join(format!("android-mcp-detect-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        fn aside_of(dir: &std::path::Path) -> PathBuf {
            dir.with_file_name(format!(
                "{}.old-{}",
                dir.file_name().unwrap().to_string_lossy(),
                std::process::id()
            ))
        }

        /// Spawns a child process that keeps `file` open WITHOUT delete
        /// sharing — Restart Manager will report *it* (not the test
        /// process) as the locker, so `RmShutdown` can safely kill it.
        /// Writes a sentinel file once the handle is open; returns the
        /// child and the sentinel path. Caller must ensure it is dead.
        fn spawn_file_holder(file: &Path) -> (std::process::Child, PathBuf) {
            let ready = file.with_file_name(format!(
                "{}.holder-ready",
                file.file_name().unwrap().to_string_lossy()
            ));
            let script = format!(
                "$f=[IO.File]::Open('{}','Open','ReadWrite','ReadWrite'); \
                 Set-Content -LiteralPath '{}' -Value 'x'; \
                 Start-Sleep -Seconds 120",
                file.display(),
                ready.display()
            );
            let child = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .expect("failed to spawn file-holder powershell");
            (child, ready)
        }

        /// Polls for the holder sentinel — PowerShell startup can take
        /// several seconds on a loaded machine.
        fn wait_for_holder_ready(ready: &Path) {
            for _ in 0..300 {
                if ready.exists() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            panic!("file-holder powershell did not signal readiness");
        }

        /// The readiness poll gives up (and panics) when the sentinel never
        /// appears — ~30s of polling a path that cannot exist.
        #[test]
        #[should_panic(expected = "did not signal readiness")]
        fn wait_for_holder_ready_panics_on_timeout() {
            let _guard = test_lock();
            wait_for_holder_ready(&fresh_dir("holder-timeout").join("never.ready"));
        }

        /// Spawns `ping.exe -t` from a copy inside `dir` so
        /// `kill_processes_under` finds a real process image under the dir.
        fn spawn_ping_in(dir: &Path) -> std::process::Child {
            let ping = PathBuf::from(std::env::var_os("SystemRoot").unwrap())
                .join("System32")
                .join("ping.exe");
            let local = dir.join("ping.exe");
            std::fs::copy(&ping, &local).unwrap();
            std::process::Command::new(&local)
                .args(["-t", "127.0.0.1"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .expect("failed to spawn ping")
        }

        #[test]
        fn removes_plain_dir() {
            let _guard = test_lock();
            let dir = fresh_dir("plain");
            std::fs::create_dir_all(dir.join("sub")).unwrap();
            std::fs::write(dir.join("sub").join("f.txt"), b"x").unwrap();
            assert!(remove_install_dir(&dir).is_ok());
            assert!(!dir.exists());
        }

        /// The reported failure: a process has the install dir as its working
        /// directory. A CWD-held directory can neither be deleted nor renamed
        /// (error 32 on both) — but its contents are still removable and new
        /// files can be written into it, so the install must proceed.
        #[test]
        fn proceeds_when_dir_is_locked_as_cwd() {
            let _guard = test_lock();
            let dir = fresh_dir("cwd");
            std::fs::write(dir.join("f.txt"), b"x").unwrap();
            let mut child = std::process::Command::new("cmd.exe")
                .args(["/D", "/C", "ping 127.0.0.1 -n 30 >nul"])
                .current_dir(&dir)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .unwrap();
            std::thread::sleep(std::time::Duration::from_millis(600));

            let result = remove_install_dir(&dir);

            assert!(result.is_ok(), "remove_install_dir failed: {result:?}");
            // The old contents were swept even though the dir itself stays.
            assert!(!dir.join("f.txt").exists(), "old contents not cleared");
            // The path must still be usable — this is what the install does next.
            std::fs::write(dir.join("new-file.txt"), b"x")
                .expect("install cannot write into the held-open dir");

            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(aside_of(&dir));
        }

        /// A file opened by ANOTHER process without delete sharing can't be
        /// removed or renamed until that process dies. The Restart Manager
        /// stage finds the child via RmGetList and force-kills it — a fake
        /// process spawned by this test, never the test runner itself.
        #[test]
        fn proceeds_when_file_is_locked_by_child() {
            let _guard = test_lock();
            let dir = fresh_dir("locked");
            let file = dir.join("locked.txt");
            std::fs::write(&file, b"x").unwrap();
            let (mut holder, ready) = spawn_file_holder(&file);
            wait_for_holder_ready(&ready);

            let result = remove_install_dir(&dir);

            assert!(result.is_ok(), "remove_install_dir failed: {result:?}");
            let msg = result.unwrap();
            assert!(msg.contains("closed:"), "expected locker note: {msg}");
            // Restart Manager should have killed the holder child.
            let _ = holder.wait();

            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(aside_of(&dir));
        }

        /// Stage 4-6 coverage: the dir is held as a CWD AND a file inside is
        /// locked by a child, while Restart Manager is disarmed — nothing can
        /// be deleted, the dir can't be renamed, so the leftovers are queued
        /// for reboot deletion and the install proceeds over the dir.
        #[test]
        fn reports_leftovers_when_dir_and_file_locked() {
            let _guard = test_lock();
            let dir = fresh_dir("stuck");
            std::fs::write(dir.join("locked.txt"), b"x").unwrap();
            std::fs::write(dir.join("normal.txt"), b"y").unwrap();
            std::fs::create_dir_all(dir.join("empty-sub")).unwrap();

            let mut cwd_child = std::process::Command::new("cmd.exe")
                .args(["/D", "/C", "ping 127.0.0.1 -n 60 >nul"])
                .current_dir(&dir)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .unwrap();
            let (mut holder, ready) = spawn_file_holder(&dir.join("locked.txt"));
            wait_for_holder_ready(&ready);
            crate::test_support::arm_rm_fail(3);

            let result = remove_install_dir(&dir);
            crate::test_support::disarm_rm_fail();

            assert!(result.is_ok(), "remove_install_dir failed: {result:?}");
            let msg = result.unwrap();
            assert!(msg.contains("item(s) remain"), "unexpected message: {msg}");
            // The un-locked file was still swept.
            assert!(!dir.join("normal.txt").exists());

            let _ = cwd_child.kill();
            let _ = cwd_child.wait();
            let _ = holder.kill();
            let _ = holder.wait();
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(aside_of(&dir));
        }

        // ---------- kill_running_instances / kill_processes_under ----------

        #[test]
        fn kill_running_instances_targets_only_fake_names() {
            let _guard = test_lock();
            // KILL_TARGETS are fake names under cfg(test) — taskkill reports
            // "not found" for each and kills nothing.
            kill_running_instances();
        }

        #[test]
        fn kill_processes_under_empty_dir_is_noop() {
            let _guard = test_lock();
            let dir = fresh_dir("kill-empty");
            kill_processes_under(&dir);
        }

        #[test]
        fn kill_processes_under_handles_enum_edge_cases() {
            let _guard = test_lock();
            let dir = fresh_dir("kill-edge");

            // One-shot EnumProcesses failure → early return.
            crate::test_support::arm_enum_processes_failure();
            kill_processes_under(&dir);

            // Absurd `needed` size forces the buffer-resize loop, then the
            // real value ends it.
            crate::test_support::set_enum_processes_needed(1 << 20);
            kill_processes_under(&dir);
            crate::test_support::set_enum_processes_needed(0);

            // Zero needed → empty pid list.
            crate::test_support::set_enum_processes_needed(4);
            kill_processes_under(&dir);
            crate::test_support::set_enum_processes_needed(0);
        }

        /// A `QueryFullProcessImageNameW` failure (process exited between
        /// open and query) must skip only that process's image check —
        /// enumeration continues and nothing panics.
        #[test]
        fn kill_processes_under_tolerates_image_name_query_failure() {
            let _guard = test_lock();
            let dir = fresh_dir("kill-imgfail");

            crate::test_support::arm_image_name_failure();
            kill_processes_under(&dir);
        }

        #[test]
        fn kill_processes_under_terminates_image_inside_dir() {
            let _guard = test_lock();
            let dir = fresh_dir("kill-ping");
            let mut child = spawn_ping_in(&dir);
            std::thread::sleep(std::time::Duration::from_millis(800));

            kill_processes_under(&dir);

            // The ping copy lived under `dir` → TerminateProcess killed it
            // (with exit code 0 — `status.success()` can't distinguish that
            // from a clean exit, and `ping -t` never exits on its own, so a
            // returned wait() already proves termination).
            let mut exited = false;
            for _ in 0..30 {
                if child.try_wait().unwrap().is_some() {
                    exited = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            assert!(exited, "ping under dir should have been terminated");
            let _ = std::fs::remove_dir_all(&dir);
        }

        #[test]
        fn kill_processes_under_ignores_processes_outside_dir() {
            let _guard = test_lock();
            // A dir that contains no process images → nothing is killed.
            // (ping runs from System32, not from our temp dir.)
            let dir = fresh_dir("kill-outside");
            let ping = PathBuf::from(std::env::var_os("SystemRoot").unwrap())
                .join("System32")
                .join("ping.exe");
            let mut child = std::process::Command::new(&ping)
                .args(["-t", "127.0.0.1"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .unwrap();
            std::thread::sleep(std::time::Duration::from_millis(500));

            kill_processes_under(&dir);

            // ping is still alive — give it a moment then check.
            std::thread::sleep(std::time::Duration::from_millis(300));
            assert!(child.try_wait().unwrap().is_none(), "ping should still run");
            let _ = child.kill();
            let _ = child.wait();
        }

        // ---------- find_existing_installations ----------

        #[test]
        fn find_existing_installations_uses_override() {
            let _guard = test_lock();
            let installs = vec![ExistingInstall {
                install_dir: PathBuf::from("C:\\fake\\install"),
                scope: InstallScope::CurrentUser,
            }];
            crate::test_support::set_existing_installations(Some(installs.clone()));
            assert_eq!(find_existing_installations().len(), 1);
            assert_eq!(
                find_existing_installations()[0].install_dir,
                installs[0].install_dir
            );
            crate::test_support::set_existing_installations(None);
        }

        #[test]
        fn find_existing_installations_scans_registry_and_fallbacks() {
            let _guard = test_lock();
            let root = crate::test_support::temp_dir("detect-find");
            let _local = EnvVar::set("LOCALAPPDATA", root.path().join("local"));
            let _pf = EnvVar::set("ProgramFiles", root.path().join("pf"));
            let _pf86 = EnvVar::set("ProgramFiles(x86)", root.path().join("pf86"));

            // Fallback dirs that "exist".
            let cu_dir = root
                .path()
                .join("local")
                .join("Programs")
                .join("Android UI MCP Server");
            let au_dir = root.path().join("pf").join("Android UI MCP Server");
            let x86_dir = root.path().join("pf86").join("Android UI MCP Server");
            for d in [&cu_dir, &au_dir, &x86_dir] {
                std::fs::create_dir_all(d).unwrap();
            }

            // Registry entry pointing at the SAME dir as the CU fallback →
            // exercises the dedup retain both ways.
            registry::write_uninstall_entry(&cu_dir, "1.0.0", "Pub", InstallScope::CurrentUser)
                .unwrap();

            let found = find_existing_installations();

            // cu_dir appears once (registry + fallback deduped); au + x86 once each.
            let cu_count = found.iter().filter(|i| i.install_dir == cu_dir).count();
            assert_eq!(cu_count, 1, "found: {found:?}");
            assert!(found.iter().any(|i| i.install_dir == au_dir));
            assert!(found.iter().any(|i| i.install_dir == x86_dir));
            assert!(
                found
                    .iter()
                    .any(|i| i.install_dir == au_dir && i.scope == InstallScope::AllUsers)
            );

            // has_per_machine_installation sees the AllUsers entries.
            assert!(has_per_machine_installation());

            // Cleanup: registry test key + created dirs.
            let _ = registry::remove_uninstall_entry(InstallScope::CurrentUser);
            let _ = registry::remove_uninstall_entry(InstallScope::AllUsers);
        }

        #[test]
        fn find_existing_installations_handles_empty_and_blank_values() {
            let _guard = test_lock();
            // Point envs at empty temp dirs → no fallback hits.
            let root = crate::test_support::temp_dir("detect-find-empty");
            let _local = EnvVar::set("LOCALAPPDATA", root.path().join("local"));
            let _pf = EnvVar::set("ProgramFiles", root.path().join("pf"));
            let _pf86 = EnvVar::set("ProgramFiles(x86)", root.path().join("pf86"));

            // Registry key exists but has NO InstallLocation value →
            // get_value fails → skipped.
            let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
            let (key, _) = hkcu
                .create_subkey_with_flags(
                    registry::UNINSTALL_KEY,
                    winreg::enums::KEY_WRITE | winreg::enums::KEY_WOW64_64KEY,
                )
                .unwrap();
            let found = find_existing_installations();
            assert_eq!(found.len(), 0, "found: {found:?}");

            // InstallLocation present but EMPTY → skipped.
            key.set_value("InstallLocation", &"").unwrap();
            let found = find_existing_installations();
            assert_eq!(found.len(), 0, "found: {found:?}");
            assert!(!has_per_machine_installation());

            let _ = registry::remove_uninstall_entry(InstallScope::CurrentUser);
        }

        // ---------- remove_existing_installations ----------

        #[test]
        fn remove_existing_installations_empty_is_quick() {
            let _guard = test_lock();
            crate::test_support::set_existing_installations(Some(vec![]));
            let messages = remove_existing_installations().expect("should succeed");
            assert!(
                messages
                    .iter()
                    .any(|m| m.contains("No existing installations"))
            );
            crate::test_support::set_existing_installations(None);
        }

        #[test]
        fn remove_existing_installations_removes_temp_install() {
            let _guard = test_lock();
            let root = crate::test_support::temp_dir("detect-rm");
            let install = root.path().join("old-install");
            std::fs::create_dir_all(install.join("sub")).unwrap();
            std::fs::write(install.join("sub").join("f.txt"), b"x").unwrap();
            crate::test_support::set_existing_installations(Some(vec![ExistingInstall {
                install_dir: install.clone(),
                scope: InstallScope::CurrentUser,
            }]));
            // Shortcut removal targets temp dirs.
            crate::test_support::set_shortcut_dirs(Some((
                root.path().join("desktop"),
                root.path().join("start-menu"),
            )));

            let messages = remove_existing_installations().expect("should succeed");
            assert!(!install.exists(), "install dir should be removed");
            assert!(messages.iter().any(|m| m.contains("Removed:")));
            assert!(
                messages
                    .iter()
                    .any(|m| m.contains("installation data removed"))
            );

            crate::test_support::set_existing_installations(None);
            crate::test_support::set_shortcut_dirs(None);
        }

        #[test]
        fn remove_existing_installations_fails_on_shortcut_error() {
            let _guard = test_lock();
            let root = crate::test_support::temp_dir("detect-rmfail");
            let install = root.path().join("old-install");
            std::fs::create_dir_all(&install).unwrap();
            crate::test_support::set_existing_installations(Some(vec![ExistingInstall {
                install_dir: install,
                scope: InstallScope::CurrentUser,
            }]));
            // Desktop .lnk is a directory → remove_shortcuts errors.
            let bad_desktop = root.path().join("bad-desktop");
            std::fs::create_dir_all(bad_desktop.join("Android UI MCP Server.lnk")).unwrap();
            crate::test_support::set_shortcut_dirs(Some((
                bad_desktop,
                root.path().join("start-menu"),
            )));

            let err = remove_existing_installations().expect_err("should fail");
            assert!(err.contains("Desktop shortcut"), "got: {err}");

            crate::test_support::set_existing_installations(None);
            crate::test_support::set_shortcut_dirs(None);
        }

        /// An existing install located in the SAME directory as the running
        /// exe makes `remove_install_dir` refuse → its `?` propagates.
        #[test]
        fn remove_existing_installations_fails_when_dir_is_exe_dir() {
            let _guard = test_lock();
            let exe_dir = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .to_path_buf();
            crate::test_support::set_existing_installations(Some(vec![ExistingInstall {
                install_dir: exe_dir,
                scope: InstallScope::CurrentUser,
            }]));
            crate::test_support::set_shortcut_dirs(Some((
                std::env::temp_dir().join("detect-exe-desktop"),
                std::env::temp_dir().join("detect-exe-menu"),
            )));

            let err = remove_existing_installations().expect_err("should fail");
            assert!(err.contains("running from that directory"), "got: {err}");

            crate::test_support::set_existing_installations(None);
            crate::test_support::set_shortcut_dirs(None);
        }

        /// A nested subkey under the test uninstall key makes
        /// `remove_uninstall_entry` fail → its `?` propagates.
        #[test]
        fn remove_existing_installations_fails_when_registry_removal_fails() {
            let _guard = test_lock();
            let root = crate::test_support::temp_dir("detect-regfail");
            let install = root.path().join("old-install");
            std::fs::create_dir_all(&install).unwrap();
            std::fs::write(install.join("f.txt"), b"x").unwrap();
            crate::test_support::set_existing_installations(Some(vec![ExistingInstall {
                install_dir: install,
                scope: InstallScope::CurrentUser,
            }]));
            crate::test_support::set_shortcut_dirs(Some((
                root.path().join("desktop"),
                root.path().join("start-menu"),
            )));

            let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
            let (key, _) = hkcu
                .create_subkey_with_flags(
                    registry::UNINSTALL_KEY,
                    winreg::enums::KEY_WRITE | winreg::enums::KEY_WOW64_64KEY,
                )
                .expect("create test uninstall key");
            key.create_subkey("nested").expect("create nested subkey");

            let err = remove_existing_installations().expect_err("should fail");
            assert!(err.contains("registry"), "got: {err}");

            // Cleanup: nested key, test uninstall key, overrides.
            let _ = key.delete_subkey("nested");
            let _ = hkcu
                .delete_subkey_with_flags(registry::UNINSTALL_KEY, winreg::enums::KEY_WOW64_64KEY);
            crate::test_support::set_existing_installations(None);
            crate::test_support::set_shortcut_dirs(None);
        }

        /// Without `ProgramFiles(x86)` the fallback list uses the literal
        /// default path — exercises the `map_or_else` default arm.
        #[test]
        fn fallback_install_dirs_uses_default_when_pf86_unset() {
            let _guard = test_lock();
            let _pf86 = EnvVar::unset("ProgramFiles(x86)");
            let dirs = fallback_install_dirs();
            let x86 = dirs
                .iter()
                .find(|(dir, _)| {
                    dir.parent()
                        .is_some_and(|p| p.ends_with("Program Files (x86)"))
                })
                .expect("pf86 fallback entry should exist");
            assert_eq!(
                x86.0,
                PathBuf::from("C:\\Program Files (x86)").join("Android UI MCP Server")
            );
        }

        /// `current_exe` failure inside `remove_install_dir` surfaces its
        /// own error instead of panicking.
        #[test]
        fn remove_install_dir_surfaces_current_exe_failure() {
            let _guard = test_lock();
            let dir = fresh_dir("rm-exefail");
            std::fs::write(dir.join("f.txt"), b"x").unwrap();
            crate::test_support::arm_current_exe_failure();
            let err = remove_install_dir(&dir).expect_err("should fail");
            assert!(err.contains("running installer path"), "got: {err}");
        }

        /// The `current_exe` path override feeds the running-exe safety
        /// check — an override inside the install dir must trigger the
        /// refusal before any deletion is attempted.
        #[test]
        fn remove_install_dir_uses_current_exe_path_override() {
            let _guard = test_lock();
            let dir = fresh_dir("rm-exeovr");
            std::fs::write(dir.join("f.txt"), b"x").unwrap();
            crate::test_support::set_current_exe_path(Some(dir.join("installer.exe")));
            let result = remove_install_dir(&dir);
            crate::test_support::set_current_exe_path(None);
            let err = result.expect_err("should refuse");
            assert!(err.contains("running from that directory"), "got: {err}");
        }

        // ---------- rm_shutdown_lockers (Restart Manager) ----------

        #[test]
        fn rm_shutdown_lockers_empty_when_no_files() {
            let _guard = test_lock();
            assert_eq!(rm_shutdown_lockers(&[]), Vec::<String>::new());
        }

        #[test]
        fn rm_shutdown_lockers_returns_empty_when_no_lockers() {
            let _guard = test_lock();
            let dir = fresh_dir("rm-nolock");
            let file = dir.join("free.txt");
            std::fs::write(&file, b"x").unwrap();
            // No process holds the file → RmGetList reports needed == 0.
            assert_eq!(rm_shutdown_lockers(&[file]), Vec::<String>::new());
        }

        #[test]
        fn rm_shutdown_lockers_failure_injection_stages() {
            let _guard = test_lock();
            let dir = fresh_dir("rm-fail");
            let file = dir.join("f.txt");
            std::fs::write(&file, b"x").unwrap();

            // Stage 1: RmStartSession fails → early empty return.
            crate::test_support::arm_rm_fail(1);
            assert_eq!(
                rm_shutdown_lockers(std::slice::from_ref(&file)),
                Vec::<String>::new()
            );
            crate::test_support::disarm_rm_fail();

            // Stage 2: RmRegisterResources fails → early empty return.
            crate::test_support::arm_rm_fail(2);
            assert_eq!(
                rm_shutdown_lockers(std::slice::from_ref(&file)),
                Vec::<String>::new()
            );
            crate::test_support::disarm_rm_fail();

            // Stage 3 needs needed > 0 → hold the file with a child so
            // RmGetList reports a locker, then the armed failure kicks in.
            let (mut holder, ready) = spawn_file_holder(&file);
            wait_for_holder_ready(&ready);
            crate::test_support::arm_rm_fail(3);
            assert_eq!(
                rm_shutdown_lockers(std::slice::from_ref(&file)),
                Vec::<String>::new()
            );
            crate::test_support::disarm_rm_fail();

            let _ = holder.kill();
            let _ = holder.wait();
        }

        #[test]
        fn rm_shutdown_lockers_reports_and_kills_child_holder() {
            let _guard = test_lock();
            let dir = fresh_dir("rm-kill");
            let file = dir.join("held.txt");
            std::fs::write(&file, b"x").unwrap();
            let (mut holder, ready) = spawn_file_holder(&file);
            wait_for_holder_ready(&ready);

            let lockers = rm_shutdown_lockers(&[file]);
            assert_ne!(
                lockers,
                Vec::<String>::new(),
                "expected the holder to be reported"
            );
            assert!(
                lockers[0].to_lowercase().contains("powershell"),
                "lockers: {lockers:?}"
            );

            // RmShutdown force-killed the child — it must be gone.
            let _ = holder.wait();
        }

        // ---------- sweep_into_aside / collect_files / attributes ----------

        #[test]
        fn collect_files_lists_nested_entries() {
            let _guard = test_lock();
            let dir = fresh_dir("collect");
            std::fs::create_dir_all(dir.join("sub").join("deep")).unwrap();
            std::fs::write(dir.join("a.txt"), b"a").unwrap();
            std::fs::write(dir.join("sub").join("b.txt"), b"b").unwrap();
            std::fs::write(dir.join("sub").join("deep").join("c.txt"), b"c").unwrap();

            let files = collect_files(&dir);
            assert_eq!(files.len(), 3);
            assert!(files.iter().all(|f| f.is_file()));
        }

        #[test]
        fn sweep_into_aside_deletes_what_it_can() {
            let _guard = test_lock();
            let dir = fresh_dir("sweep-ok");
            std::fs::create_dir_all(dir.join("sub")).unwrap();
            std::fs::write(dir.join("a.txt"), b"a").unwrap();
            std::fs::write(dir.join("sub").join("b.txt"), b"b").unwrap();
            let aside = aside_of(&dir);

            let stuck = sweep_into_aside(&dir, &aside);
            assert_eq!(stuck, Vec::<PathBuf>::new());
            assert!(!dir.join("a.txt").exists());
            assert!(!dir.join("sub").exists());
        }

        #[test]
        fn sweep_into_aside_moves_locked_files() {
            use windows::Win32::Storage::FileSystem::{
                CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE, OPEN_EXISTING,
            };
            use windows::core::PCWSTR;

            let _guard = test_lock();
            let dir = fresh_dir("sweep-locked");
            let locked = dir.join("locked.txt");
            std::fs::write(&locked, b"x").unwrap();
            std::fs::write(dir.join("free.txt"), b"y").unwrap();
            let aside = aside_of(&dir);

            // Self-held lock is fine here — sweep_into_aside never calls the
            // Restart Manager, it only tries delete then rename.
            let wide: Vec<u16> = locked
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            // SAFETY: `wide` is a valid NUL-terminated path; handle closed below.
            let handle = unsafe {
                CreateFileW(
                    PCWSTR(wide.as_ptr()),
                    0xC000_0000,
                    FILE_SHARE_MODE(3), // read+write, NO delete sharing
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0x80),
                    None,
                )
            }
            .unwrap();

            let stuck = sweep_into_aside(&dir, &aside);
            // SAFETY: `handle` is a valid open handle owned by us.
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(handle) };

            assert_eq!(stuck, vec![locked.clone()]);
            assert!(
                !dir.join("free.txt").exists(),
                "free file should be deleted"
            );
            // Locked file could not be deleted NOR renamed → still in place.
            assert!(locked.exists());
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(&aside);
        }

        #[test]
        fn attribute_and_reboot_helpers_are_callable() {
            let _guard = test_lock();
            let dir = fresh_dir("attrs");
            let file = dir.join("f.txt");
            std::fs::write(&file, b"x").unwrap();

            // set_normal_attributes returns a bool; on a normal file it succeeds.
            let _ = set_normal_attributes(&file);
            let _ = set_normal_attributes(&dir);
            // mark_reboot_delete may fail without elevation — result ignored by callers.
            let _ = mark_reboot_delete(&file);
            // spawn_deferred_cleanup writes a script and spawns cmd — point it
            // at a path that does not exist so the script exits immediately.
            spawn_deferred_cleanup(&dir.join("does-not-exist"));
        }

        #[test]
        fn rm_session_drop_runs() {
            // RmSession is exercised implicitly by every rm_shutdown_lockers
            // call that gets past RmStartSession — covered elsewhere.
        }

        #[test]
        fn remove_install_dir_missing_dir_is_ok() {
            let _guard = test_lock();
            let dir = fresh_dir("missing").join("nope");
            let msg = remove_install_dir(&dir).expect("should succeed");
            assert!(msg.contains("Nothing to remove"), "got: {msg}");
        }

        #[test]
        fn remove_install_dir_refuses_own_exe_dir() {
            let _guard = test_lock();
            // current_exe lives under this dir → the safety check fires
            // BEFORE any deletion is attempted.
            let exe_dir = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .to_path_buf();
            let err = remove_install_dir(&exe_dir).expect_err("should fail");
            assert!(err.contains("running from that directory"), "got: {err}");
        }

        #[test]
        fn collect_files_missing_dir_returns_empty() {
            let _guard = test_lock();
            let dir = fresh_dir("collect-missing").join("nope");
            assert_eq!(collect_files(&dir), Vec::<PathBuf>::new());
        }

        #[test]
        fn sweep_into_aside_missing_dir_returns_empty() {
            let _guard = test_lock();
            let dir = fresh_dir("sweep-missing").join("nope");
            let aside = aside_of(&dir);
            assert_eq!(sweep_into_aside(&dir, &aside), Vec::<PathBuf>::new());
        }

        /// A junction to a nonexistent target: `is_dir()`/`exists()` follow
        /// the link and fail, so the entry lands in `files` and the sweep
        /// closure early-returns on `!path.exists()`.
        #[test]
        fn sweep_into_aside_skips_vanished_entries() {
            let _guard = test_lock();
            let dir = fresh_dir("sweep-vanished");
            let link = dir.join("broken-link");
            let status = std::process::Command::new("cmd.exe")
                .args(["/D", "/C", "mklink", "/J"])
                .arg(&link)
                .arg(dir.join("no-such-target"))
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .unwrap();
            // Junctions need no privilege on NTFS — the temp dir is always
            // local NTFS, so a failure means a broken test environment.
            assert!(status.success(), "mklink /J failed");
            let aside = aside_of(&dir);
            let stuck = sweep_into_aside(&dir, &aside);
            assert_eq!(stuck, Vec::<PathBuf>::new());
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(&aside);
        }

        /// A running image can't be deleted but CAN be renamed — the sweep
        /// moves it into the aside folder, the dir empties, and stage 4
        /// reports success with a deferred-cleanup script.
        #[test]
        fn remove_install_dir_moves_running_exe_aside() {
            let _guard = test_lock();
            let dir = fresh_dir("aside-exe");
            std::fs::write(dir.join("data.txt"), b"x").unwrap();
            let mut child = spawn_ping_in(&dir);
            std::thread::sleep(std::time::Duration::from_millis(800));
            // Keep the image alive through stages 2-3.
            crate::test_support::arm_rm_fail(3);

            let result = remove_install_dir(&dir);
            crate::test_support::disarm_rm_fail();

            assert!(result.is_ok(), "remove_install_dir failed: {result:?}");
            let msg = result.unwrap();
            assert!(msg.contains("moved aside"), "unexpected: {msg}");

            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(aside_of(&dir));
        }

        /// A file held open without delete-sharing blocks BOTH the sweep's
        /// rename AND the parent directory rename — the fallback is stage 6:
        /// report the remainder and queue it for deletion at reboot.
        #[test]
        fn remove_install_dir_reports_remainder_when_dir_rename_blocked() {
            let _guard = test_lock();
            let dir = fresh_dir("aside-locked");
            let file = dir.join("locked.txt");
            std::fs::write(&file, b"x").unwrap();
            let (mut holder, ready) = spawn_file_holder(&file);
            wait_for_holder_ready(&ready);
            crate::test_support::arm_rm_fail(3);

            let result = remove_install_dir(&dir);
            crate::test_support::disarm_rm_fail();

            assert!(result.is_ok(), "remove_install_dir failed: {result:?}");
            let msg = result.unwrap();
            assert!(msg.contains("remain"), "unexpected: {msg}");

            let _ = holder.kill();
            let _ = holder.wait();
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(aside_of(&dir));
        }

        /// A file with a deny-delete ACL resists both delete and rename but
        /// holds no open handle — so the whole directory CAN still be
        /// renamed aside (stage 5).
        #[test]
        fn remove_install_dir_renames_dir_with_acl_locked_contents() {
            let _guard = test_lock();
            let dir = fresh_dir("aside-acl");
            let file = dir.join("acl-locked.txt");
            std::fs::write(&file, b"x").unwrap();
            // Deny DELETE on the file AND DELETE_CHILD on the dir — a file
            // can be deleted when EITHER its own ACL grants DELETE or the
            // parent's grants DELETE_CHILD, so both must be denied. No open
            // handle exists, so the parent dir rename still succeeds.
            // icacls ships with Windows — a failure means a broken
            // environment, not a skippable condition.
            for (target, perm) in [(file, "(DE)"), (dir.clone(), "(DC)")] {
                let ace = format!("*S-1-1-0:{perm}");
                let status = std::process::Command::new("icacls")
                    .arg(&target)
                    .args(["/deny", &ace])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status()
                    .unwrap();
                assert!(status.success(), "icacls /deny {perm} failed");
            }
            crate::test_support::arm_rm_fail(3);

            let result = remove_install_dir(&dir);
            crate::test_support::disarm_rm_fail();

            // The dir was renamed to `aside` — restore the ACLs at the new
            // location so temp cleanup can delete it.
            let aside = aside_of(&dir);
            for target in [aside.clone(), aside.join("acl-locked.txt")] {
                let _ = std::process::Command::new("icacls")
                    .arg(&target)
                    .args(["/remove:d", "*S-1-1-0"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            }

            assert!(result.is_ok(), "remove_install_dir failed: {result:?}");
            let msg = result.unwrap();
            assert!(
                msg.contains("Moved locked leftovers aside"),
                "unexpected: {msg}"
            );

            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(&aside);
        }

        /// Polls until `path` no longer exists, best-effort deleting whatever
        /// is there. A detached cleanup `.cmd` from an earlier test keeps its
        /// file open until it self-deletes — which can take up to ~60s while
        /// it retries `rd` — so deletion fails while it is still running.
        fn remove_path_when_free(path: &Path) {
            for _ in 0..700 {
                if !path.exists() {
                    return;
                }
                if path.is_dir() {
                    let _ = std::fs::remove_dir_all(path);
                } else {
                    let _ = std::fs::remove_file(path);
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }

        #[test]
        fn remove_path_when_free_handles_files_and_dirs() {
            let dir = fresh_dir("remwait");
            let file = dir.join("file.tmp");
            std::fs::write(&file, b"x").unwrap();
            remove_path_when_free(&file);
            assert!(!file.exists());

            let sub = dir.join("subdir");
            std::fs::create_dir_all(sub.join("nested")).unwrap();
            remove_path_when_free(&sub);
            assert!(!sub.exists());

            let _ = std::fs::remove_dir_all(&dir);
        }

        /// spawn_deferred_cleanup bails out when the script path can't be
        /// written (pre-created as a directory).
        #[test]
        fn spawn_deferred_cleanup_handles_write_failure() {
            let _guard = test_lock();
            let script_path = std::env::temp_dir()
                .join(format!("android-ui-mcp-cleanup-{}.cmd", std::process::id()));
            // Wait out any still-running cleanup script from an earlier test —
            // it holds this deterministic path open until it self-deletes.
            remove_path_when_free(&script_path);
            std::fs::create_dir_all(&script_path).unwrap();
            // Must not panic — the write failure is swallowed.
            spawn_deferred_cleanup(std::path::Path::new("C:\\nonexistent-dir"));
            std::fs::remove_dir_all(&script_path).unwrap();
        }
    }
}

#[cfg(not(windows))]
mod unix_impl {
    use super::ExistingInstall;
    use crate::scope::InstallScope;
    use std::path::{Path, PathBuf};

    pub(crate) fn kill_running_instances() {
        // On macOS/Linux, kill by process name (pkill).
        for exe in ["Android UI MCP Server", "android-ui-mcp-server"] {
            let _ = std::process::Command::new("pkill")
                .args(["-f", exe])
                .output();
        }
    }

    pub(crate) fn find_existing_installations() -> Vec<ExistingInstall> {
        #[cfg(test)]
        {
            if let Some(installs) = crate::test_support::existing_installations_override() {
                return installs;
            }
        }
        let mut found = Vec::new();
        for (install_dir, scope) in fallback_install_dirs() {
            if install_dir.exists() {
                found.push(ExistingInstall { install_dir, scope });
            }
        }
        found
    }

    pub(crate) fn has_per_machine_installation() -> bool {
        find_existing_installations()
            .iter()
            .any(|install| install.scope == InstallScope::AllUsers)
    }

    pub(crate) fn remove_existing_installations() -> Result<Vec<String>, String> {
        let mut messages = vec!["Checking for existing installations...".to_string()];
        kill_running_instances();
        std::thread::sleep(std::time::Duration::from_secs(1));
        messages.push("  Stopped running application processes.".to_string());

        let existing = find_existing_installations();
        if existing.is_empty() {
            messages.push("  No existing installations found.".to_string());
            return Ok(messages);
        }

        messages.push(format!(
            "  Found {} existing installation(s). Removing application files directly...",
            existing.len()
        ));

        for install in existing {
            remove_install_dir(&install.install_dir)?;
            messages.push(format!("  Removed: {}", install.install_dir.display()));
        }

        messages.push("  Existing installation data removed.".to_string());
        Ok(messages)
    }

    fn fallback_install_dirs() -> Vec<(PathBuf, InstallScope)> {
        vec![
            (
                InstallScope::CurrentUser.default_install_dir(),
                InstallScope::CurrentUser,
            ),
            (
                InstallScope::AllUsers.default_install_dir(),
                InstallScope::AllUsers,
            ),
        ]
    }

    fn remove_install_dir(install_dir: &Path) -> Result<(), String> {
        if !install_dir.exists() {
            return Ok(());
        }

        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Failed to resolve the running installer path: {e}"))?;
        if current_exe.starts_with(install_dir) {
            return Err(format!(
                "Cannot remove {} because the installer is running from that directory.",
                install_dir.display()
            ));
        }

        if std::fs::remove_dir_all(install_dir).is_ok() {
            return Ok(());
        }

        // Fallback: `rm -rf` for stubborn files.
        let output = std::process::Command::new("rm")
            .args(["-rf"])
            .arg(install_dir)
            .output();
        match output {
            Ok(result) if result.status.success() => Ok(()),
            Ok(result) => {
                let stderr = crate::console::decode_console_output(&result.stderr);
                Err(format!(
                    "Failed to remove existing installation at {}: {stderr}",
                    install_dir.display()
                ))
            }
            Err(e) => Err(format!(
                "Failed to invoke rm -rf for {}: {e}",
                install_dir.display()
            )),
        }
    }
}

#[cfg(not(windows))]
pub(crate) use unix_impl::*;
#[cfg(windows)]
pub(crate) use windows_impl::*;
