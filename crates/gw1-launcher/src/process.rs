// LawnLauncher — Four Launch Modes, Proxy Staging & Win32 Job Object Process Monitor
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::discovery::validate_gw1_dir;
use crate::presets::{build_direct_launch_env, build_offline_ai_args, build_private_server_args};
use crate::session_guard::{
    build_guard_record, cycle_ea_desktop_unprivileged, read_hkcu_game_data_dir,
    request_on_demand_ea_service_restart, set_hkcu_game_data_dir, unstage_proxy_from_game_dir,
    ActiveSessionGuard,
};
use crate::{LauncherError, Result};
use gw1_core::config::AppConfig;
use gw1_core::hash::sha256_file;
use gw1_core::models::{LaunchMode, ProxyStatusReport};
use gw1_core::paths::PortablePaths;
use gw1_core::{GW1_EXE_NAME, LKG_STABILITY_SECS};
use gw1_dinput8_proxy::{
    CompanionDllSpec, LaunchManifest, LoadTiming, ServerBackendKind, ServerBackendSpec,
    LAUNCH_MANIFEST_FILENAME, PROXY_STATUS_FILENAME,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchPlan {
    pub session_id: String,
    pub mode: LaunchMode,
    pub profile_id: String,
    pub executable: String,
    pub args: Vec<String>,
    #[serde(default)]
    pub env_vars: Vec<(String, String)>,
    pub process_local_game_data_dir: Option<String>,
    pub uses_proxy: bool,
    pub uses_uac_elevation: bool,
    /// Opt-in automatic UAC `EABackgroundService` restart (strictly Official EA Modded only).
    #[serde(default)]
    pub auto_restart_ea_service_uac: bool,
    pub manifest: Option<LaunchManifest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchSessionOutcome {
    pub session_id: String,
    pub exit_code: Option<i32>,
    pub duration_secs: u64,
    pub qualified_for_lkg: bool,
    #[serde(default)]
    pub proxy_status: Option<ProxyStatusReport>,
}

/// Builds a deterministic launch plan for any of the 4 supported GW1 modes.
pub fn prepare_launch_plan(
    paths: &PortablePaths,
    config: &AppConfig,
    profile_id: &str,
    has_enabled_mods: bool,
) -> Result<LaunchPlan> {
    gw1_core::paths::validate_profile_id(profile_id)?;

    let game_dir_str = config
        .gw1_install_dir
        .as_deref()
        .ok_or_else(|| LauncherError::InvalidGameDir("not configured".into()))?;
    let game_dir = PathBuf::from(game_dir_str);
    if !validate_gw1_dir(&game_dir) {
        return Err(LauncherError::InvalidGameDir(game_dir_str.to_string()));
    }

    let pinned_hashes = load_pinned_tool_hashes(&paths.manifest_path);
    let session_id = format!("ll-{}", Uuid::new_v4());
    let exe_path = game_dir.join(GW1_EXE_NAME);
    let moddata_rel = has_enabled_mods.then(|| format!("ModData/{profile_id}"));
    let moddata_abs = has_enabled_mods
        .then(|| game_dir.join("ModData").join(profile_id))
        .map(|p| p.to_string_lossy().into_owned());
    let proxy_log_path = paths
        .logs_dir
        .join("dinput8-proxy.log")
        .to_string_lossy()
        .into_owned();

    match config.active_mode {
        LaunchMode::OfficialEa => {
            // Unstage dinput8.dll completely; Official Vanilla is strictly 0-UAC with zero GAME_DATA_DIR
            let args = if config.official_ea_modded {
                moddata_rel
                    .map(|dp| vec!["-dataPath".to_string(), dp])
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let auto_uac =
                config.official_ea_modded && has_enabled_mods && config.auto_restart_ea_service_uac;
            Ok(LaunchPlan {
                session_id,
                mode: LaunchMode::OfficialEa,
                profile_id: profile_id.to_string(),
                executable: exe_path.to_string_lossy().into_owned(),
                args,
                env_vars: Vec::new(),
                process_local_game_data_dir: if config.official_ea_modded {
                    moddata_abs
                } else {
                    None
                },
                uses_proxy: false,
                uses_uac_elevation: auto_uac,
                auto_restart_ea_service_uac: auto_uac,
                manifest: None,
            })
        }
        LaunchMode::OfflineAi => {
            let mut companions = Vec::new();
            let map_loader = paths.tools_dir.join("PvZ-GW-Map-Loader.dll");
            let map_hash = resolve_verified_tool_sha256(
                &map_loader,
                pinned_hashes
                    .get("PvZ-GW-Map-Loader.dll")
                    .map(String::as_str),
            )?;
            companions.push(CompanionDllSpec {
                id: "pvz-gw-map-loader".into(),
                dll_path: map_loader.to_string_lossy().into_owned(),
                expected_sha256: map_hash,
                load_timing: LoadTiming::DelayedMs,
                delay_ms: 2500,
                required: true,
            });
            if config.offline_ai.enable_cinematic_tools {
                let cam = paths.tools_dir.join("GW1-CameraTools.dll");
                companions.push(CompanionDllSpec {
                    id: "gw1-cinematic-tools".into(),
                    dll_path: cam.to_string_lossy().into_owned(),
                    expected_sha256: resolve_verified_tool_sha256(
                        &cam,
                        pinned_hashes.get("GW1-CameraTools.dll").map(String::as_str),
                    )?,
                    load_timing: LoadTiming::Immediate,
                    delay_ms: 0,
                    required: false,
                });
            }

            let manifest = LaunchManifest {
                schema_version: 1,
                session_id: session_id.clone(),
                mode: "offline_ai".into(),
                log_path: proxy_log_path,
                server_backend: None,
                companions,
            };
            manifest.validate()?;

            let args = build_offline_ai_args(
                &config.offline_ai.level_path,
                &config.offline_ai.layer_inclusion,
                moddata_rel.as_deref(),
            );
            let env_vars = build_direct_launch_env(LaunchMode::OfflineAi, None, &args);

            Ok(LaunchPlan {
                session_id,
                mode: LaunchMode::OfflineAi,
                profile_id: profile_id.to_string(),
                executable: exe_path.to_string_lossy().into_owned(),
                args,
                env_vars,
                process_local_game_data_dir: moddata_abs,
                uses_proxy: true,
                uses_uac_elevation: false,
                auto_restart_ea_service_uac: false,
                manifest: Some(manifest),
            })
        }
        LaunchMode::Gardengate | LaunchMode::Cypress => {
            let is_gg = config.active_mode == LaunchMode::Gardengate;
            let srv = if is_gg {
                &config.gardengate
            } else {
                &config.cypress
            };
            let dll_name = if is_gg {
                "GardenGate_GW1.dll"
            } else {
                "Cypress_GW1.dll"
            };
            let dll_path = paths.tools_dir.join(dll_name);

            let mut companions = Vec::new();
            if srv.enable_map_loader {
                let ml = paths.tools_dir.join("PvZ-GW-Map-Loader.dll");
                companions.push(CompanionDllSpec {
                    id: "pvz-gw-map-loader".into(),
                    dll_path: ml.to_string_lossy().into_owned(),
                    expected_sha256: resolve_verified_tool_sha256(
                        &ml,
                        pinned_hashes
                            .get("PvZ-GW-Map-Loader.dll")
                            .map(String::as_str),
                    )?,
                    load_timing: LoadTiming::DelayedMs,
                    delay_ms: 2500,
                    required: false,
                });
            }
            if srv.enable_cinematic_tools {
                let cam = paths.tools_dir.join("GW1-CameraTools.dll");
                companions.push(CompanionDllSpec {
                    id: "gw1-cinematic-tools".into(),
                    dll_path: cam.to_string_lossy().into_owned(),
                    expected_sha256: resolve_verified_tool_sha256(
                        &cam,
                        pinned_hashes.get("GW1-CameraTools.dll").map(String::as_str),
                    )?,
                    load_timing: LoadTiming::Immediate,
                    delay_ms: 0,
                    required: false,
                });
            }

            let manifest = LaunchManifest {
                schema_version: 1,
                session_id: session_id.clone(),
                mode: config.active_mode.as_str().to_string(),
                log_path: proxy_log_path,
                server_backend: Some(ServerBackendSpec {
                    kind: if is_gg {
                        ServerBackendKind::Gardengate
                    } else {
                        ServerBackendKind::Cypress
                    },
                    dll_path: dll_path.to_string_lossy().into_owned(),
                    expected_sha256: resolve_verified_tool_sha256(
                        &dll_path,
                        pinned_hashes.get(dll_name).map(String::as_str),
                    )?,
                    role: format!("{:?}", srv.role).to_ascii_lowercase(),
                    target_ip: srv.target_ip.clone(),
                    port: srv.port,
                    config_path: None,
                }),
                companions,
            };
            manifest.validate()?;

            let args = build_private_server_args(
                config.active_mode,
                srv,
                moddata_rel.as_deref(),
                &config.offline_ai.level_path,
                &config.offline_ai.layer_inclusion,
            );
            let env_vars = build_direct_launch_env(config.active_mode, Some(srv), &args);

            Ok(LaunchPlan {
                session_id,
                mode: config.active_mode,
                profile_id: profile_id.to_string(),
                executable: exe_path.to_string_lossy().into_owned(),
                args,
                env_vars,
                process_local_game_data_dir: moddata_abs,
                uses_proxy: true,
                uses_uac_elevation: false,
                auto_restart_ea_service_uac: false,
                manifest: Some(manifest),
            })
        }
    }
}

/// Executes the prepared launch plan, staging or unstaging `dinput8.dll`, wrapping with
/// `ActiveSessionGuard`, monitoring until GW1 exits (including EA App DRM relaunch handoffs),
/// and reporting 45s LKG eligibility.
pub fn execute_launch_plan(
    paths: &PortablePaths,
    plan: &LaunchPlan,
) -> Result<LaunchSessionOutcome> {
    let exe = PathBuf::from(&plan.executable);
    let game_dir = exe
        .parent()
        .ok_or_else(|| LauncherError::InvalidGameDir(plan.executable.clone()))?;

    let mut mutated_hkcu = false;
    let prev_hkcu =
        if plan.mode == LaunchMode::OfficialEa && plan.process_local_game_data_dir.is_some() {
            read_hkcu_game_data_dir()
        } else {
            None
        };

    let proxy_status_path = paths.logs_dir.join(PROXY_STATUS_FILENAME);
    if plan.uses_proxy {
        // Clear any stale status report before spawning the new session
        let _ = fs::remove_file(&proxy_status_path);
        let proxy_src = paths.tools_dir.join("dinput8.dll");
        if !proxy_src.is_file() {
            return Err(LauncherError::MissingTool(proxy_src.display().to_string()));
        }
        fs::copy(&proxy_src, game_dir.join("dinput8.dll"))?;
        if let Some(ref manifest) = plan.manifest {
            let manifest_path = game_dir.join(LAUNCH_MANIFEST_FILENAME);
            let tmp = manifest_path.with_extension("json.tmp");
            fs::write(&tmp, serde_json::to_string_pretty(manifest)?)?;
            fs::rename(&tmp, &manifest_path)?;
        }
    } else {
        // Strictly unstage proxy artifacts on Official EA launches
        unstage_proxy_from_game_dir(game_dir)?;
        if let Some(ref gd_dir) = plan.process_local_game_data_dir {
            set_hkcu_game_data_dir(gd_dir)?;
            mutated_hkcu = true;
        }
    }

    let mut guard = ActiveSessionGuard::begin(
        paths.session_guard_path.clone(),
        build_guard_record(
            plan.session_id.clone(),
            plan.mode,
            game_dir,
            plan.uses_proxy,
            mutated_hkcu,
            prev_hkcu,
        ),
    )?;

    // Official EA Modded only: first attempt an unprivileged EADesktop.exe refresh so EA App
    // inherits HKCU\Environment\GAME_DATA_DIR with zero UAC; escalate to EABackgroundService
    // restart only if the user explicitly opted into `auto_restart_ea_service_uac`.
    if plan.mode == LaunchMode::OfficialEa && mutated_hkcu {
        let _ = cycle_ea_desktop_unprivileged();
        if plan.auto_restart_ea_service_uac && request_on_demand_ea_service_restart()? {
            guard.mark_escalated_ea_service_restart()?;
        }
    }

    let started = Instant::now();
    let mut cmd = Command::new(&plan.executable);
    cmd.current_dir(game_dir).args(&plan.args);
    for (key, val) in &plan.env_vars {
        cmd.env(key, val);
    }
    if plan.uses_proxy {
        if let Some(ref gd_dir) = plan.process_local_game_data_dir {
            cmd.env("GAME_DATA_DIR", gd_dir);
        }
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| LauncherError::Process(format!("failed to spawn GW1: {e}")))?;

    let status = child
        .wait()
        .map_err(|e| LauncherError::Process(format!("failed waiting on GW1: {e}")))?;

    // On Official EA launches, EA App DRM often intercepts the initial process and relaunches
    // PVZ.Main_Win64_Retail.exe asynchronously under EADesktop. Wait for the relaunched instance
    // so HKCU\Environment\GAME_DATA_DIR is not wiped before GW1 boots.
    if plan.mode == LaunchMode::OfficialEa && started.elapsed().as_secs() < 15 {
        wait_for_ea_relaunched_gw1_exit();
    }

    let duration_secs = started.elapsed().as_secs();
    let exit_code = status.code();
    let qualified_for_lkg = duration_secs >= LKG_STABILITY_SECS && exit_code == Some(0);

    guard.finish()?;

    let proxy_status = if plan.uses_proxy {
        fs::read_to_string(&proxy_status_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<ProxyStatusReport>(&raw).ok())
            .filter(|report| report.session_id == plan.session_id)
    } else {
        None
    };

    Ok(LaunchSessionOutcome {
        session_id: plan.session_id.clone(),
        exit_code,
        duration_secs,
        qualified_for_lkg,
        proxy_status,
    })
}

/// Reads pinned SHA-256 tool hashes from `mods-manifest.json` keyed by install filename.
fn load_pinned_tool_hashes(manifest_path: &Path) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let Ok(raw) = fs::read_to_string(manifest_path) else {
        return map;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return map;
    };
    if let Some(tools) = json.get("tools").and_then(|t| t.as_array()) {
        for tool in tools {
            let Some(sha) = tool.get("sha256").and_then(|s| s.as_str()) else {
                continue;
            };
            if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            if let Some(rel) = tool.get("install_relpath").and_then(|s| s.as_str()) {
                if let Some(fname) = Path::new(rel).file_name().and_then(|n| n.to_str()) {
                    map.insert(fname.to_string(), sha.to_ascii_lowercase());
                }
            }
        }
    }
    map
}

/// Uses the manifest-pinned SHA-256 when available and verifies the on-disk DLL against it
/// before staging `launch_manifest.json` (refusing tampered binaries). Falls back to hashing
/// the local binary only when the manifest entry is still in `pending_staging`.
fn resolve_verified_tool_sha256(path: &Path, pinned_sha: Option<&str>) -> Result<String> {
    if let Some(expected) = pinned_sha {
        if path.is_file() {
            let actual = sha256_file(path)?;
            if !actual.eq_ignore_ascii_case(expected) {
                return Err(LauncherError::Process(format!(
                    "integrity mismatch for {} (expected {}, got {})",
                    path.display(),
                    expected,
                    actual
                )));
            }
        }
        return Ok(expected.to_string());
    }
    Ok(sha256_file(path).unwrap_or_else(|_| "pending_staging".to_string()))
}

#[cfg(windows)]
fn is_gw1_process_running() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    // SAFETY: Standard Win32 Toolhelp32 process enumeration.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case(GW1_EXE_NAME) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

#[cfg(windows)]
fn wait_for_ea_relaunched_gw1_exit() {
    use std::time::Duration;
    let appear_deadline = Instant::now() + Duration::from_secs(45);
    let mut saw_game = false;
    while Instant::now() < appear_deadline {
        if is_gw1_process_running() {
            saw_game = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(750));
    }
    if saw_game {
        while is_gw1_process_running() {
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

#[cfg(not(windows))]
fn wait_for_ea_relaunched_gw1_exit() {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::GW1_EA_CONTENT_ID;
    use tempfile::tempdir;

    #[test]
    fn official_ea_plan_never_uses_proxy() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();
        let game_dir = tmp.path().join("GW1");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join(GW1_EXE_NAME), b"MZ").unwrap();

        let cfg = AppConfig {
            gw1_install_dir: Some(game_dir.to_string_lossy().into_owned()),
            active_mode: LaunchMode::OfficialEa,
            official_ea_modded: false,
            ..Default::default()
        };

        let plan = prepare_launch_plan(&paths, &cfg, "official-safe", true).unwrap();
        assert!(!plan.uses_proxy);
        assert!(plan.manifest.is_none());
        assert!(plan.process_local_game_data_dir.is_none());
        assert!(plan.env_vars.is_empty());
    }

    #[test]
    fn cypress_plan_uses_exclusive_backend_player_name_and_env() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();
        fs::write(paths.tools_dir.join("Cypress_GW1.dll"), b"cypress-dll").unwrap();
        let game_dir = tmp.path().join("GW1");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join(GW1_EXE_NAME), b"MZ").unwrap();

        let mut cfg = AppConfig {
            gw1_install_dir: Some(game_dir.to_string_lossy().into_owned()),
            active_mode: LaunchMode::Cypress,
            ..Default::default()
        };
        cfg.cypress.player_name = "Sunflower".into();

        let plan = prepare_launch_plan(&paths, &cfg, "cypress-host", true).unwrap();
        assert!(plan.uses_proxy);
        assert!(plan
            .args
            .windows(2)
            .any(|w| w == ["-playerName", "Sunflower"]));
        assert!(plan
            .env_vars
            .iter()
            .any(|(k, v)| k == "ContentId" && v == GW1_EA_CONTENT_ID));
        let manifest = plan.manifest.unwrap();
        assert_eq!(
            manifest.server_backend.unwrap().kind,
            ServerBackendKind::Cypress
        );
    }

    #[test]
    fn launch_manifest_schema_parity_between_core_and_proxy() {
        let proxy_manifest = LaunchManifest {
            schema_version: 1,
            session_id: "parity-001".into(),
            mode: "gardengate".into(),
            log_path: "data/logs/dinput8-proxy.log".into(),
            server_backend: Some(ServerBackendSpec {
                kind: ServerBackendKind::Gardengate,
                dll_path: "tools/GardenGate_GW1.dll".into(),
                expected_sha256: "a".repeat(64),
                role: "direct_ip".into(),
                target_ip: "127.0.0.1".into(),
                port: 25200,
                config_path: None,
            }),
            companions: vec![CompanionDllSpec {
                id: "pvz-gw-map-loader".into(),
                dll_path: "tools/PvZ-GW-Map-Loader.dll".into(),
                expected_sha256: "b".repeat(64),
                load_timing: LoadTiming::DelayedMs,
                delay_ms: 2500,
                required: true,
            }],
        };

        let core_manifest = gw1_core::models::LaunchManifest {
            schema_version: 1,
            session_id: "parity-001".into(),
            mode: "gardengate".into(),
            log_path: "data/logs/dinput8-proxy.log".into(),
            server_backend: Some(gw1_core::models::ServerBackendSpec {
                kind: gw1_core::models::ServerBackendKind::Gardengate,
                dll_path: "tools/GardenGate_GW1.dll".into(),
                expected_sha256: "a".repeat(64),
                role: "direct_ip".into(),
                target_ip: "127.0.0.1".into(),
                port: 25200,
                config_path: None,
            }),
            companions: vec![gw1_core::models::CompanionDllSpec {
                id: "pvz-gw-map-loader".into(),
                dll_path: "tools/PvZ-GW-Map-Loader.dll".into(),
                expected_sha256: "b".repeat(64),
                load_timing: gw1_core::models::LoadTiming::DelayedMs,
                delay_ms: 2500,
                required: true,
            }],
        };

        let proxy_val = serde_json::to_value(&proxy_manifest).unwrap();
        let core_val = serde_json::to_value(&core_manifest).unwrap();
        assert_eq!(proxy_val, core_val);

        // Also assert proxy_status report parity
        let proxy_report = gw1_dinput8_proxy::ProxyStatusReport {
            session_id: "parity-001".into(),
            mode: "gardengate".into(),
            ok: false,
            failures: vec![gw1_dinput8_proxy::ProxyDllFailure {
                id: "pvz-gw-map-loader".into(),
                dll_path: "tools/PvZ-GW-Map-Loader.dll".into(),
                reason: "sha256_mismatch".into(),
                required: true,
            }],
        };
        let core_report: ProxyStatusReport =
            serde_json::from_value(serde_json::to_value(&proxy_report).unwrap()).unwrap();
        assert_eq!(core_report.session_id, "parity-001");
        assert!(!core_report.ok);
        assert_eq!(core_report.failures.len(), 1);
    }
}
