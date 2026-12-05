// LawnLauncher — Typed Tauri v2 IPC Commands
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::theme::{read_windows_theme, OsThemePayload};
use crate::tray::{drop_webview_to_tray, restore_webview_from_tray};
use gw1_assets::downloader::{
    build_http_client, check_free_disk_space_2x, download_verified_asset,
    extract_verified_tool_zip, DownloadProgress,
};
use gw1_assets::importer::{
    commit_inspected_mods, extract_and_inspect_mod_source, find_curated_download_candidates,
    resolve_user_downloads_dir, InspectedExtractedMod,
};
use gw1_assets::manifest::ModsManifest;
use gw1_assets::updater::{
    check_github_app_update, has_app_rollback_backups, stage_app_update_zip,
    verify_zip_against_sha256sums, write_detached_swapper_script, AppUpdateCheck,
};
use gw1_core::config::AppConfig;
use gw1_core::db::StateStore;
use gw1_core::guardrails::evaluate_guardrails;
use gw1_core::models::{
    GuardrailFinding, LaunchMode, LkgSnapshot, ModProfile, ModRecord, ToolStatusRecord,
};
use gw1_core::paths::PortablePaths;
use gw1_frosty_bridge::{compile_profile_moddata, FrostyProgressEvent};
use gw1_launcher::diagnostics::{
    export_diagnostics_zip, panic_vanilla_reset, read_tail_log, run_diagnostics_checks,
    DiagnosticsSnapshot, PanicResetReport,
};
use gw1_launcher::discovery::{discover_gw1_installation, DiscoveryReport};
use gw1_launcher::presets::{verified_offline_presets, OfflineMapPreset};
use gw1_launcher::process::{execute_launch_plan, prepare_launch_plan, LaunchSessionOutcome};
use gw1_launcher::session_guard::{
    record_manual_ea_service_restart_in_guard, recover_stale_session_on_boot,
    request_on_demand_ea_service_restart, RecoveryReport,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};

pub struct SharedAppState {
    pub paths: PortablePaths,
    pub config: Mutex<AppConfig>,
    pub store: Mutex<StateStore>,
    pub http: reqwest::Client,
    pub boot_recovery: RecoveryReport,
    pub last_session_outcome: Mutex<Option<LaunchSessionOutcome>>,
    pub last_launch_error: Mutex<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapPayload {
    pub app_version: String,
    pub portable_root: String,
    pub in_protected_program_files: bool,
    pub config: AppConfig,
    pub os_theme: OsThemePayload,
    pub discovery: DiscoveryReport,
    pub boot_recovery: RecoveryReport,
    pub mods: Vec<ModRecord>,
    pub tools: Vec<ToolStatusRecord>,
    pub profiles: Vec<ModProfile>,
    pub offline_presets: Vec<OfflineMapPreset>,
    pub rollback_app_available: bool,
    pub latest_lkg: Option<LkgSnapshot>,
    pub last_session_outcome: Option<LaunchSessionOutcome>,
    pub last_launch_error: Option<String>,
}

fn map_err<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

#[tauri::command]
pub fn get_bootstrap_state(state: State<'_, SharedAppState>) -> Result<BootstrapPayload, String> {
    let config = state.config.lock().map_err(map_err)?.clone();
    let store = state.store.lock().map_err(map_err)?;
    let mods = store.list_mods().map_err(map_err)?;
    let profiles = store.list_profiles().map_err(map_err)?;
    let active_profile = config.profile_for_mode(config.active_mode);
    let latest_lkg = store
        .latest_lkg_snapshot(&active_profile)
        .map_err(map_err)?;
    drop(store);

    let tools = if state.paths.manifest_path.is_file() {
        ModsManifest::load(&state.paths.manifest_path)
            .map(|m| m.list_tool_statuses(&state.paths))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let discovery = discover_gw1_installation(config.gw1_install_dir.as_deref());
    let last_session_outcome = state.last_session_outcome.lock().map_err(map_err)?.clone();
    let last_launch_error = state.last_launch_error.lock().map_err(map_err)?.clone();

    Ok(BootstrapPayload {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        portable_root: state.paths.root.to_string_lossy().into_owned(),
        in_protected_program_files: state.paths.is_in_protected_program_files(),
        config,
        os_theme: read_windows_theme(),
        discovery,
        boot_recovery: state.boot_recovery.clone(),
        mods,
        tools,
        profiles,
        offline_presets: verified_offline_presets(),
        rollback_app_available: has_app_rollback_backups(&state.paths),
        latest_lkg,
        last_session_outcome,
        last_launch_error,
    })
}

#[tauri::command]
pub fn save_app_config(
    state: State<'_, SharedAppState>,
    new_config: AppConfig,
) -> Result<AppConfig, String> {
    new_config
        .save_atomic(&state.paths.config_path)
        .map_err(map_err)?;
    let mut guard = state.config.lock().map_err(map_err)?;
    *guard = new_config.clone();
    Ok(new_config)
}

#[tauri::command]
pub fn set_mode_and_profile(
    state: State<'_, SharedAppState>,
    mode: LaunchMode,
    profile_id: Option<String>,
) -> Result<AppConfig, String> {
    let mut cfg = state.config.lock().map_err(map_err)?;
    cfg.active_mode = mode;
    if let Some(pid) = profile_id {
        cfg.bind_profile_for_mode(mode, pid);
    }
    cfg.save_atomic(&state.paths.config_path).map_err(map_err)?;
    Ok(cfg.clone())
}

#[tauri::command]
pub fn toggle_profile_mod(
    state: State<'_, SharedAppState>,
    profile_id: String,
    mod_id: String,
    enabled: bool,
) -> Result<ModProfile, String> {
    let store = state.store.lock().map_err(map_err)?;
    store
        .set_profile_mod_enabled(&profile_id, &mod_id, enabled)
        .map_err(map_err)?;
    store.get_profile(&profile_id).map_err(map_err)
}

#[tauri::command]
pub fn reorder_profile_mods(
    state: State<'_, SharedAppState>,
    profile_id: String,
    ordered_mod_ids: Vec<String>,
) -> Result<ModProfile, String> {
    let store = state.store.lock().map_err(map_err)?;
    store
        .set_profile_load_order(&profile_id, &ordered_mod_ids)
        .map_err(map_err)?;
    store.get_profile(&profile_id).map_err(map_err)
}

#[tauri::command]
pub fn create_mod_profile(
    state: State<'_, SharedAppState>,
    id: String,
    name: String,
    description: String,
) -> Result<Vec<ModProfile>, String> {
    let store = state.store.lock().map_err(map_err)?;
    store
        .create_profile(&id, &name, &description)
        .map_err(map_err)?;
    store.list_profiles().map_err(map_err)
}

#[tauri::command]
pub async fn import_local_mod_file(
    state: State<'_, SharedAppState>,
    file_path: String,
) -> Result<Vec<ModRecord>, String> {
    let paths = state.paths.clone();
    let src = PathBuf::from(file_path);
    let inspected =
        tokio::task::spawn_blocking(move || extract_and_inspect_mod_source(&paths, &src))
            .await
            .map_err(map_err)?
            .map_err(map_err)?;

    let store = state.store.lock().map_err(map_err)?;
    commit_inspected_mods(&state.paths, &store, inspected).map_err(map_err)
}

#[tauri::command]
pub async fn scan_downloads_for_mods(
    state: State<'_, SharedAppState>,
) -> Result<Vec<ModRecord>, String> {
    let Some(downloads_dir) = resolve_user_downloads_dir() else {
        return Ok(Vec::new());
    };
    let uninstalled: Vec<ModRecord> = {
        let store = state.store.lock().map_err(map_err)?;
        store
            .list_mods()
            .map_err(map_err)?
            .into_iter()
            .filter(|m| !m.local_import && !m.installed)
            .collect()
    };
    if uninstalled.is_empty() {
        return Ok(Vec::new());
    }

    let paths = state.paths.clone();
    let inspected_batches: Vec<Vec<InspectedExtractedMod>> =
        tokio::task::spawn_blocking(move || {
            let candidates = find_curated_download_candidates(&downloads_dir, &uninstalled);
            let mut batches = Vec::new();
            for cand in candidates {
                if let Ok(items) = extract_and_inspect_mod_source(&paths, &cand) {
                    batches.push(items);
                }
            }
            batches
        })
        .await
        .map_err(map_err)?;

    let store = state.store.lock().map_err(map_err)?;
    let mut matched = Vec::new();
    for batch in inspected_batches {
        if let Ok(committed) = commit_inspected_mods(&state.paths, &store, batch) {
            for rec in committed {
                if !rec.local_import {
                    matched.push(rec);
                }
            }
        }
    }
    Ok(matched)
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let allowed = url.starts_with("https://www.nexusmods.com/")
        || url.starts_with("https://gamebanana.com/")
        || url.starts_with("https://github.com/");
    if !allowed {
        return Err("Blocked external URL outside allowlisted mod hosts.".into());
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", &url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(map_err)?;
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
    }
    Ok(())
}

#[tauri::command]
pub async fn download_manifest_asset(
    app: AppHandle,
    state: State<'_, SharedAppState>,
    asset_id: String,
) -> Result<(), String> {
    let manifest = ModsManifest::load(&state.paths.manifest_path).map_err(map_err)?;
    if let Some(tool) = manifest.tools.iter().find(|t| t.id == asset_id) {
        let url = manifest.asset_url(&tool.asset_filename);
        let is_zip = tool.asset_filename.to_ascii_lowercase().ends_with(".zip");
        if is_zip {
            if tool.size_bytes > 0 {
                check_free_disk_space_2x(
                    &state.paths.tools_dir,
                    &tool.asset_filename,
                    tool.size_bytes,
                )
                .map_err(map_err)?;
            }
            let staged_zip = state.paths.update_staging_dir.join(&tool.asset_filename);
            download_verified_asset(
                &state.http,
                &asset_id,
                &url,
                &staged_zip,
                &tool.sha256,
                |progress: DownloadProgress| {
                    let _ = app.emit("assets://progress", &progress);
                },
            )
            .await
            .map_err(map_err)?;
            extract_verified_tool_zip(&staged_zip, &state.paths.tools_dir).map_err(map_err)?;
            let _ = std::fs::remove_file(&staged_zip);
        } else {
            let dest = state.paths.root.join(&tool.install_relpath);
            download_verified_asset(
                &state.http,
                &asset_id,
                &url,
                &dest,
                &tool.sha256,
                |progress: DownloadProgress| {
                    let _ = app.emit("assets://progress", &progress);
                },
            )
            .await
            .map_err(map_err)?;
        }
    } else if let Some(m) = manifest.mods.iter().find(|m| m.id == asset_id) {
        // Require at least 2x asset size free disk space before downloading Tier 2 Heavy mods
        if m.tier.eq_ignore_ascii_case("heavy") && m.size_bytes > 0 {
            check_free_disk_space_2x(&state.paths.mods_heavy_dir, &m.asset_filename, m.size_bytes)
                .map_err(map_err)?;
        }
        let url = manifest.asset_url(&m.asset_filename);
        let dest = state.paths.root.join(&m.install_relpath);
        download_verified_asset(
            &state.http,
            &asset_id,
            &url,
            &dest,
            &m.sha256,
            |progress: DownloadProgress| {
                let _ = app.emit("assets://progress", &progress);
            },
        )
        .await
        .map_err(map_err)?;
    } else {
        return Err(format!(
            "asset '{asset_id}' not found in mods-manifest.json"
        ));
    }

    let store = state.store.lock().map_err(map_err)?;
    manifest
        .sync_to_store(&state.paths, &store)
        .map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn evaluate_launch_guardrails(
    state: State<'_, SharedAppState>,
    mode: LaunchMode,
    profile_id: String,
) -> Result<Vec<GuardrailFinding>, String> {
    let cfg = state.config.lock().map_err(map_err)?.clone();
    let store = state.store.lock().map_err(map_err)?;
    let all_mods = store.list_mods().map_err(map_err)?;
    let profile = store.get_profile(&profile_id).map_err(map_err)?;
    let enabled_ids: Vec<&str> = profile
        .mods
        .iter()
        .filter(|e| e.enabled)
        .map(|e| e.mod_id.as_str())
        .collect();
    let enabled_refs: Vec<&ModRecord> = all_mods
        .iter()
        .filter(|m| enabled_ids.contains(&m.id.as_str()))
        .collect();

    let cam_enabled = match mode {
        LaunchMode::OfflineAi => cfg.offline_ai.enable_cinematic_tools,
        LaunchMode::Gardengate => cfg.gardengate.enable_cinematic_tools,
        LaunchMode::Cypress => cfg.cypress.enable_cinematic_tools,
        LaunchMode::OfficialEa => false,
    };

    Ok(evaluate_guardrails(mode, &enabled_refs, cam_enabled))
}

#[tauri::command]
pub async fn launch_gw1(
    app: AppHandle,
    state: State<'_, SharedAppState>,
    profile_id: String,
    disable_mod_ids: Vec<String>,
) -> Result<LaunchSessionOutcome, String> {
    let cfg = state.config.lock().map_err(map_err)?.clone();
    let (enabled_mod_paths, enabled_mod_ids) = {
        let store = state.store.lock().map_err(map_err)?;
        if !disable_mod_ids.is_empty() {
            for id in &disable_mod_ids {
                let _ = store.set_profile_mod_enabled(&profile_id, id, false);
            }
        }
        let profile = store.get_profile(&profile_id).map_err(map_err)?;
        let all_mods = store.list_mods().map_err(map_err)?;
        let mut paths_vec = Vec::new();
        let mut ids_vec = Vec::new();
        for entry in profile.mods.iter().filter(|e| e.enabled) {
            if let Some(m) = all_mods.iter().find(|x| x.id == entry.mod_id) {
                paths_vec.push((state.paths.root.join(&m.source_relpath), m.sha256.clone()));
                ids_vec.push(m.id.clone());
            }
        }
        (paths_vec, ids_vec)
    };

    let has_mods = !enabled_mod_paths.is_empty()
        && (cfg.active_mode != LaunchMode::OfficialEa || cfg.official_ea_modded);

    if has_mods {
        let game_dir = PathBuf::from(
            cfg.gw1_install_dir
                .as_deref()
                .ok_or_else(|| "GW1 install path is not configured".to_string())?,
        );
        let worker_exe = state.paths.tools_dir.join("gw1-frosty-worker.exe");

        // Read cached fingerprint and drop MutexGuard BEFORE .await so future stays Send.
        let cached_fp = {
            let store = state.store.lock().map_err(map_err)?;
            store.get_build_fingerprint(&profile_id).map_err(map_err)?
        };

        let build_outcome = compile_profile_moddata(
            cached_fp.as_deref(),
            &worker_exe,
            &game_dir,
            &profile_id,
            &enabled_mod_paths,
            |ev: FrostyProgressEvent| {
                let _ = app.emit("frosty://progress", &ev);
            },
        )
        .await
        .map_err(map_err)?;

        if !build_outcome.cache_hit {
            let store = state.store.lock().map_err(map_err)?;
            store
                .set_build_fingerprint(&profile_id, &build_outcome.fingerprint)
                .map_err(map_err)?;
        }
    }

    // Clear prior session banners right before launching
    if let Ok(mut slot) = state.last_session_outcome.lock() {
        *slot = None;
    }
    if let Ok(mut err_slot) = state.last_launch_error.lock() {
        *err_slot = None;
    }

    let plan = prepare_launch_plan(&state.paths, &cfg, &profile_id, has_mods).map_err(map_err)?;

    if cfg.tray_memory_drop {
        let tip = format!(
            "LawnLauncher — Playing GW1 ({})",
            cfg.active_mode.display_name()
        );
        drop_webview_to_tray(&app, &tip);
    }

    let paths_clone = state.paths.clone();
    let launch_res = tokio::task::spawn_blocking(move || execute_launch_plan(&paths_clone, &plan))
        .await
        .map_err(map_err)
        .and_then(|inner| inner.map_err(map_err));

    match launch_res {
        Ok(outcome) => {
            if outcome.qualified_for_lkg && has_mods {
                if let Ok(store) = state.store.lock() {
                    let _ = store.record_lkg_snapshot(
                        &profile_id,
                        cfg.active_mode,
                        outcome.duration_secs,
                        &enabled_mod_ids,
                    );
                }
            }

            // Persist outcome in SharedAppState BEFORE restoring WebView2 so a freshly recreated
            // window immediately receives it via get_bootstrap_state (even after tray drop).
            if let Ok(mut slot) = state.last_session_outcome.lock() {
                *slot = Some(outcome.clone());
            }

            if cfg.tray_memory_drop {
                restore_webview_from_tray(&app);
            } else {
                let _ = app.emit("launch://finished", &outcome);
            }

            Ok(outcome)
        }
        Err(err_msg) => {
            if let Ok(mut err_slot) = state.last_launch_error.lock() {
                *err_slot = Some(err_msg.clone());
            }
            if cfg.tray_memory_drop {
                restore_webview_from_tray(&app);
            }
            Err(err_msg)
        }
    }
}

#[tauri::command]
pub fn restart_ea_background_service_uac(state: State<'_, SharedAppState>) -> Result<bool, String> {
    let ok = request_on_demand_ea_service_restart().map_err(map_err)?;
    if ok {
        let _ = record_manual_ea_service_restart_in_guard(&state.paths.session_guard_path);
    }
    Ok(ok)
}

#[tauri::command]
pub fn dismiss_last_session_outcome(state: State<'_, SharedAppState>) -> Result<(), String> {
    *state.last_session_outcome.lock().map_err(map_err)? = None;
    *state.last_launch_error.lock().map_err(map_err)? = None;
    Ok(())
}

#[tauri::command]
pub fn get_diagnostics(state: State<'_, SharedAppState>) -> Result<DiagnosticsSnapshot, String> {
    let cfg = state.config.lock().map_err(map_err)?.clone();
    Ok(run_diagnostics_checks(&state.paths, &cfg))
}

#[tauri::command]
pub fn get_log_tail(state: State<'_, SharedAppState>, log_name: String) -> String {
    read_tail_log(&state.paths, &log_name, 200)
}

#[tauri::command]
pub fn export_diagnostics_archive(
    state: State<'_, SharedAppState>,
    output_path: String,
) -> Result<String, String> {
    let cfg = state.config.lock().map_err(map_err)?.clone();
    let out =
        export_diagnostics_zip(&state.paths, &cfg, &PathBuf::from(output_path)).map_err(map_err)?;
    Ok(out.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn rollback_lkg_profile(
    state: State<'_, SharedAppState>,
    profile_id: String,
) -> Result<Option<LkgSnapshot>, String> {
    let store = state.store.lock().map_err(map_err)?;
    store.restore_lkg_snapshot(&profile_id).map_err(map_err)
}

#[tauri::command]
pub fn run_panic_vanilla_reset(
    state: State<'_, SharedAppState>,
) -> Result<PanicResetReport, String> {
    let cfg = state.config.lock().map_err(map_err)?.clone();
    let game_dir = cfg.gw1_install_dir.as_deref().map(PathBuf::from);
    panic_vanilla_reset(&state.paths, game_dir.as_deref()).map_err(map_err)
}

#[tauri::command]
pub async fn check_app_update(state: State<'_, SharedAppState>) -> Result<AppUpdateCheck, String> {
    check_github_app_update(
        &state.http,
        "SirDank/LawnLauncher",
        env!("CARGO_PKG_VERSION"),
        &state.paths,
    )
    .await
    .map_err(map_err)
}

#[tauri::command]
pub async fn apply_app_update(
    app: AppHandle,
    state: State<'_, SharedAppState>,
    zip_url: String,
    sha256sums_url: String,
) -> Result<String, String> {
    let sums_text = state
        .http
        .get(&sha256sums_url)
        .send()
        .await
        .map_err(map_err)?
        .error_for_status()
        .map_err(map_err)?
        .text()
        .await
        .map_err(map_err)?;

    let zip_name = zip_url
        .rsplit('/')
        .next()
        .filter(|s| s.ends_with(".zip"))
        .unwrap_or("lawnlauncher-update-win64-portable.zip");
    let zip_dest = state.paths.update_staging_dir.join(zip_name);

    let zip_bytes = state
        .http
        .get(&zip_url)
        .send()
        .await
        .map_err(map_err)?
        .error_for_status()
        .map_err(map_err)?
        .bytes()
        .await
        .map_err(map_err)?;
    std::fs::write(&zip_dest, &zip_bytes).map_err(map_err)?;

    verify_zip_against_sha256sums(&zip_dest, &sums_text).map_err(map_err)?;
    let unpacked = stage_app_update_zip(&state.paths, &zip_dest).map_err(map_err)?;
    let script = write_detached_swapper_script(&state.paths, &unpacked, std::process::id())
        .map_err(map_err)?;

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
            ])
            .arg(&script)
            .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
            .spawn()
            .map_err(map_err)?;
        app.exit(0);
    }

    #[cfg(not(windows))]
    {
        let _ = (&app, &script);
    }

    Ok(zip_name.to_string())
}

#[tauri::command]
pub fn rollback_app_version(
    app: AppHandle,
    state: State<'_, SharedAppState>,
) -> Result<Vec<String>, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script =
            gw1_assets::updater::write_detached_rollback_script(&state.paths, std::process::id())
                .map_err(map_err)?;
        std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
            ])
            .arg(&script)
            .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
            .spawn()
            .map_err(map_err)?;
        app.exit(0);
        Ok(vec!["scheduled detached rollback from *.bak".into()])
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        gw1_assets::updater::rollback_app_from_backups(&state.paths).map_err(map_err)
    }
}

pub fn init_shared_state(paths: PortablePaths) -> anyhow::Result<SharedAppState> {
    paths.ensure_layout()?;
    let boot_recovery = recover_stale_session_on_boot(&paths.session_guard_path)?;
    let config = AppConfig::load_or_default(&paths.config_path)?;
    let store = StateStore::open(&paths.db_path)?;

    if paths.manifest_path.is_file() {
        if let Ok(manifest) = ModsManifest::load(&paths.manifest_path) {
            let _ = manifest.sync_to_store(&paths, &store);
        }
    }

    Ok(SharedAppState {
        paths,
        config: Mutex::new(config),
        store: Mutex::new(store),
        http: build_http_client()?,
        boot_recovery,
        last_session_outcome: Mutex::new(None),
        last_launch_error: Mutex::new(None),
    })
}
