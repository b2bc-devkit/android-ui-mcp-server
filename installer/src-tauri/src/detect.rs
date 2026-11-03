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

    pub(crate) fn kill_running_instances() {
        // Kill the main app and any uninstaller instances that might be holding file handles.
        for exe in [
            "Android UI MCP Server.exe",
            "Uninstall Android UI MCP Server.exe",
            // Kept alive by AI client sessions; ours-only name, safe to kill.
            "android-mcp-proxy.exe",
        ] {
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
            if unsafe { EnumProcesses(pids.as_mut_ptr(), capacity, &raw mut needed) }.is_err() {
                return;
            }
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
            if queried.is_ok() {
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

    pub(crate) fn find_existing_installations() -> Vec<ExistingInstall> {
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

    /// Removes an installation directory.
    ///
    /// Returns a human-readable outcome note on success (either "Removed" or
    /// "moved aside"). Errors only when nothing could free the path.
    fn remove_install_dir(install_dir: &Path) -> Result<String, String> {
        if !install_dir.exists() {
            return Ok(format!("Nothing to remove: {}", install_dir.display()));
        }

        let current_exe = std::env::current_exe()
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
            install_dir
                .file_name()
                .map_or_else(|| "install".into(), |n| n.to_string_lossy()),
            std::process::id()
        ));
        let stuck = sweep_into_aside(install_dir, &aside);
        for path in &stuck {
            let _ = mark_reboot_delete(path);
        }
        if std::fs::remove_dir_all(install_dir).is_ok() || !install_dir.exists() {
            if aside.exists() {
                spawn_deferred_cleanup(&aside);
            }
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
            if aside.exists() {
                spawn_deferred_cleanup(&aside);
            }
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
        if unsafe { RmStartSession(&raw mut session, Some(0), PWSTR(key.as_mut_ptr())) } .0 != 0 {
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
        if unsafe { RmRegisterResources(session, Some(&names), None, None) } .0 != 0 {
            return Vec::new();
        }

        let mut needed = 0u32;
        let mut count = 0u32;
        let mut reasons = 0u32;
        // SAFETY: out-params are valid pointers; a `None` buffer queries the size.
        let _ = unsafe {
            RmGetList(session, &raw mut needed, &raw mut count, None, &raw mut reasons)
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
        } .0 != 0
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
        if !lockers.is_empty() {
            // SAFETY: `session` is live; `None` registers no progress callback.
            let _ = unsafe {
                RmShutdown(session, u32::try_from(RmForceShutdown.0).unwrap_or(1), None)
            };
        }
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
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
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
        unsafe { MoveFileExW(PCWSTR(wide.as_ptr()), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) }
            .is_ok()
    }

    /// Spawns a detached cmd script that retries `rd /s /q` on `dir` for ~60s,
    /// then deletes itself. Leftovers (if any) are a harmless `.old-*` folder.
    fn spawn_deferred_cleanup(dir: &Path) {
        let script_path = std::env::temp_dir().join(format!(
            "android-ui-mcp-cleanup-{}.cmd",
            std::process::id()
        ));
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
        use super::remove_install_dir;
        use std::os::windows::process::CommandExt;
        use std::path::PathBuf;

        fn fresh_dir(tag: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!(
                "android-mcp-detect-{tag}-{}",
                std::process::id()
            ));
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

        #[test]
        fn removes_plain_dir() {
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
            let dir = fresh_dir("cwd");
            std::fs::write(dir.join("f.txt"), b"x").unwrap();
            let mut child = std::process::Command::new("cmd.exe")
                .args(["/D", "/C", "ping 127.0.0.1 -n 30 >nul"])
                .current_dir(&dir)
                .creation_flags(0x0800_0000)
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

        /// A file opened without delete sharing can't be removed or renamed.
        /// The installer must still succeed — the file is queued for reboot
        /// deletion and the install proceeds over it.
        #[test]
        fn proceeds_when_file_is_locked() {
            use windows::Win32::Storage::FileSystem::{
                CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE, OPEN_EXISTING,
            };
            use windows::core::PCWSTR;
            let dir = fresh_dir("locked");
            let file = dir.join("locked.txt");
            std::fs::write(&file, b"x").unwrap();
            let wide: Vec<u16> = file
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            // GENERIC_READ|GENERIC_WRITE with read+write sharing but NO
            // delete sharing — the file cannot be deleted or renamed.
            // SAFETY: `wide` is a valid NUL-terminated path; the returned
            // handle is closed below.
            let handle = unsafe {
                CreateFileW(
                    PCWSTR(wide.as_ptr()),
                    0xC000_0000,
                    FILE_SHARE_MODE(3),
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0x80),
                    None,
                )
            }
            .unwrap();

            let result = remove_install_dir(&dir);
            // SAFETY: `handle` is a valid open file handle owned by us.
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(handle) };

            assert!(result.is_ok(), "remove_install_dir failed: {result:?}");
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(aside_of(&dir));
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
