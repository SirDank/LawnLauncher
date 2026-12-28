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
use gw1_core::models::{
    CompanionDllSpec, LaunchManifest, LaunchMode, LoadTiming, ProxyStatusReport, ServerBackendKind,
    ServerBackendSpec, ServerRole, LAUNCH_MANIFEST_FILENAME, PROXY_STATUS_FILENAME,
};
use gw1_core::paths::{write_bytes_atomic, PortablePaths};
use gw1_core::{GW1_EXE_NAME, LKG_STABILITY_SECS};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Instant;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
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
    /// When set (Direct GardenGate compatibility mode), stage this verified backend DLL
    /// directly as `<GameDir>\dinput8.dll` and skip the Rust chain-loader manifest.
    #[serde(default)]
    pub direct_backend_dll_path: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagedServerStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub port: u16,
    pub level_label: String,
    pub started_at: Option<String>,
}

impl Default for ManagedServerStatus {
    fn default() -> Self {
        Self {
            running: false,
            pid: None,
            port: 25201,
            level_label: String::new(),
            started_at: None,
        }
    }
}

pub struct ManagedCypressProcess {
    pub child: Child,
    pub game_dir: PathBuf,
    pub port: u16,
    pub level_label: String,
    pub started_at: String,
}

/// Verified tool DLL metadata supplied to the pure launch planner so planning logic performs
/// zero filesystem, hashing, or UUID side effects.
#[derive(Debug, Clone)]
pub struct ResolvedToolBinary {
    pub path: String,
    pub sha256: String,
}

/// Pure input bundle for [`build_launch_plan`].
#[derive(Debug, Clone)]
pub struct LaunchPlanInputs<'a> {
    pub session_id: String,
    pub game_dir: PathBuf,
    pub proxy_log_path: String,
    pub config: &'a AppConfig,
    pub profile_id: &'a str,
    pub has_enabled_mods: bool,
    pub role_override: Option<ServerRole>,
    /// Verified `PvZ-GW-Map-Loader.dll` metadata, when available for the active mode.
    pub map_loader: Option<ResolvedToolBinary>,
    /// Verified `GW1-CameraTools.dll` metadata, when available for the active mode.
    pub camera_tools: Option<ResolvedToolBinary>,
    /// Verified `GardenGate_GW1.dll` or `Cypress_GW1.dll` metadata for private server modes.
    pub server_backend_dll: Option<ResolvedToolBinary>,
}

/// Pure launch planner for all 4 GW1 modes — performs zero disk, environment, hashing, or RNG I/O.
pub fn build_launch_plan(inputs: &LaunchPlanInputs<'_>) -> Result<LaunchPlan> {
    let exe_path = inputs.game_dir.join(GW1_EXE_NAME);
    let moddata_rel = inputs
        .has_enabled_mods
        .then(|| format!("ModData/{}", inputs.profile_id));
    let moddata_abs = inputs
        .has_enabled_mods
        .then(|| inputs.game_dir.join("ModData").join(inputs.profile_id))
        .map(|p| p.to_string_lossy().into_owned());

    match inputs.config.active_mode {
        LaunchMode::OfficialEa => {
            // Unstage dinput8.dll completely; Official Vanilla is strictly 0-UAC with zero GAME_DATA_DIR
            let args = if inputs.config.official_ea_modded {
                moddata_rel
                    .map(|dp| vec!["-dataPath".to_string(), dp])
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let auto_uac = inputs.config.official_ea_modded
                && inputs.has_enabled_mods
                && inputs.config.auto_restart_ea_service_uac;
            Ok(LaunchPlan {
                session_id: inputs.session_id.clone(),
                mode: LaunchMode::OfficialEa,
                profile_id: inputs.profile_id.to_string(),
                executable: exe_path.to_string_lossy().into_owned(),
                args,
                env_vars: Vec::new(),
                process_local_game_data_dir: if inputs.config.official_ea_modded {
                    moddata_abs
                } else {
                    None
                },
                uses_proxy: false,
                uses_uac_elevation: auto_uac,
                auto_restart_ea_service_uac: auto_uac,
                manifest: None,
                direct_backend_dll_path: None,
            })
        }
        LaunchMode::OfflineAi => {
            let map_loader = inputs
                .map_loader
                .as_ref()
                .ok_or_else(|| LauncherError::MissingTool("PvZ-GW-Map-Loader.dll".into()))?;
            let mut companions = vec![CompanionDllSpec {
                id: "pvz-gw-map-loader".into(),
                dll_path: map_loader.path.clone(),
                expected_sha256: map_loader.sha256.clone(),
                load_timing: LoadTiming::DelayedMs,
                delay_ms: 2500,
                required: true,
            }];
            if inputs.config.offline_ai.enable_cinematic_tools {
                if let Some(cam) = inputs.camera_tools.as_ref() {
                    companions.push(CompanionDllSpec {
                        id: "gw1-cinematic-tools".into(),
                        dll_path: cam.path.clone(),
                        expected_sha256: cam.sha256.clone(),
                        load_timing: LoadTiming::Immediate,
                        delay_ms: 0,
                        required: false,
                    });
                }
            }

            let manifest = LaunchManifest {
                schema_version: 1,
                session_id: inputs.session_id.clone(),
                mode: "offline_ai".into(),
                log_path: inputs.proxy_log_path.clone(),
                server_backend: None,
                companions,
            };
            manifest.validate()?;

            let args = build_offline_ai_args(
                &inputs.config.offline_ai.level_path,
                &inputs.config.offline_ai.layer_inclusion,
                moddata_rel.as_deref(),
            );
            let env_vars = build_direct_launch_env(LaunchMode::OfflineAi, None, &args);

            Ok(LaunchPlan {
                session_id: inputs.session_id.clone(),
                mode: LaunchMode::OfflineAi,
                profile_id: inputs.profile_id.to_string(),
                executable: exe_path.to_string_lossy().into_owned(),
                args,
                env_vars,
                process_local_game_data_dir: moddata_abs,
                uses_proxy: true,
                uses_uac_elevation: false,
                auto_restart_ea_service_uac: false,
                manifest: Some(manifest),
                direct_backend_dll_path: None,
            })
        }
        LaunchMode::Gardengate | LaunchMode::Cypress => {
            let is_gg = inputs.config.active_mode == LaunchMode::Gardengate;
            let mut effective_srv = if is_gg {
                inputs.config.gardengate.clone()
            } else {
                inputs.config.cypress.clone()
            };
            if let Some(role) = inputs.role_override {
                effective_srv.role = role;
            }
            let is_dedicated_cypress = !is_gg && effective_srv.role == ServerRole::Host;
            let force_direct_gg = is_gg && effective_srv.direct_proxy_mode;
            let mut companions = Vec::new();
            if !is_dedicated_cypress && !force_direct_gg && effective_srv.enable_map_loader {
                if let Some(ml) = inputs.map_loader.as_ref() {
                    companions.push(CompanionDllSpec {
                        id: "pvz-gw-map-loader".into(),
                        dll_path: ml.path.clone(),
                        expected_sha256: ml.sha256.clone(),
                        load_timing: LoadTiming::DelayedMs,
                        delay_ms: 2500,
                        required: false,
                    });
                }
            }
            if !is_dedicated_cypress && !force_direct_gg && effective_srv.enable_cinematic_tools {
                if let Some(cam) = inputs.camera_tools.as_ref() {
                    companions.push(CompanionDllSpec {
                        id: "gw1-cinematic-tools".into(),
                        dll_path: cam.path.clone(),
                        expected_sha256: cam.sha256.clone(),
                        load_timing: LoadTiming::Immediate,
                        delay_ms: 0,
                        required: false,
                    });
                }
            }

            let dll_name = if is_gg {
                "GardenGate_GW1.dll"
            } else {
                "Cypress_GW1.dll"
            };
            let backend = inputs
                .server_backend_dll
                .as_ref()
                .ok_or_else(|| LauncherError::MissingTool(dll_name.into()))?;

            let use_direct_gg = force_direct_gg || (is_gg && companions.is_empty());
            let args = build_private_server_args(
                inputs.config.active_mode,
                &effective_srv,
                moddata_rel.as_deref(),
                &effective_srv.server_level_path,
                &effective_srv.server_layer_inclusion,
            );
            let env_vars =
                build_direct_launch_env(inputs.config.active_mode, Some(&effective_srv), &args);

            if use_direct_gg {
                return Ok(LaunchPlan {
                    session_id: inputs.session_id.clone(),
                    mode: inputs.config.active_mode,
                    profile_id: inputs.profile_id.to_string(),
                    executable: exe_path.to_string_lossy().into_owned(),
                    args,
                    env_vars,
                    process_local_game_data_dir: moddata_abs,
                    uses_proxy: true,
                    uses_uac_elevation: false,
                    auto_restart_ea_service_uac: false,
                    manifest: None,
                    direct_backend_dll_path: Some(backend.path.clone()),
                });
            }

            let manifest = LaunchManifest {
                schema_version: 1,
                session_id: inputs.session_id.clone(),
                mode: inputs.config.active_mode.as_str().to_string(),
                log_path: inputs.proxy_log_path.clone(),
                server_backend: Some(ServerBackendSpec {
                    kind: if is_gg {
                        ServerBackendKind::Gardengate
                    } else {
                        ServerBackendKind::Cypress
                    },
                    dll_path: backend.path.clone(),
                    expected_sha256: backend.sha256.clone(),
                    role: format!("{:?}", effective_srv.role).to_ascii_lowercase(),
                    target_ip: effective_srv.target_ip.clone(),
                    port: effective_srv.port,
                    config_path: None,
                }),
                companions,
            };
            manifest.validate()?;

            Ok(LaunchPlan {
                session_id: inputs.session_id.clone(),
                mode: inputs.config.active_mode,
                profile_id: inputs.profile_id.to_string(),
                executable: exe_path.to_string_lossy().into_owned(),
                args,
                env_vars,
                process_local_game_data_dir: moddata_abs,
                uses_proxy: true,
                uses_uac_elevation: false,
                auto_restart_ea_service_uac: false,
                manifest: Some(manifest),
                direct_backend_dll_path: None,
            })
        }
    }
}

/// Builds a deterministic launch plan for any of the 4 supported GW1 modes.
pub fn prepare_launch_plan(
    paths: &PortablePaths,
    config: &AppConfig,
    profile_id: &str,
    has_enabled_mods: bool,
    role_override: Option<ServerRole>,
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
    let proxy_log_path = paths
        .logs_dir
        .join("dinput8-proxy.log")
        .to_string_lossy()
        .into_owned();

    let mut map_loader = None;
    let mut camera_tools = None;
    let mut server_backend_dll = None;

    match config.active_mode {
        LaunchMode::OfficialEa => {}
        LaunchMode::OfflineAi => {
            let ml_path = paths.tools_dir.join("PvZ-GW-Map-Loader.dll");
            let ml_hash = resolve_verified_tool_sha256(
                &ml_path,
                pinned_hashes
                    .get("PvZ-GW-Map-Loader.dll")
                    .map(String::as_str),
                true,
            )?;
            map_loader = Some(ResolvedToolBinary {
                path: ml_path.to_string_lossy().into_owned(),
                sha256: ml_hash,
            });
            if config.offline_ai.enable_cinematic_tools {
                let cam_path = paths.tools_dir.join("GW1-CameraTools.dll");
                if cam_path.is_file() {
                    let cam_hash = resolve_verified_tool_sha256(
                        &cam_path,
                        pinned_hashes.get("GW1-CameraTools.dll").map(String::as_str),
                        false,
                    )?;
                    camera_tools = Some(ResolvedToolBinary {
                        path: cam_path.to_string_lossy().into_owned(),
                        sha256: cam_hash,
                    });
                }
            }
        }
        LaunchMode::Gardengate | LaunchMode::Cypress => {
            let is_gg = config.active_mode == LaunchMode::Gardengate;
            let srv = if is_gg {
                &config.gardengate
            } else {
                &config.cypress
            };
            let role = role_override.unwrap_or(srv.role);
            let is_dedicated_cypress = !is_gg && role == ServerRole::Host;
            let force_direct_gg = is_gg && srv.direct_proxy_mode;
            if !is_dedicated_cypress && !force_direct_gg && srv.enable_map_loader {
                let ml_path = paths.tools_dir.join("PvZ-GW-Map-Loader.dll");
                if ml_path.is_file() {
                    let ml_hash = resolve_verified_tool_sha256(
                        &ml_path,
                        pinned_hashes
                            .get("PvZ-GW-Map-Loader.dll")
                            .map(String::as_str),
                        false,
                    )?;
                    map_loader = Some(ResolvedToolBinary {
                        path: ml_path.to_string_lossy().into_owned(),
                        sha256: ml_hash,
                    });
                }
            }
            if !is_dedicated_cypress && !force_direct_gg && srv.enable_cinematic_tools {
                let cam_path = paths.tools_dir.join("GW1-CameraTools.dll");
                if cam_path.is_file() {
                    let cam_hash = resolve_verified_tool_sha256(
                        &cam_path,
                        pinned_hashes.get("GW1-CameraTools.dll").map(String::as_str),
                        false,
                    )?;
                    camera_tools = Some(ResolvedToolBinary {
                        path: cam_path.to_string_lossy().into_owned(),
                        sha256: cam_hash,
                    });
                }
            }
            let dll_name = if is_gg {
                "GardenGate_GW1.dll"
            } else {
                "Cypress_GW1.dll"
            };
            let dll_path = paths.tools_dir.join(dll_name);
            let dll_hash = resolve_verified_tool_sha256(
                &dll_path,
                pinned_hashes.get(dll_name).map(String::as_str),
                true,
            )?;
            server_backend_dll = Some(ResolvedToolBinary {
                path: dll_path.to_string_lossy().into_owned(),
                sha256: dll_hash,
            });
        }
    }

    build_launch_plan(&LaunchPlanInputs {
        session_id,
        game_dir,
        proxy_log_path,
        config,
        profile_id,
        has_enabled_mods,
        role_override,
        map_loader,
        camera_tools,
        server_backend_dll,
    })
}

fn stage_proxy_for_plan(paths: &PortablePaths, game_dir: &Path, plan: &LaunchPlan) -> Result<()> {
    let proxy_src = match plan.direct_backend_dll_path {
        Some(ref direct) => PathBuf::from(direct),
        None => paths.tools_dir.join("dinput8.dll"),
    };
    if !proxy_src.is_file() {
        return Err(LauncherError::MissingTool(proxy_src.display().to_string()));
    }
    let proxy_dst = game_dir.join("dinput8.dll");
    let needs_copy = match (proxy_dst.is_file(), sha256_file(&proxy_src)) {
        (true, Ok(src_sha)) => sha256_file(&proxy_dst)
            .map(|dst_sha| !dst_sha.eq_ignore_ascii_case(&src_sha))
            .unwrap_or(true),
        _ => true,
    };
    if needs_copy {
        fs::copy(&proxy_src, &proxy_dst)?;
    }
    let manifest_path = game_dir.join(LAUNCH_MANIFEST_FILENAME);
    if let Some(ref manifest) = plan.manifest {
        let serialized = serde_json::to_string_pretty(manifest)?;
        write_bytes_atomic(&manifest_path, serialized.as_bytes())?;
    } else if manifest_path.is_file() {
        let _ = fs::remove_file(&manifest_path);
    }
    Ok(())
}

/// Copies a bounded tail of `<GameDir>\GardenGate.log` (up to 2 MiB; falling back to legacy
/// `Gate.log` if present) into portable `data/logs/gardengate.log` so GardenGate hook
/// diagnostics survive session cleanup and appear inside Diagnostics.
pub fn capture_gardengate_log(game_dir: &Path, logs_dir: &Path) {
    const MAX_CAPTURE_BYTES: u64 = 2 * 1024 * 1024;
    let Some(src) = ["GardenGate.log", "Gate.log"]
        .into_iter()
        .map(|name| game_dir.join(name))
        .find(|p| p.is_file())
    else {
        return;
    };
    let Ok(mut file) = fs::File::open(&src) else {
        return;
    };
    let Ok(meta) = file.metadata() else {
        return;
    };
    use std::io::{Read, Seek, SeekFrom};
    let len = meta.len();
    let truncated = len > MAX_CAPTURE_BYTES;
    if truncated && file.seek(SeekFrom::Start(len - MAX_CAPTURE_BYTES)).is_err() {
        return;
    }
    let mut buf = Vec::with_capacity(len.min(MAX_CAPTURE_BYTES) as usize);
    if file.take(MAX_CAPTURE_BYTES).read_to_end(&mut buf).is_err() {
        return;
    }
    let slice = if truncated {
        match buf.iter().position(|&b| b == b'\n') {
            Some(pos) if pos + 1 < buf.len() => &buf[pos + 1..],
            _ => buf.as_slice(),
        }
    } else {
        buf.as_slice()
    };
    let _ = fs::create_dir_all(logs_dir);
    let _ = fs::write(logs_dir.join("gardengate.log"), slice);
}

/// Starts a managed Cypress Dedicated Server process without blocking on exit.
/// Stages `dinput8.dll` and `launch_manifest.json`, spawns GW1 in `-server` mode, and waits
/// briefly on Windows so `dinput8.dll` finishes reading `launch_manifest.json` before a local
/// Cypress client overwrites it.
pub fn spawn_managed_cypress_server(
    paths: &PortablePaths,
    plan: &LaunchPlan,
    port: u16,
    level_label: String,
) -> Result<ManagedCypressProcess> {
    let exe = PathBuf::from(&plan.executable);
    let game_dir = exe
        .parent()
        .ok_or_else(|| LauncherError::InvalidGameDir(plan.executable.clone()))?
        .to_path_buf();

    stage_proxy_for_plan(paths, &game_dir, plan)?;

    let server_log_path = paths.logs_dir.join("cypress-server.log");
    let _ = fs::create_dir_all(&paths.logs_dir);

    let mut cmd = Command::new(&plan.executable);
    cmd.current_dir(&game_dir).args(&plan.args);
    for (key, val) in &plan.env_vars {
        cmd.env(key, val);
    }
    if let Some(ref gd_dir) = plan.process_local_game_data_dir {
        cmd.env("GAME_DATA_DIR", gd_dir);
    }
    if let Ok(log_file) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&server_log_path)
    {
        if let Ok(err_file) = log_file.try_clone() {
            cmd.stdout(Stdio::from(log_file))
                .stderr(Stdio::from(err_file));
        }
    }

    let mut child = cmd.spawn().map_err(|e| {
        LauncherError::Process(format!("failed to start Cypress dedicated server: {e}"))
    })?;

    #[cfg(windows)]
    std::thread::sleep(std::time::Duration::from_millis(1200));

    if let Ok(Some(status)) = child.try_wait() {
        let tail = fs::read_to_string(&server_log_path)
            .ok()
            .map(|raw| {
                let lines: Vec<&str> = raw.lines().collect();
                let start = lines.len().saturating_sub(8);
                lines[start..].join(" | ")
            })
            .unwrap_or_default();
        let detail = if tail.is_empty() {
            format!("Cypress dedicated server exited immediately (status: {status})")
        } else {
            format!("Cypress dedicated server exited immediately (status: {status}): {tail}")
        };
        return Err(LauncherError::Process(detail));
    }

    let started_at = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string());

    Ok(ManagedCypressProcess {
        child,
        game_dir,
        port,
        level_label,
        started_at,
    })
}

/// Terminates a running managed Cypress Dedicated Server process and optionally unstages
/// `dinput8.dll` / `launch_manifest.json` from `<GameDir>`.
pub fn stop_managed_cypress_server(
    mut proc: ManagedCypressProcess,
    unstage_proxy: bool,
) -> Result<()> {
    let _ = proc.child.kill();
    let _ = proc.child.wait();
    if unstage_proxy {
        let _ = unstage_proxy_from_game_dir(&proc.game_dir);
    }
    Ok(())
}

/// Executes the prepared launch plan, staging or unstaging `dinput8.dll`, wrapping with
/// `ActiveSessionGuard`, monitoring until GW1 exits (including EA App DRM relaunch handoffs),
/// and reporting 45s LKG eligibility.
pub fn execute_launch_plan(
    paths: &PortablePaths,
    plan: &LaunchPlan,
) -> Result<LaunchSessionOutcome> {
    execute_launch_plan_with_options(paths, plan, false)
}

pub fn execute_launch_plan_with_options(
    paths: &PortablePaths,
    plan: &LaunchPlan,
    preserve_proxy_on_exit: bool,
) -> Result<LaunchSessionOutcome> {
    let exe = PathBuf::from(&plan.executable);
    let game_dir = exe
        .parent()
        .ok_or_else(|| LauncherError::InvalidGameDir(plan.executable.clone()))?;

    let will_mutate_hkcu =
        plan.mode == LaunchMode::OfficialEa && plan.process_local_game_data_dir.is_some();
    let prev_hkcu = if will_mutate_hkcu {
        read_hkcu_game_data_dir()
    } else {
        None
    };

    // Arm the crash-recovery sentinel BEFORE staging proxy files or mutating HKCU\Environment
    // so any failure or termination mid-staging is cleaned up automatically on Drop or next boot.
    let mut guard = ActiveSessionGuard::begin(
        paths.session_guard_path.clone(),
        build_guard_record(
            plan.session_id.clone(),
            plan.mode,
            game_dir,
            plan.uses_proxy,
            will_mutate_hkcu,
            prev_hkcu,
        ),
    )?;

    let mut mutated_hkcu = false;
    let proxy_status_path = paths.logs_dir.join(PROXY_STATUS_FILENAME);
    if plan.uses_proxy {
        // Clear any stale status report before spawning the new session
        let _ = fs::remove_file(&proxy_status_path);
        stage_proxy_for_plan(paths, game_dir, plan)?;
    } else {
        // Strictly unstage proxy artifacts on Official EA launches
        unstage_proxy_from_game_dir(game_dir)?;
        if let Some(ref gd_dir) = plan.process_local_game_data_dir {
            set_hkcu_game_data_dir(gd_dir)?;
            mutated_hkcu = true;
        }
    }

    // Official EA Modded only: first attempt an unprivileged EADesktop.exe refresh with explicit
    // GAME_DATA_DIR inheritance (zero UAC); escalate to EABackgroundService restart only if the
    // user explicitly opted into `auto_restart_ea_service_uac`.
    if plan.mode == LaunchMode::OfficialEa && mutated_hkcu {
        let cycled = cycle_ea_desktop_unprivileged(plan.process_local_game_data_dir.as_deref());
        if plan.auto_restart_ea_service_uac && request_on_demand_ea_service_restart()? {
            guard.mark_escalated_ea_service_restart()?;
        }
        if cycled {
            // Allow EADesktop to finish binding its IPC listener before spawning GW1.
            std::thread::sleep(std::time::Duration::from_millis(2000));
        }
    }

    let started = Instant::now();
    let mut cmd = Command::new(&plan.executable);
    cmd.current_dir(game_dir).args(&plan.args);
    for (key, val) in &plan.env_vars {
        cmd.env(key, val);
    }
    if let Some(ref gd_dir) = plan.process_local_game_data_dir {
        cmd.env("GAME_DATA_DIR", gd_dir);
    } else if plan.mode == LaunchMode::OfficialEa {
        cmd.env_remove("GAME_DATA_DIR");
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| LauncherError::Process(format!("failed to spawn GW1: {e}")))?;

    let status = child
        .wait()
        .map_err(|e| LauncherError::Process(format!("failed waiting on GW1: {e}")))?;

    // On Official EA launches, EA App DRM often intercepts the initial process and relaunches
    // PVZ.Main_Win64_Retail.exe asynchronously under EADesktop. Wait for the relaunched instance
    // (or any still-running GW1 process) so HKCU\Environment\GAME_DATA_DIR is not wiped prematurely.
    let mut waited_ea_relaunch = false;
    if plan.mode == LaunchMode::OfficialEa && started.elapsed().as_secs() < 30 {
        waited_ea_relaunch = wait_for_ea_relaunched_gw1_exit();
    }

    let duration_secs = started.elapsed().as_secs();
    let exit_code = status.code();
    let qualified_for_lkg =
        duration_secs >= LKG_STABILITY_SECS && (exit_code == Some(0) || waited_ea_relaunch);

    if plan.mode == LaunchMode::Gardengate {
        capture_gardengate_log(game_dir, &paths.logs_dir);
    }

    guard.finish_preserving_proxy(preserve_proxy_on_exit)?;

    let proxy_status = if plan.uses_proxy && plan.direct_backend_dll_path.is_none() {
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
/// before staging `launch_manifest.json` (refusing tampered binaries). Fails fast with
/// `LauncherError::MissingTool` when a required tool DLL is not present on disk.
fn resolve_verified_tool_sha256(
    path: &Path,
    pinned_sha: Option<&str>,
    required: bool,
) -> Result<String> {
    if !path.is_file() {
        if required {
            return Err(LauncherError::MissingTool(path.display().to_string()));
        }
        return Ok(pinned_sha.unwrap_or("pending_staging").to_string());
    }
    let actual = sha256_file(path)?;
    if let Some(expected) = pinned_sha {
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(LauncherError::Process(format!(
                "integrity mismatch for {} (expected {}, got {})",
                path.display(),
                expected,
                actual
            )));
        }
        return Ok(expected.to_string());
    }
    Ok(actual)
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
fn wait_for_ea_relaunched_gw1_exit() -> bool {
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
    saw_game
}

#[cfg(not(windows))]
fn wait_for_ea_relaunched_gw1_exit() -> bool {
    false
}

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

        let plan = prepare_launch_plan(&paths, &cfg, "official-safe", true, None).unwrap();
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

        let plan = prepare_launch_plan(&paths, &cfg, "private", true, None).unwrap();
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

        let host_plan =
            prepare_launch_plan(&paths, &cfg, "private", true, Some(ServerRole::Host)).unwrap();
        assert!(host_plan.args.contains(&"-server".to_string()));
        assert!(host_plan.manifest.unwrap().companions.is_empty());
    }

    #[test]
    fn gardengate_direct_mode_stages_backend_dll_without_manifest_and_captures_gate_log() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();
        fs::write(paths.tools_dir.join("GardenGate_GW1.dll"), b"gg-dll").unwrap();
        fs::write(paths.tools_dir.join("PvZ-GW-Map-Loader.dll"), b"ml-dll").unwrap();
        let game_dir = tmp.path().join("GW1");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join(GW1_EXE_NAME), b"MZ").unwrap();
        // Seed a stale manifest to confirm direct mode cleans it up.
        fs::write(game_dir.join(LAUNCH_MANIFEST_FILENAME), b"{}").unwrap();

        let mut cfg = AppConfig {
            gw1_install_dir: Some(game_dir.to_string_lossy().into_owned()),
            active_mode: LaunchMode::Gardengate,
            ..Default::default()
        };
        cfg.gardengate.direct_proxy_mode = true;

        let plan = prepare_launch_plan(&paths, &cfg, "private", false, None).unwrap();
        assert!(plan.uses_proxy);
        assert!(plan.manifest.is_none());
        assert!(plan.direct_backend_dll_path.is_some());

        stage_proxy_for_plan(&paths, &game_dir, &plan).unwrap();
        assert_eq!(fs::read(game_dir.join("dinput8.dll")).unwrap(), b"gg-dll");
        assert!(!game_dir.join(LAUNCH_MANIFEST_FILENAME).exists());

        fs::write(game_dir.join("GardenGate.log"), b"[GardenGate] init ok\n").unwrap();
        capture_gardengate_log(&game_dir, &paths.logs_dir);
        assert_eq!(
            fs::read_to_string(paths.logs_dir.join("gardengate.log")).unwrap(),
            "[GardenGate] init ok\n"
        );
    }

    fn fake_tool(path: &str, ch: char) -> ResolvedToolBinary {
        ResolvedToolBinary {
            path: path.into(),
            sha256: std::iter::repeat_n(ch, 64).collect(),
        }
    }

    #[test]
    fn pure_build_launch_plan_covers_all_four_modes_without_disk_io() {
        let game_dir = PathBuf::from(r"C:\Games\GW1");

        // 1. Official Vanilla vs Modded
        let mut cfg = AppConfig {
            active_mode: LaunchMode::OfficialEa,
            official_ea_modded: false,
            auto_restart_ea_service_uac: true,
            ..Default::default()
        };
        let vanilla = build_launch_plan(&LaunchPlanInputs {
            session_id: "ll-pure-1".into(),
            game_dir: game_dir.clone(),
            proxy_log_path: r"C:\LL\data\logs\dinput8-proxy.log".into(),
            config: &cfg,
            profile_id: "official-safe",
            has_enabled_mods: true,
            role_override: None,
            map_loader: None,
            camera_tools: None,
            server_backend_dll: None,
        })
        .unwrap();
        assert!(!vanilla.uses_proxy);
        assert!(!vanilla.uses_uac_elevation);
        assert!(vanilla.args.is_empty());
        assert!(vanilla.process_local_game_data_dir.is_none());

        cfg.official_ea_modded = true;
        let modded = build_launch_plan(&LaunchPlanInputs {
            session_id: "ll-pure-2".into(),
            game_dir: game_dir.clone(),
            proxy_log_path: r"C:\LL\data\logs\dinput8-proxy.log".into(),
            config: &cfg,
            profile_id: "official-safe",
            has_enabled_mods: true,
            role_override: None,
            map_loader: None,
            camera_tools: None,
            server_backend_dll: None,
        })
        .unwrap();
        assert!(modded.uses_uac_elevation);
        assert_eq!(modded.args, vec!["-dataPath", "ModData/official-safe"]);

        // 2. Offline AI requires Map Loader and optionally chains CameraTools
        cfg.active_mode = LaunchMode::OfflineAi;
        cfg.offline_ai.enable_cinematic_tools = true;
        assert!(matches!(
            build_launch_plan(&LaunchPlanInputs {
                session_id: "ll-pure-3".into(),
                game_dir: game_dir.clone(),
                proxy_log_path: r"C:\LL\data\logs\dinput8-proxy.log".into(),
                config: &cfg,
                profile_id: "private",
                has_enabled_mods: false,
                role_override: None,
                map_loader: None,
                camera_tools: None,
                server_backend_dll: None,
            }),
            Err(LauncherError::MissingTool(_))
        ));
        let offline = build_launch_plan(&LaunchPlanInputs {
            session_id: "ll-pure-4".into(),
            game_dir: game_dir.clone(),
            proxy_log_path: r"C:\LL\data\logs\dinput8-proxy.log".into(),
            config: &cfg,
            profile_id: "private",
            has_enabled_mods: true,
            role_override: None,
            map_loader: Some(fake_tool("PvZ-GW-Map-Loader.dll", '1')),
            camera_tools: Some(fake_tool("GW1-CameraTools.dll", '2')),
            server_backend_dll: None,
        })
        .unwrap();
        assert_eq!(offline.manifest.unwrap().companions.len(), 2);

        // 3. GardenGate Listen Host and Direct fallback when companions are absent
        cfg.active_mode = LaunchMode::Gardengate;
        cfg.gardengate.direct_proxy_mode = false;
        let gg_host = build_launch_plan(&LaunchPlanInputs {
            session_id: "ll-pure-5".into(),
            game_dir: game_dir.clone(),
            proxy_log_path: r"C:\LL\data\logs\dinput8-proxy.log".into(),
            config: &cfg,
            profile_id: "private",
            has_enabled_mods: false,
            role_override: Some(ServerRole::Host),
            map_loader: None,
            camera_tools: None,
            server_backend_dll: Some(fake_tool("GardenGate_GW1.dll", '3')),
        })
        .unwrap();
        assert!(gg_host.args.contains(&"-server".to_string()));
        assert!(gg_host.manifest.is_none());
        assert_eq!(
            gg_host.direct_backend_dll_path.as_deref(),
            Some("GardenGate_GW1.dll")
        );

        // 4. Cypress Dedicated Host omits client companions and preserves TeamDeathMatch0 casing
        cfg.active_mode = LaunchMode::Cypress;
        cfg.cypress.server_layer_inclusion = "GameMode=TeamDeathMatch0;TOD=Day".into();
        let cypress_host = build_launch_plan(&LaunchPlanInputs {
            session_id: "ll-pure-6".into(),
            game_dir,
            proxy_log_path: r"C:\LL\data\logs\dinput8-proxy.log".into(),
            config: &cfg,
            profile_id: "private",
            has_enabled_mods: false,
            role_override: Some(ServerRole::Host),
            map_loader: Some(fake_tool("PvZ-GW-Map-Loader.dll", '1')),
            camera_tools: Some(fake_tool("GW1-CameraTools.dll", '2')),
            server_backend_dll: Some(fake_tool("Cypress_GW1.dll", '4')),
        })
        .unwrap();
        assert!(cypress_host
            .args
            .iter()
            .any(|a| a.contains("GameMode=TeamDeathMatch0")));
        assert!(cypress_host.manifest.unwrap().companions.is_empty());
    }
}
