// LawnLauncher — Live Health Checks, Diagnostics ZIP Exporter & Panic Vanilla Reset
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::discovery::discover_gw1_installation;
use crate::session_guard::{
    read_hkcu_game_data_dir, restore_hkcu_game_data_dir, unstage_proxy_from_game_dir,
};
use crate::Result;
use gw1_core::config::AppConfig;
use gw1_core::models::PROXY_STATUS_FILENAME;
use gw1_core::paths::PortablePaths;
use gw1_frosty_bridge::{remove_junction_safe, verify_junction_capability};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Ok,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckItem {
    pub id: String,
    pub label: String,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsSnapshot {
    pub checks: Vec<HealthCheckItem>,
    pub portable_root: String,
    pub webview2_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanicResetReport {
    pub removed_proxy_files: Vec<String>,
    pub removed_moddata: bool,
    pub cleared_game_data_dir: bool,
    pub summary: String,
}

pub fn run_diagnostics_checks(paths: &PortablePaths, config: &AppConfig) -> DiagnosticsSnapshot {
    let mut checks = Vec::new();

    // 1. Portable folder safety (%ProgramFiles% warning)
    let root_display = paths.root.display().to_string();
    let (root_status, root_detail) = evaluate_portable_root_health(
        &root_display,
        paths.is_in_protected_program_files(),
        paths.is_writable(),
    );
    checks.push(HealthCheckItem {
        id: "portable_root".into(),
        label: "Portable Root Isolation".into(),
        status: root_status,
        detail: root_detail,
    });

    // 2. GW1 installation discovery
    let discovery = discover_gw1_installation(config.gw1_install_dir.as_deref());
    checks.push(HealthCheckItem {
        id: "gw1_install".into(),
        label: "GW1 Executable (PVZ.Main_Win64_Retail.exe)".into(),
        status: if discovery.exe_valid {
            CheckStatus::Ok
        } else {
            CheckStatus::Error
        },
        detail: match discovery.detected_path {
            Some(ref p) => format!("{p} ({})", discovery.source),
            None => "Not found — select your EA App / Origin GW1 folder in Settings.".into(),
        },
    });

    // 3. x64 VC++ Redistributable check
    checks.push(HealthCheckItem {
        id: "vcpp_x64".into(),
        label: "Visual C++ x64 Redistributable".into(),
        status: if discovery.vcpp_x64_ok {
            CheckStatus::Ok
        } else {
            CheckStatus::Error
        },
        detail: if discovery.vcpp_x64_ok {
            "vcruntime140.dll, vcruntime140_1.dll, and msvcp140.dll present in System32.".into()
        } else {
            format!(
                "Missing {} — install Microsoft VC++ 2015-2022 x64 Redistributable to prevent server DLL crashes.",
                discovery.missing_vcpp_dlls.join(", ")
            )
        },
    });

    // 4. WebView2 Runtime mode
    let webview2_mode = if paths.has_fixed_webview2_runtime() {
        "Sibling Fixed-Version (runtime/webview2/)".to_string()
    } else {
        "Evergreen WebView2 (data/webview/ isolated)".to_string()
    };
    checks.push(HealthCheckItem {
        id: "webview2".into(),
        label: "WebView2 Runtime & Isolation".into(),
        status: CheckStatus::Ok,
        detail: webview2_mode.clone(),
    });

    // 5. Unprivileged NTFS Directory Junction test
    let junc_ok = verify_junction_capability(&paths.data_dir).unwrap_or(false);
    checks.push(HealthCheckItem {
        id: "ntfs_junction".into(),
        label: "Unprivileged NTFS Directory Junctions".into(),
        status: if junc_ok {
            CheckStatus::Ok
        } else {
            CheckStatus::Warning
        },
        detail: if junc_ok {
            "Verified unprivileged NTFS junction create/delete (0-UAC ModData mirroring ready)."
                .into()
        } else {
            "Junction probe failed — verify filesystem is NTFS and user-writable.".into()
        },
    });

    // 6. Lingering global GAME_DATA_DIR check
    let lingering_gd = read_hkcu_game_data_dir();
    checks.push(HealthCheckItem {
        id: "game_data_dir".into(),
        label: "Global GAME_DATA_DIR Hygiene".into(),
        status: if lingering_gd.is_some() {
            CheckStatus::Warning
        } else {
            CheckStatus::Ok
        },
        detail: match lingering_gd {
            Some(v) => format!(
                "Detected lingering GAME_DATA_DIR={v}. Use Panic Vanilla Reset if no EA game is running."
            ),
            None => "Clean — no lingering HKCU GAME_DATA_DIR pollution detected.".into(),
        },
    });

    // 7. dinput8.dll staging state in <GameDir>
    if let Some(ref gd) = discovery.detected_path {
        let proxy_staged = Path::new(gd).join("dinput8.dll").is_file();
        checks.push(HealthCheckItem {
            id: "dinput8_state".into(),
            label: "dinput8.dll Proxy Staging State".into(),
            status: if proxy_staged {
                CheckStatus::Warning
            } else {
                CheckStatus::Ok
            },
            detail: if proxy_staged {
                "dinput8.dll is currently present in <GameDir> (automatically unstaged before Official EA launches).".into()
            } else {
                "Clean — <GameDir> has no staged proxy DLL.".into()
            },
        });
    }

    // 8. Frosty worker & bundled GW1 SDK health
    let worker_exe = paths.tools_dir.join("gw1-frosty-worker.exe");
    let required_sdk_files = [
        "FrostyCore.dll",
        "FrostySdk.dll",
        "FrostyModSupport.dll",
        "Profiles/PVZ1SDK.dll",
    ];
    let missing_sdk: Vec<&str> = required_sdk_files
        .iter()
        .copied()
        .filter(|rel| !paths.tools_dir.join(rel).is_file())
        .collect();
    let tools_display = paths.tools_dir.display().to_string();
    let (frosty_status, frosty_detail) =
        evaluate_frosty_worker_health(&tools_display, worker_exe.is_file(), &missing_sdk);
    checks.push(HealthCheckItem {
        id: "frosty_worker".into(),
        label: "Frosty Worker & GW1 SDK (.NET 4.8)".into(),
        status: frosty_status,
        detail: frosty_detail,
    });

    // 9. Last proxy DLL session status (`data/logs/proxy_status.json`)
    let proxy_status_path = paths.logs_dir.join(PROXY_STATUS_FILENAME);
    if let Ok(raw) = fs::read_to_string(&proxy_status_path) {
        if let Ok(report) = serde_json::from_str::<gw1_core::models::ProxyStatusReport>(&raw) {
            if !report.ok && !report.failures.is_empty() {
                let summary = report
                    .failures
                    .iter()
                    .map(|f| format!("{} ({})", f.id, f.reason))
                    .collect::<Vec<_>>()
                    .join("; ");
                checks.push(HealthCheckItem {
                    id: "proxy_dll_status".into(),
                    label: "Last Proxy DLL Load Status".into(),
                    status: CheckStatus::Warning,
                    detail: format!(
                        "Session {} reported required DLL failure(s): {summary}",
                        report.session_id
                    ),
                });
            }
        }
    }

    DiagnosticsSnapshot {
        checks,
        portable_root: paths.root.to_string_lossy().into_owned(),
        webview2_mode,
    }
}

/// Maps a requested log filename strictly to an allowlisted portable log file.
pub fn resolve_allowed_log_name(log_name: &str) -> &'static str {
    match log_name {
        "lawnlauncher.log" => "lawnlauncher.log",
        "frosty-worker.log" => "frosty-worker.log",
        "dinput8-proxy.log" => "dinput8-proxy.log",
        "gardengate.log" => "gardengate.log",
        "cypress-server.log" => "cypress-server.log",
        _ => "lawnlauncher.log",
    }
}

/// Pure status/detail classifier for portable root isolation checks.
pub fn evaluate_portable_root_health(
    root_display: &str,
    in_program_files: bool,
    is_writable: bool,
) -> (CheckStatus, String) {
    if in_program_files {
        (
            CheckStatus::Error,
            format!(
                "Warning: {root_display} is inside a UAC-protected system folder. Move LawnLauncher to a user-writable folder such as C:\\Games\\LawnLauncher\\."
            ),
        )
    } else if is_writable {
        (
            CheckStatus::Ok,
            format!(
                "Writable portable root at {root_display} (WebView2 pinned to data\\webview\\)."
            ),
        )
    } else {
        (
            CheckStatus::Warning,
            format!(
                "Portable root at {root_display} is not writable (WebView2 pinned to data\\webview\\)."
            ),
        )
    }
}

/// Pure status/detail classifier for Frosty worker & bundled GW1 SDK presence.
pub fn evaluate_frosty_worker_health(
    tools_dir_display: &str,
    worker_exists: bool,
    missing_sdk: &[&str],
) -> (CheckStatus, String) {
    if worker_exists && missing_sdk.is_empty() {
        (
            CheckStatus::Ok,
            format!("Worker and bundled GW1 Frosty SDK ready in {tools_dir_display}"),
        )
    } else if !worker_exists {
        (
            CheckStatus::Warning,
            "tools/gw1-frosty-worker.exe not staged yet (build via cargo xtask build-sidecars)."
                .into(),
        )
    } else {
        (
            CheckStatus::Warning,
            format!(
                "gw1-frosty-worker.exe present, but missing bundled Frosty SDK file(s): {}",
                missing_sdk.join(", ")
            ),
        )
    }
}

pub fn read_tail_log(paths: &PortablePaths, log_name: &str, max_lines: usize) -> String {
    const MAX_TAIL_BYTES: u64 = 64 * 1024;
    let safe_name = resolve_allowed_log_name(log_name);
    let path = paths.logs_dir.join(safe_name);
    let Ok(mut file) = File::open(&path) else {
        return format!("No entries recorded yet in {safe_name}.");
    };
    let Ok(meta) = file.metadata() else {
        return format!("No entries recorded yet in {safe_name}.");
    };
    let file_len = meta.len();
    let seeked_into_middle = file_len > MAX_TAIL_BYTES;
    if seeked_into_middle
        && file
            .seek(SeekFrom::Start(file_len - MAX_TAIL_BYTES))
            .is_err()
    {
        return format!("No entries recorded yet in {safe_name}.");
    }
    let mut buf = Vec::with_capacity(file_len.min(MAX_TAIL_BYTES) as usize);
    if file.read_to_end(&mut buf).is_err() {
        return format!("No entries recorded yet in {safe_name}.");
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<&str> = text.lines().collect();
    if seeked_into_middle && !lines.is_empty() {
        // Drop the potentially truncated first line when seeking mid-file.
        lines.remove(0);
    }
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

pub fn export_diagnostics_zip(
    paths: &PortablePaths,
    config: &AppConfig,
    output_zip: &Path,
) -> Result<PathBuf> {
    if let Some(parent) = output_zip.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = File::create(output_zip)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut secrets: Vec<&str> = Vec::new();
    if !config.gardengate.server_password.is_empty() {
        secrets.push(config.gardengate.server_password.as_str());
    }
    if !config.cypress.server_password.is_empty() {
        secrets.push(config.cypress.server_password.as_str());
    }

    let snapshot = run_diagnostics_checks(paths, config);
    let summary_json = redact_sensitive(&serde_json::to_string_pretty(&snapshot)?, &secrets);
    zip.start_file("diagnostics-summary.json", options)?;
    zip.write_all(summary_json.as_bytes())?;

    for log_name in [
        "lawnlauncher.log",
        "frosty-worker.log",
        "dinput8-proxy.log",
        "gardengate.log",
        "cypress-server.log",
        PROXY_STATUS_FILENAME,
    ] {
        let log_path = paths.logs_dir.join(log_name);
        if log_path.is_file() {
            let content = fs::read(&log_path)
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default();
            let redacted = redact_sensitive(&content, &secrets);
            zip.start_file(format!("logs/{log_name}"), options)?;
            zip.write_all(redacted.as_bytes())?;
        }
    }

    zip.finish()?;
    Ok(output_zip.to_path_buf())
}

/// One-click Panic Vanilla Reset:
/// 1. Unstages `dinput8.dll` and `launch_manifest.json` from `<GameDir>`.
/// 2. Removes `<GameDir>\ModData\`.
/// 3. Clears `HKCU\Environment\GAME_DATA_DIR` and removes any stale `session_guard.json`.
pub fn panic_vanilla_reset(
    paths: &PortablePaths,
    game_dir: Option<&Path>,
) -> Result<PanicResetReport> {
    let mut removed_proxy_files = Vec::new();
    let mut removed_moddata = false;

    if let Some(gd) = game_dir {
        if gd.is_dir() {
            removed_proxy_files = unstage_proxy_from_game_dir(gd)?;
            let moddata = gd.join("ModData");
            if moddata.is_dir() {
                remove_junction_safe(&moddata)
                    .map_err(|e| crate::LauncherError::Process(e.to_string()))?;
                removed_moddata = true;
            }
        }
    }

    restore_hkcu_game_data_dir(None);
    if paths.session_guard_path.is_file() {
        let _ = fs::remove_file(&paths.session_guard_path);
    }

    Ok(PanicResetReport {
        removed_proxy_files,
        removed_moddata,
        cleared_game_data_dir: true,
        summary: "Vanilla Reset complete — GW1 folder and launch environment restored to stock."
            .into(),
    })
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let lower_hay = haystack.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(haystack.len());
    let mut cursor = 0;
    while let Some(rel) = lower_hay[cursor..].find(&lower_needle) {
        let hit = cursor + rel;
        out.push_str(&haystack[cursor..hit]);
        out.push_str(replacement);
        cursor = hit + needle.len();
    }
    out.push_str(&haystack[cursor..]);
    out
}

fn redact_sensitive(input: &str, extra_secrets: &[&str]) -> String {
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .ok();
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .ok();
    redact_sensitive_with_env(input, user.as_deref(), home.as_deref(), extra_secrets)
}

fn redact_sensitive_with_env(
    input: &str,
    username: Option<&str>,
    user_home: Option<&str>,
    extra_secrets: &[&str],
) -> String {
    let mut out = input.to_string();
    if let Some(home) = user_home.map(str::trim).filter(|h| !h.is_empty()) {
        out = replace_case_insensitive(&out, home, "<user_home>");
        let fwd = home.replace('\\', "/");
        if fwd != home {
            out = replace_case_insensitive(&out, &fwd, "<user_home>");
        }
    }
    if let Some(user) = username.map(str::trim).filter(|u| !u.is_empty()) {
        // Always redact path-bounded username segments even for short 2-3 char Windows accounts.
        for (prefix, suffix) in [
            (r"\", r"\"),
            ("/", "/"),
            (r"\", "\""),
            ("/", "\""),
            (r"\", " "),
            ("/", " "),
        ] {
            let pattern = format!("{prefix}{user}{suffix}");
            let replacement = format!("{prefix}<redacted>{suffix}");
            out = replace_case_insensitive(&out, &pattern, &replacement);
        }
        if user.len() >= 4 {
            out = replace_case_insensitive(&out, user, "<redacted>");
        }
    }
    for secret in extra_secrets {
        if !secret.is_empty() {
            out = out.replace(secret, "<redacted>");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_usernames_case_insensitively_and_strips_passwords() {
        let raw =
            r"C:\Users\AlexGamer\Games\LawnLauncher and c:\users\alexgamer\logs pass=SecretPass99";
        let redacted = redact_sensitive_with_env(
            raw,
            Some("AlexGamer"),
            Some(r"C:\Users\AlexGamer"),
            &["SecretPass99"],
        );
        assert!(!redacted.to_ascii_lowercase().contains("alexgamer"));
        assert!(!redacted.contains("SecretPass99"));
        assert!(redacted.contains("<user_home>"));
        assert!(redacted.contains("<redacted>"));
    }

    #[test]
    fn short_username_redacts_paths_without_corrupting_json_keys() {
        let raw = r#"{"session_id":"ll-1","path":"C:\\Users\\io\\Games\\LawnLauncher"}"#;
        let redacted = redact_sensitive_with_env(raw, Some("io"), Some(r"C:\Users\io"), &[]);
        assert!(redacted.contains(r#""session_id":"ll-1""#));
        assert!(!redacted.contains(r"\io\"));
        assert!(redacted.contains(r"\<redacted>\"));
    }

    #[test]
    fn reads_and_exports_gardengate_log() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();
        fs::write(
            paths.logs_dir.join("gardengate.log"),
            "[GardenGate] hooked dinput8.dll\n",
        )
        .unwrap();
        let tail = read_tail_log(&paths, "gardengate.log", 20);
        assert!(tail.contains("hooked dinput8.dll"));

        let zip_path = tmp.path().join("diag.zip");
        export_diagnostics_zip(&paths, &AppConfig::default(), &zip_path).unwrap();
        let file = File::open(&zip_path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        assert!(archive.by_name("logs/gardengate.log").is_ok());
    }

    #[test]
    fn exports_non_utf8_gardengate_log_lossily() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();
        fs::write(
            paths.logs_dir.join("gardengate.log"),
            b"[GardenGate] \xff\xfe invalid utf8 ok\n",
        )
        .unwrap();

        let zip_path = tmp.path().join("diag-lossy.zip");
        export_diagnostics_zip(&paths, &AppConfig::default(), &zip_path).unwrap();
        let file = File::open(&zip_path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut entry = archive.by_name("logs/gardengate.log").unwrap();
        let mut exported = String::new();
        std::io::Read::read_to_string(&mut entry, &mut exported).unwrap();
        assert!(exported.contains("[GardenGate]"));
        assert!(exported.contains("invalid utf8 ok"));
    }

    #[test]
    fn pure_diagnostics_classifiers_and_log_allowlist() {
        assert_eq!(
            resolve_allowed_log_name("gardengate.log"),
            "gardengate.log"
        );
        assert_eq!(
            resolve_allowed_log_name("../../secrets.log"),
            "lawnlauncher.log"
        );

        let (prog_status, _) = evaluate_portable_root_health(r"C:\Program Files\LL", true, true);
        assert_eq!(prog_status, CheckStatus::Error);
        let (ro_status, _) = evaluate_portable_root_health(r"D:\LL", false, false);
        assert_eq!(ro_status, CheckStatus::Warning);
        let (ok_status, _) = evaluate_portable_root_health(r"D:\LL", false, true);
        assert_eq!(ok_status, CheckStatus::Ok);

        assert_eq!(
            evaluate_frosty_worker_health(r"D:\LL\tools", true, &[]).0,
            CheckStatus::Ok
        );
        assert_eq!(
            evaluate_frosty_worker_health(r"D:\LL\tools", false, &[]).0,
            CheckStatus::Warning
        );
        let (sdk_status, sdk_detail) =
            evaluate_frosty_worker_health(r"D:\LL\tools", true, &["FrostyCore.dll"]);
        assert_eq!(sdk_status, CheckStatus::Warning);
        assert!(sdk_detail.contains("FrostyCore.dll"));
    }
}
