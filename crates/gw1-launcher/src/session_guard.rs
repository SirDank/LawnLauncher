// LawnLauncher — RAII Session Guard & Crash Recovery Sentinel (`data/session_guard.json`)
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// Ensures Official EA `GAME_DATA_DIR` mutations and staged `dinput8.dll` files are always cleaned up
// on normal exit or next boot after crash/power loss.
// SPDX-License-Identifier: GPL-3.0-only

use crate::Result;
use gw1_core::models::{LaunchMode, LAUNCH_MANIFEST_FILENAME};
use gw1_core::paths::write_bytes_atomic;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionGuardRecord {
    pub session_id: String,
    pub mode: LaunchMode,
    pub started_at: String,
    pub game_dir: String,
    pub staged_proxy_dll: bool,
    pub staged_launch_manifest: bool,
    pub mutated_hkcu_game_data_dir: bool,
    pub previous_hkcu_game_data_dir: Option<String>,
    pub escalated_ea_service_restart: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryReport {
    pub recovered: bool,
    pub summary: String,
    pub cleaned_paths: Vec<String>,
}

/// Safe RAII guard that persists `data/session_guard.json` before launch and cleans up
/// environment / proxy files automatically on `Drop` or explicit `finish()`.
pub struct ActiveSessionGuard {
    sentinel_path: PathBuf,
    record: SessionGuardRecord,
    cleaned: bool,
}

impl ActiveSessionGuard {
    pub fn begin(sentinel_path: PathBuf, record: SessionGuardRecord) -> Result<Self> {
        persist_guard_record(&sentinel_path, &record)?;
        Ok(Self {
            sentinel_path,
            record,
            cleaned: false,
        })
    }

    pub fn record(&self) -> &SessionGuardRecord {
        &self.record
    }

    /// Marks that on-demand UAC `EABackgroundService` restart was invoked during this session
    /// and atomically updates `data/session_guard.json`.
    pub fn mark_escalated_ea_service_restart(&mut self) -> Result<()> {
        self.record.escalated_ea_service_restart = true;
        persist_guard_record(&self.sentinel_path, &self.record)
    }

    pub fn finish(self) -> Result<()> {
        self.finish_preserving_proxy(false)
    }

    pub fn finish_preserving_proxy(mut self, preserve_proxy: bool) -> Result<()> {
        if preserve_proxy {
            self.record.staged_proxy_dll = false;
            self.record.staged_launch_manifest = false;
        }
        cleanup_record(&self.record, &self.sentinel_path)?;
        self.cleaned = true;
        Ok(())
    }
}

fn persist_guard_record(sentinel_path: &Path, record: &SessionGuardRecord) -> Result<()> {
    let serialized = serde_json::to_string_pretty(record)?;
    write_bytes_atomic(sentinel_path, serialized.as_bytes())?;
    Ok(())
}

/// Updates an existing `data/session_guard.json` sentinel when the user manually triggers
/// on-demand `EABackgroundService` restart from the Official EA Modded card.
pub fn record_manual_ea_service_restart_in_guard(sentinel_path: &Path) -> Result<()> {
    if !sentinel_path.is_file() {
        return Ok(());
    }
    let raw = fs::read_to_string(sentinel_path)?;
    let mut record: SessionGuardRecord = serde_json::from_str(&raw)?;
    record.escalated_ea_service_restart = true;
    persist_guard_record(sentinel_path, &record)
}

impl Drop for ActiveSessionGuard {
    fn drop(&mut self) {
        if !self.cleaned {
            let _ = cleanup_record(&self.record, &self.sentinel_path);
            self.cleaned = true;
        }
    }
}

/// Runs at application startup to recover from any interrupted previous session
/// (crash, forced termination, or power loss).
pub fn recover_stale_session_on_boot(sentinel_path: &Path) -> Result<RecoveryReport> {
    if !sentinel_path.is_file() {
        return Ok(RecoveryReport {
            recovered: false,
            summary: "Clean boot — no interrupted session sentinel found.".into(),
            cleaned_paths: Vec::new(),
        });
    }

    let parsed = fs::read_to_string(sentinel_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<SessionGuardRecord>(&raw).ok());
    let Some(record) = parsed else {
        let quarantine = sentinel_path.with_extension("json.corrupt");
        if fs::rename(sentinel_path, &quarantine).is_err() {
            let _ = fs::remove_file(sentinel_path);
        }
        return Ok(RecoveryReport {
            recovered: true,
            summary: "Quarantined corrupt session_guard.json from an interrupted session. Run Panic Vanilla Reset if your GW1 folder still has staged files.".into(),
            cleaned_paths: vec![sentinel_path.display().to_string()],
        });
    };

    let cleaned_paths = cleanup_record(&record, sentinel_path)?;
    Ok(RecoveryReport {
        recovered: true,
        summary: format!(
            "Recovered unclean {} session ({}): restored GAME_DATA_DIR and removed stale proxy artifacts.",
            record.mode.display_name(),
            record.session_id
        ),
        cleaned_paths,
    })
}

fn remove_file_with_retry(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    for attempt in 0..10 {
        if fs::remove_file(path).is_ok() {
            return true;
        }
        if !path.is_file() {
            return true;
        }
        if attempt < 9 {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    false
}

fn cleanup_record(record: &SessionGuardRecord, sentinel_path: &Path) -> Result<Vec<String>> {
    let mut cleaned = Vec::new();
    let game_dir = PathBuf::from(&record.game_dir);

    if record.staged_proxy_dll {
        let proxy = game_dir.join("dinput8.dll");
        if remove_file_with_retry(&proxy) {
            cleaned.push(proxy.display().to_string());
        }
    }

    if record.staged_launch_manifest {
        let manifest = game_dir.join(LAUNCH_MANIFEST_FILENAME);
        if remove_file_with_retry(&manifest) {
            cleaned.push(manifest.display().to_string());
        }
    }

    if record.mutated_hkcu_game_data_dir {
        restore_hkcu_game_data_dir(record.previous_hkcu_game_data_dir.as_deref());
        cleaned.push("HKCU\\Environment\\GAME_DATA_DIR".to_string());
    }

    if sentinel_path.is_file() {
        let _ = fs::remove_file(sentinel_path);
    }

    Ok(cleaned)
}

/// Removes `dinput8.dll` and `launch_manifest.json` from `<GameDir>` unconditionally
/// (mandatory before every Official EA launch and during Panic Vanilla Reset).
pub fn unstage_proxy_from_game_dir(game_dir: &Path) -> Result<Vec<String>> {
    let mut removed = Vec::new();
    for file in ["dinput8.dll", LAUNCH_MANIFEST_FILENAME] {
        let p = game_dir.join(file);
        if p.is_file() {
            fs::remove_file(&p)?;
            removed.push(p.display().to_string());
        }
    }
    Ok(removed)
}

pub fn read_hkcu_game_data_dir() -> Option<String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        };
        let subkey: Vec<u16> = "Environment\0".encode_utf16().collect();
        let val: Vec<u16> = "GAME_DATA_DIR\0".encode_utf16().collect();
        let mut hkey: HKEY = std::ptr::null_mut();
        // SAFETY: Read-only HKCU\Environment lookup.
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) } != 0
        {
            return None;
        }
        let mut dtype: u32 = 0;
        let mut buf = [0u8; 1024];
        let mut len = buf.len() as u32;
        let status = unsafe {
            RegQueryValueExW(
                hkey,
                val.as_ptr(),
                std::ptr::null_mut(),
                &mut dtype,
                buf.as_mut_ptr(),
                &mut len,
            )
        };
        unsafe { RegCloseKey(hkey) };
        if status == 0 && len >= 2 {
            let u16s: Vec<u16> = buf[..len as usize]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&c| u16::from_le_bytes(c))
                .take_while(|&w| w != 0)
                .collect();
            let s = String::from_utf16_lossy(&u16s).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        std::env::var("GAME_DATA_DIR")
            .ok()
            .filter(|s| !s.is_empty())
    }
}

/// Sets unprivileged `HKCU\Environment\GAME_DATA_DIR` and broadcasts `WM_SETTINGCHANGE`.
/// Always paired with `ActiveSessionGuard` so crashes clean up automatically.
pub fn set_hkcu_game_data_dir(value: &str) -> Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
            REG_SZ,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
        };

        let subkey: Vec<u16> = "Environment\0".encode_utf16().collect();
        let val_name: Vec<u16> = "GAME_DATA_DIR\0".encode_utf16().collect();
        let val_wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hkey: HKEY = std::ptr::null_mut();
        // SAFETY: Writes current-user HKCU\Environment\GAME_DATA_DIR without UAC.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if status == 0 {
            let byte_len = (val_wide.len() * 2) as u32;
            unsafe {
                RegSetValueExW(
                    hkey,
                    val_name.as_ptr(),
                    0,
                    REG_SZ,
                    val_wide.as_ptr() as *const u8,
                    byte_len,
                );
                RegCloseKey(hkey);
                let env_str: Vec<u16> = "Environment\0".encode_utf16().collect();
                let mut result: usize = 0;
                SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_SETTINGCHANGE,
                    0,
                    env_str.as_ptr() as isize,
                    SMTO_ABORTIFHUNG,
                    1500,
                    &mut result,
                );
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = value;
    }
    Ok(())
}

pub fn restore_hkcu_game_data_dir(previous: Option<&str>) {
    match previous {
        Some(prev) if !prev.is_empty() => {
            let _ = set_hkcu_game_data_dir(prev);
        }
        _ => {
            #[cfg(windows)]
            {
                use windows_sys::Win32::System::Registry::{
                    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
                    KEY_SET_VALUE,
                };
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
                };
                let subkey: Vec<u16> = "Environment\0".encode_utf16().collect();
                let val_name: Vec<u16> = "GAME_DATA_DIR\0".encode_utf16().collect();
                let mut hkey: HKEY = std::ptr::null_mut();
                if unsafe {
                    RegOpenKeyExW(
                        HKEY_CURRENT_USER,
                        subkey.as_ptr(),
                        0,
                        KEY_SET_VALUE,
                        &mut hkey,
                    )
                } == 0
                {
                    unsafe {
                        RegDeleteValueW(hkey, val_name.as_ptr());
                        RegCloseKey(hkey);
                        let env_str: Vec<u16> = "Environment\0".encode_utf16().collect();
                        let mut result: usize = 0;
                        SendMessageTimeoutW(
                            HWND_BROADCAST,
                            WM_SETTINGCHANGE,
                            0,
                            env_str.as_ptr() as isize,
                            SMTO_ABORTIFHUNG,
                            1500,
                            &mut result,
                        );
                    }
                }
            }
        }
    }
}

/// Locates `EADesktop.exe` via `HKLM\SOFTWARE\WOW6432Node\Electronic Arts\EA Desktop\ClientPath`
/// (matching FrostyFix) with standard fallback locations, for unprivileged Official EA Modded launches.
pub fn discover_ea_desktop_client_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
            REG_SZ,
        };
        let subkey: Vec<u16> = r"SOFTWARE\WOW6432Node\Electronic Arts\EA Desktop"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let val_name: Vec<u16> = "ClientPath\0".encode_utf16().collect();
        let mut hkey: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey) }
            == 0
        {
            let mut dtype: u32 = 0;
            let mut buf = [0u8; 1024];
            let mut len = buf.len() as u32;
            let status = unsafe {
                RegQueryValueExW(
                    hkey,
                    val_name.as_ptr(),
                    std::ptr::null_mut(),
                    &mut dtype,
                    buf.as_mut_ptr(),
                    &mut len,
                )
            };
            unsafe { RegCloseKey(hkey) };
            if status == 0 && dtype == REG_SZ && len >= 2 {
                let u16s: Vec<u16> = buf[..len as usize]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&c| u16::from_le_bytes(c))
                    .take_while(|&w| w != 0)
                    .collect();
                let candidate = PathBuf::from(String::from_utf16_lossy(&u16s).trim());
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        let fallback =
            PathBuf::from(r"C:\Program Files\Electronic Arts\EA Desktop\EA Desktop\EADesktop.exe");
        if fallback.is_file() {
            return Some(fallback);
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Attempts an unprivileged restart of `EADesktop.exe` (zero UAC) so EA App picks up the
/// freshly written `HKCU\Environment\GAME_DATA_DIR` before GW1 launches.
/// Matches FrostyFix by force-closing tray-resident `EADesktop.exe` and passing `GAME_DATA_DIR`
/// directly in the relaunched EA Desktop process environment.
/// Returns `true` if `EADesktop.exe` was located and relaunched.
pub fn cycle_ea_desktop_unprivileged(game_data_dir: Option<&str>) -> bool {
    let Some(ea_desktop) = discover_ea_desktop_client_path() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use std::time::Duration;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        // Force-close EADesktop.exe (without /F, EA Desktop ignores WM_CLOSE and stays in the tray).
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/T", "/IM", "EADesktop.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        std::thread::sleep(Duration::from_millis(1500));

        let mut cmd = Command::new(&ea_desktop);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(dir) = game_data_dir {
            cmd.env("GAME_DATA_DIR", dir);
        } else {
            cmd.env_remove("GAME_DATA_DIR");
        }
        cmd.spawn().is_ok()
    }
    #[cfg(not(windows))]
    {
        let _ = (ea_desktop, game_data_dir);
        false
    }
}

/// On-demand UAC escalation helper used ONLY when Official EA Modded launch requires restarting
/// `EABackgroundService` after an unprivileged `HKCU` + `EADesktop.exe` refresh did not suffice.
/// Waits up to 15 seconds for the elevated restart command to complete before returning.
pub fn request_on_demand_ea_service_restart() -> Result<bool> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        use windows_sys::Win32::UI::Shell::{
            ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let file: Vec<u16> = "powershell.exe\0".encode_utf16().collect();
        let params: Vec<u16> =
            "-NoProfile -Command \"Restart-Service -Name EABackgroundService -Force\"\0"
                .encode_utf16()
                .collect();

        // SAFETY: Prompts standard Windows UAC elevation strictly on demand and waits for completion.
        unsafe {
            let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
            sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            sei.fMask = SEE_MASK_NOCLOSEPROCESS;
            sei.lpVerb = verb.as_ptr();
            sei.lpFile = file.as_ptr();
            sei.lpParameters = params.as_ptr();
            sei.nShow = SW_HIDE;

            let ok = ShellExecuteExW(&mut sei) != 0;
            if ok && !sei.hProcess.is_null() {
                WaitForSingleObject(sei.hProcess, 15_000);
                CloseHandle(sei.hProcess);
            }
            Ok(ok)
        }
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

pub fn build_guard_record(
    session_id: String,
    mode: LaunchMode,
    game_dir: &Path,
    staged_proxy: bool,
    mutated_hkcu: bool,
    prev_hkcu: Option<String>,
) -> SessionGuardRecord {
    SessionGuardRecord {
        session_id,
        mode,
        started_at: OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string()),
        game_dir: game_dir.to_string_lossy().into_owned(),
        staged_proxy_dll: staged_proxy,
        staged_launch_manifest: staged_proxy,
        mutated_hkcu_game_data_dir: mutated_hkcu,
        previous_hkcu_game_data_dir: prev_hkcu,
        escalated_ea_service_restart: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn recovers_stale_session_guard_and_removes_proxy_artifacts() {
        let dir = tempdir().unwrap();
        let game_dir = dir.path().join("GW1");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join("dinput8.dll"), b"proxy").unwrap();
        fs::write(game_dir.join(LAUNCH_MANIFEST_FILENAME), b"{}").unwrap();

        let sentinel = dir.path().join("session_guard.json");
        let rec = build_guard_record(
            "crash-test-01".into(),
            LaunchMode::OfflineAi,
            &game_dir,
            true,
            false,
            None,
        );
        fs::write(&sentinel, serde_json::to_string(&rec).unwrap()).unwrap();

        let report = recover_stale_session_on_boot(&sentinel).unwrap();
        assert!(report.recovered);
        assert!(!sentinel.exists());
        assert!(!game_dir.join("dinput8.dll").exists());
        assert!(!game_dir.join(LAUNCH_MANIFEST_FILENAME).exists());
    }

    #[test]
    fn records_escalated_ea_service_restart_in_session_guard() {
        let dir = tempdir().unwrap();
        let game_dir = dir.path().join("GW1");
        fs::create_dir_all(&game_dir).unwrap();
        let sentinel = dir.path().join("session_guard.json");
        let rec = build_guard_record(
            "ea-uac-test".into(),
            LaunchMode::OfficialEa,
            &game_dir,
            false,
            true,
            None,
        );
        let mut guard = ActiveSessionGuard::begin(sentinel.clone(), rec).unwrap();
        assert!(!guard.record().escalated_ea_service_restart);
        guard.mark_escalated_ea_service_restart().unwrap();
        let persisted: SessionGuardRecord =
            serde_json::from_str(&fs::read_to_string(&sentinel).unwrap()).unwrap();
        assert!(persisted.escalated_ea_service_restart);
        guard.finish().unwrap();
        assert!(!sentinel.exists());
    }

    #[test]
    fn recovers_gracefully_from_corrupt_session_guard_json() {
        let dir = tempdir().unwrap();
        let sentinel = dir.path().join("session_guard.json");
        fs::write(&sentinel, b"{ truncated json").unwrap();

        let report = recover_stale_session_on_boot(&sentinel).unwrap();
        assert!(report.recovered);
        assert!(!sentinel.exists());
        assert!(dir.path().join("session_guard.json.corrupt").is_file());
    }
}
