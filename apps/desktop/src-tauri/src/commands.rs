// LawnLauncher — Typed Tauri v2 IPC Commands
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::theme::{read_windows_theme, OsThemePayload};
use gw1_assets::downloader::{
    build_http_client, check_free_disk_space_2x, download_verified_asset,
    extract_verified_tool_zip, DownloadProgress,
};
use gw1_assets::importer::{
    commit_inspected_mods, extract_and_inspect_mod_source, find_curated_download_candidates,
    resolve_user_downloads_dir, InspectedExtractedMod,
};
use gw1_assets::manifest::{ModsManifest, STANDING_MOD_ASSETS_BASE_URL};
use gw1_assets::updater::{
    check_github_app_update, download_update_zip_streaming, stage_app_update_zip,
    validate_github_release_asset_url, verify_zip_against_sha256sums,
    write_detached_swapper_script, AppUpdateCheck,
};
use gw1_core::config::AppConfig;
use gw1_core::db::StateStore;
use gw1_core::guardrails::evaluate_guardrails;
use gw1_core::models::{
    GuardrailFinding, LaunchMode, LkgSnapshot, ModProfile, ModRecord, ServerRole, ToolStatusRecord,
    PRIVATE_PROFILE_ID,
};
use gw1_core::paths::{validate_profile_id, PortablePaths};
use gw1_frosty_bridge::{compile_profile_moddata, FrostyProgressEvent};
use gw1_launcher::diagnostics::{
    export_diagnostics_zip, panic_vanilla_reset, read_tail_log, run_diagnostics_checks,
    DiagnosticsSnapshot, PanicResetReport,
};
use gw1_launcher::discovery::{discover_gw1_installation, DiscoveryReport};
use gw1_launcher::presets::{
    verified_offline_presets, verified_server_map_presets, OfflineMapPreset,
};
use gw1_launcher::process::{
    execute_launch_plan_with_options, prepare_launch_plan, spawn_managed_cypress_server,
    stop_managed_cypress_server, LaunchSessionOutcome, ManagedCypressProcess, ManagedServerStatus,
};
use gw1_launcher::session_guard::{
    record_manual_ea_service_restart_in_guard, recover_stale_session_on_boot,
    request_on_demand_ea_service_restart, RecoveryReport,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

pub struct SharedAppState {
    pub paths: PortablePaths,
    pub config: Mutex<AppConfig>,
    pub store: Mutex<StateStore>,
    pub http: reqwest::Client,
    pub boot_recovery: RecoveryReport,
    pub last_session_outcome: Mutex<Option<LaunchSessionOutcome>>,
    pub last_launch_error: Mutex<Option<String>>,
    pub cypress_server: Mutex<Option<ManagedCypressProcess>>,
    pub launch_in_progress: Arc<AtomicBool>,
    pub theme_watcher_stop: Arc<AtomicBool>,
}

struct LaunchInProgressGuard(Arc<AtomicBool>);

impl LaunchInProgressGuard {
    fn acquire(flag: &Arc<AtomicBool>) -> Result<Self, String> {
        if flag
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err("Another GW1 launch or server startup is already in progress.".into());
        }
        Ok(Self(Arc::clone(flag)))
    }
}

impl Drop for LaunchInProgressGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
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
    pub server_presets: Vec<OfflineMapPreset>,
    pub cypress_server: ManagedServerStatus,
    pub latest_lkg: Option<LkgSnapshot>,
    pub last_session_outcome: Option<LaunchSessionOutcome>,
    pub last_launch_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallModResult {
    #[serde(rename = "mod")]
    pub mod_record: ModRecord,
    pub deleted_row: bool,
}

fn poll_cypress_server_status(
    slot: &mut Option<ManagedCypressProcess>,
    configured_port: u16,
) -> ManagedServerStatus {
    if let Some(proc) = slot.as_mut() {
        match proc.child.try_wait() {
            Ok(Some(_)) => {
                *slot = None;
            }
            Ok(None) | Err(_) => {
                return ManagedServerStatus {
                    running: true,
                    pid: Some(proc.child.id()),
                    port: proc.port,
                    level_label: proc.level_label.clone(),
                    started_at: Some(proc.started_at.clone()),
                };
            }
        }
    }
    ManagedServerStatus {
        running: false,
        pid: None,
        port: configured_port,
        level_label: String::new(),
        started_at: None,
    }
}

pub fn shutdown_managed_cypress_server(state: &SharedAppState) {
    if let Ok(mut slot) = state.cypress_server.lock() {
        if let Some(proc) = slot.take() {
            let _ = stop_managed_cypress_server(proc, true);
        }
    }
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
    let configured_profile = config.profile_for_mode(config.active_mode);
    let active_profile = if profiles.iter().any(|p| p.id == configured_profile) {
        configured_profile
    } else {
        config.active_mode.locked_profile_id().to_string()
    };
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
    let cypress_server = {
        let mut slot = state.cypress_server.lock().map_err(map_err)?;
        poll_cypress_server_status(&mut slot, config.cypress.port)
    };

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
        server_presets: verified_server_map_presets(),
        cypress_server,
        latest_lkg,
        last_session_outcome,
        last_launch_error,
    })
}

#[tauri::command]
pub fn save_app_config(
    state: State<'_, SharedAppState>,
    mut new_config: AppConfig,
) -> Result<AppConfig, String> {
    new_config.sanitize_in_place();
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
    let validated_profile = if let Some(pid) = profile_id {
        validate_profile_id(&pid).map_err(map_err)?;
        let store = state.store.lock().map_err(map_err)?;
        store.get_profile(&pid).map_err(map_err)?;
        Some(pid)
    } else {
        None
    };

    let mut cfg = state.config.lock().map_err(map_err)?;
    cfg.active_mode = mode;
    if let Some(pid) = validated_profile {
        cfg.mode_profiles.map.insert(mode, pid);
    }
    cfg.save_atomic(&state.paths.config_path).map_err(map_err)?;
    Ok(cfg.clone())
}

#[tauri::command]
pub fn create_profile(
    state: State<'_, SharedAppState>,
    name: String,
    description: Option<String>,
) -> Result<ModProfile, String> {
    let store = state.store.lock().map_err(map_err)?;
    store
        .create_profile(&name, description.as_deref().unwrap_or(""))
        .map_err(map_err)
}

#[tauri::command]
pub fn duplicate_profile(
    state: State<'_, SharedAppState>,
    source_profile_id: String,
    new_name: String,
) -> Result<ModProfile, String> {
    let store = state.store.lock().map_err(map_err)?;
    store
        .duplicate_profile(&source_profile_id, &new_name)
        .map_err(map_err)
}

#[tauri::command]
pub fn rename_profile(
    state: State<'_, SharedAppState>,
    profile_id: String,
    new_name: String,
    description: Option<String>,
) -> Result<ModProfile, String> {
    let store = state.store.lock().map_err(map_err)?;
    store
        .rename_profile(&profile_id, &new_name, description.as_deref())
        .map_err(map_err)
}

#[tauri::command]
pub fn delete_profile(
    state: State<'_, SharedAppState>,
    profile_id: String,
) -> Result<AppConfig, String> {
    {
        let store = state.store.lock().map_err(map_err)?;
        store.delete_profile(&profile_id).map_err(map_err)?;
    }

    let mut cfg = state.config.lock().map_err(map_err)?;
    for mode in [
        LaunchMode::OfficialEa,
        LaunchMode::OfflineAi,
        LaunchMode::Gardengate,
        LaunchMode::Cypress,
    ] {
        if cfg
            .mode_profiles
            .map
            .get(&mode)
            .is_some_and(|bound| bound == &profile_id)
        {
            cfg.mode_profiles
                .map
                .insert(mode, mode.locked_profile_id().to_string());
        }
    }
    cfg.save_atomic(&state.paths.config_path).map_err(map_err)?;
    Ok(cfg.clone())
}

fn is_safe_mod_relpath(rel: &str) -> bool {
    let p = std::path::Path::new(rel);
    !rel.is_empty()
        && p.components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        && p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("fbmod"))
}

fn remove_mod_file_safely(paths: &PortablePaths, source_relpath: &str) -> Result<(), String> {
    if !is_safe_mod_relpath(source_relpath) {
        return Err(format!(
            "Refused to remove unsafe mod path '{source_relpath}'."
        ));
    }
    let allowed_roots: Vec<PathBuf> = [
        &paths.mods_core_dir,
        &paths.mods_heavy_dir,
        &paths.mods_local_dir,
    ]
    .into_iter()
    .filter_map(|dir| std::fs::canonicalize(dir).ok())
    .collect();

    let candidate = paths.root.join(source_relpath);
    let Ok(meta) = std::fs::symlink_metadata(&candidate) else {
        return Ok(());
    };
    let resolved = std::fs::canonicalize(&candidate)
        .map_err(|e| format!("Unable to resolve mod path '{}': {e}", candidate.display()))?;
    if meta.file_type().is_symlink() || !allowed_roots.iter().any(|r| resolved.starts_with(r)) {
        return Err(format!(
            "Refused to remove mod file outside portable mods folders: '{source_relpath}'."
        ));
    }
    match std::fs::remove_file(&resolved) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!(
            "Failed to delete mod file '{source_relpath}': {err}"
        )),
    }
}

#[tauri::command]
pub fn uninstall_mod(
    state: State<'_, SharedAppState>,
    mod_id: String,
) -> Result<UninstallModResult, String> {
    if state.launch_in_progress.load(Ordering::SeqCst) {
        return Err(
            "Cannot uninstall a mod while a GW1 launch or server startup is in progress.".into(),
        );
    }
    let store = state.store.lock().map_err(map_err)?;
    let Some(existing) = store.get_mod(&mod_id).map_err(map_err)? else {
        return Err(format!("Mod '{mod_id}' was not found in the library."));
    };
    remove_mod_file_safely(&state.paths, &existing.source_relpath)?;
    let Some((mod_record, deleted_row)) =
        store.uninstall_or_delete_mod(&mod_id).map_err(map_err)?
    else {
        return Err(format!("Mod '{mod_id}' was not found in the library."));
    };
    Ok(UninstallModResult {
        mod_record,
        deleted_row,
    })
}

#[tauri::command]
pub fn toggle_profile_mod(
    state: State<'_, SharedAppState>,
    profile_id: String,
    mod_id: String,
    enabled: bool,
) -> Result<ModProfile, String> {
    validate_profile_id(&profile_id).map_err(map_err)?;
    let store = state.store.lock().map_err(map_err)?;
    if enabled {
        let all_mods = store.list_mods().map_err(map_err)?;
        let Some(rec) = all_mods.iter().find(|m| m.id == mod_id) else {
            return Err(format!("Mod '{mod_id}' was not found in the library."));
        };
        let full_path = state.paths.root.join(&rec.source_relpath);
        if !rec.installed || !full_path.is_file() {
            return Err(format!(
                "'{}' is not installed on disk yet ({}). Download or import it before enabling.",
                rec.name, rec.source_relpath
            ));
        }
    }
    store
        .set_profile_mod_enabled(&profile_id, &mod_id, enabled)
        .map_err(map_err)?;
    if enabled {
        store.auto_sort_profile_mods(&profile_id).map_err(map_err)?;
    }
    store.get_profile(&profile_id).map_err(map_err)
}

#[tauri::command]
pub fn auto_sort_profile_mods(
    state: State<'_, SharedAppState>,
    profile_id: String,
) -> Result<ModProfile, String> {
    validate_profile_id(&profile_id).map_err(map_err)?;
    let store = state.store.lock().map_err(map_err)?;
    store.auto_sort_profile_mods(&profile_id).map_err(map_err)?;
    store.get_profile(&profile_id).map_err(map_err)
}

#[tauri::command]
pub fn reorder_profile_mods(
    state: State<'_, SharedAppState>,
    profile_id: String,
    ordered_mod_ids: Vec<String>,
) -> Result<ModProfile, String> {
    validate_profile_id(&profile_id).map_err(map_err)?;
    let store = state.store.lock().map_err(map_err)?;
    store
        .set_profile_load_order(&profile_id, &ordered_mod_ids)
        .map_err(map_err)?;
    store.get_profile(&profile_id).map_err(map_err)
}

#[tauri::command]
pub fn reset_profile_mods_to_defaults(
    state: State<'_, SharedAppState>,
    profile_id: String,
) -> Result<ModProfile, String> {
    let manifest = ModsManifest::load(&state.paths.manifest_path).map_err(map_err)?;
    let store = state.store.lock().map_err(map_err)?;
    manifest
        .reset_profile_to_defaults(&state.paths, &store, &profile_id)
        .map_err(map_err)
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

fn validate_external_url(raw: &str) -> Result<String, String> {
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Blocked external URL containing whitespace or control characters.".into());
    }
    let parsed =
        reqwest::Url::parse(raw).map_err(|_| "Blocked malformed external URL.".to_string())?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
    {
        return Err("Blocked non-HTTPS, credentialed, or non-standard-port external URL.".into());
    }
    let host = parsed
        .host_str()
        .map(|h| h.to_ascii_lowercase())
        .unwrap_or_default();
    let allowed = matches!(
        host.as_str(),
        "www.nexusmods.com" | "gamebanana.com" | "github.com"
    ) || parsed.as_str() == "https://dankware.alwaysdata.net/discord"
        || parsed.as_str() == "https://buymeacoffee.com/sirdankk";
    if !allowed {
        return Err("Blocked external URL outside allowlisted hosts.".into());
    }
    Ok(parsed.to_string())
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let safe_url = validate_external_url(&url)?;

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", &safe_url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(map_err)?;
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open")
            .arg(&safe_url)
            .spawn();
    }
    Ok(())
}

#[tauri::command]
pub async fn refresh_mod_manifest(state: State<'_, SharedAppState>) -> Result<bool, String> {
    let (base_url, prev_revision) = if state.paths.manifest_path.is_file() {
        match ModsManifest::load(&state.paths.manifest_path) {
            Ok(local) => (local.assets_release_base_url, Some(local.manifest_revision)),
            Err(_) => (STANDING_MOD_ASSETS_BASE_URL.to_string(), None),
        }
    } else {
        (STANDING_MOD_ASSETS_BASE_URL.to_string(), None)
    };

    // Never hold MutexGuard<StateStore> across .await
    let remote = ModsManifest::fetch_remote_manifest(&state.http, &base_url)
        .await
        .map_err(map_err)?;
    remote
        .save_atomic(&state.paths.manifest_path)
        .map_err(map_err)?;

    let store = state.store.lock().map_err(map_err)?;
    remote
        .sync_to_store(&state.paths, &store)
        .map_err(map_err)?;
    Ok(prev_revision.as_deref() != Some(remote.manifest_revision.as_str()))
}

async fn sync_manifest_mod_entry(
    app: &AppHandle,
    state: &SharedAppState,
    manifest: &ModsManifest,
    m: &gw1_assets::manifest::ManifestModEntry,
) -> Result<(), String> {
    let dest = state.paths.root.join(&m.install_relpath);
    // Require at least 2x asset size free disk space before downloading large mods (>= 50 MiB or heavy)
    if m.size_bytes >= 50 * 1024 * 1024
        || (m.tier.eq_ignore_ascii_case("heavy") && m.size_bytes > 0)
    {
        let target_dir = dest.parent().unwrap_or(&state.paths.mods_core_dir);
        check_free_disk_space_2x(target_dir, &m.asset_filename, m.size_bytes).map_err(map_err)?;
    }
    let url = manifest.asset_url(&m.asset_filename);
    download_verified_asset(
        &state.http,
        &m.id,
        &url,
        &dest,
        &m.sha256,
        |progress: DownloadProgress| {
            let _ = app.emit("assets://progress", &progress);
        },
    )
    .await
    .map_err(map_err)
}

async fn resolve_and_sync_enabled_mods(
    app: &AppHandle,
    state: &SharedAppState,
    profile_id: &str,
) -> Result<(Vec<(PathBuf, String)>, Vec<String>), String> {
    validate_profile_id(profile_id).map_err(map_err)?;
    let (auto_sync_items, missing_manual_names, warm_paths, warm_ids) = {
        let store = state.store.lock().map_err(map_err)?;
        let profile = store.get_profile(profile_id).map_err(map_err)?;
        let all_mods = store.list_mods().map_err(map_err)?;
        let mut auto_sync_items = Vec::new();
        let mut manual_names = Vec::new();
        let mut warm_paths = Vec::new();
        let mut warm_ids = Vec::new();
        for entry in profile.mods.iter().filter(|e| e.enabled) {
            if let Some(m) = all_mods.iter().find(|x| x.id == entry.mod_id) {
                let full_path = state.paths.root.join(&m.source_relpath);
                let missing = !full_path.is_file();
                let needs_auto_sync = (missing || m.update_available)
                    && m.download_policy == "auto_on_setup"
                    && gw1_assets::manifest::is_sha256_hex(&m.sha256);
                if needs_auto_sync {
                    auto_sync_items.push((m.id.clone(), missing));
                } else if missing {
                    manual_names.push(format!("{} ({})", m.name, m.source_relpath));
                } else {
                    warm_paths.push((full_path, m.sha256.clone()));
                    warm_ids.push(m.id.clone());
                }
            }
        }
        (auto_sync_items, manual_names, warm_paths, warm_ids)
    };

    if !missing_manual_names.is_empty() {
        return Err(format!(
            "Enabled mod file(s) missing from portable folder: {}. Import them in the Mods tab or disable them before launching.",
            missing_manual_names.join(", ")
        ));
    }

    if auto_sync_items.is_empty() {
        return Ok((warm_paths, warm_ids));
    }

    let manifest = ModsManifest::load(&state.paths.manifest_path).map_err(map_err)?;
    for (id, was_missing) in auto_sync_items {
        let Some(m) = manifest.mods.iter().find(|x| x.id == id) else {
            return Err(format!(
                "Enabled mod '{id}' is missing from mods-manifest.json."
            ));
        };
        let action_label = if was_missing {
            "Downloading missing curated mod"
        } else {
            "Updating outdated curated mod"
        };
        let _ = app.emit(
            "frosty://progress",
            &FrostyProgressEvent {
                event: "progress".into(),
                stage: "prepare".into(),
                percent: 5,
                message: format!("{action_label}: {}...", m.name),
                ok: None,
                error: None,
                worker_version: None,
                frosty_assemblies_present: None,
            },
        );
        sync_manifest_mod_entry(app, state, &manifest, m).await?;
    }

    let store = state.store.lock().map_err(map_err)?;
    manifest
        .sync_to_store(&state.paths, &store)
        .map_err(map_err)?;
    let _ = store.clear_all_build_fingerprints();

    let profile = store.get_profile(profile_id).map_err(map_err)?;
    let all_mods = store.list_mods().map_err(map_err)?;
    let mut paths_vec = Vec::new();
    let mut ids_vec = Vec::new();
    for entry in profile.mods.iter().filter(|e| e.enabled) {
        if let Some(m) = all_mods.iter().find(|x| x.id == entry.mod_id) {
            let full_path = state.paths.root.join(&m.source_relpath);
            if !full_path.is_file() {
                return Err(format!(
                    "Enabled mod file still missing after sync: {} ({})",
                    m.name, m.source_relpath
                ));
            }
            paths_vec.push((full_path, m.sha256.clone()));
            ids_vec.push(m.id.clone());
        }
    }
    Ok((paths_vec, ids_vec))
}

#[tauri::command]
pub async fn download_manifest_asset(
    app: AppHandle,
    state: State<'_, SharedAppState>,
    asset_id: String,
) -> Result<(), String> {
    let manifest = ModsManifest::load(&state.paths.manifest_path).map_err(map_err)?;
    let mut updated_mod = false;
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
        sync_manifest_mod_entry(&app, &state, &manifest, m).await?;
        updated_mod = true;
    } else {
        return Err(format!(
            "asset '{asset_id}' not found in mods-manifest.json"
        ));
    }

    let store = state.store.lock().map_err(map_err)?;
    manifest
        .sync_to_store(&state.paths, &store)
        .map_err(map_err)?;
    if updated_mod {
        let _ = store.clear_build_fingerprints_for_mod(&asset_id);
    }
    Ok(())
}

#[tauri::command]
pub fn evaluate_launch_guardrails(
    state: State<'_, SharedAppState>,
    mode: LaunchMode,
    profile_id: String,
) -> Result<Vec<GuardrailFinding>, String> {
    validate_profile_id(&profile_id).map_err(map_err)?;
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
pub fn get_cypress_server_status(
    state: State<'_, SharedAppState>,
) -> Result<ManagedServerStatus, String> {
    let port = state.config.lock().map_err(map_err)?.cypress.port;
    let mut slot = state.cypress_server.lock().map_err(map_err)?;
    Ok(poll_cypress_server_status(&mut slot, port))
}

async fn compile_profile_if_needed(
    app: &AppHandle,
    state: &SharedAppState,
    cfg: &AppConfig,
    profile_id: &str,
    enabled_mod_paths: &[(PathBuf, String)],
) -> Result<(), String> {
    let game_dir = PathBuf::from(
        cfg.gw1_install_dir
            .as_deref()
            .ok_or_else(|| "GW1 install path is not configured".to_string())?,
    );
    let worker_exe = state.paths.tools_dir.join("gw1-frosty-worker.exe");

    // Read cached fingerprint and drop MutexGuard BEFORE .await so the future stays Send.
    let cached_fp = {
        let store = state.store.lock().map_err(map_err)?;
        store.get_build_fingerprint(profile_id).map_err(map_err)?
    };

    let build_outcome = compile_profile_moddata(
        cached_fp.as_deref(),
        &worker_exe,
        &game_dir,
        profile_id,
        enabled_mod_paths,
        |ev: FrostyProgressEvent| {
            let _ = app.emit("frosty://progress", &ev);
        },
    )
    .await
    .map_err(map_err)?;

    if !build_outcome.cache_hit {
        let store = state.store.lock().map_err(map_err)?;
        store
            .set_build_fingerprint(profile_id, &build_outcome.fingerprint)
            .map_err(map_err)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn start_cypress_server(
    app: AppHandle,
    state: State<'_, SharedAppState>,
) -> Result<ManagedServerStatus, String> {
    let _launch_guard = LaunchInProgressGuard::acquire(&state.launch_in_progress)?;
    let cfg = state.config.lock().map_err(map_err)?.clone();
    {
        let mut slot = state.cypress_server.lock().map_err(map_err)?;
        let current = poll_cypress_server_status(&mut slot, cfg.cypress.port);
        if current.running {
            return Ok(current);
        }
    }

    let profile_id = {
        let desired = cfg.profile_for_mode(LaunchMode::Cypress);
        let store = state.store.lock().map_err(map_err)?;
        if store.get_profile(&desired).is_ok() {
            desired
        } else {
            PRIVATE_PROFILE_ID.to_string()
        }
    };
    let (enabled_mod_paths, _) = resolve_and_sync_enabled_mods(&app, &state, &profile_id).await?;

    let has_mods = !enabled_mod_paths.is_empty();
    if has_mods {
        compile_profile_if_needed(&app, &state, &cfg, &profile_id, &enabled_mod_paths).await?;
    }

    let mut host_cfg = cfg.clone();
    host_cfg.active_mode = LaunchMode::Cypress;
    let plan = prepare_launch_plan(
        &state.paths,
        &host_cfg,
        &profile_id,
        has_mods,
        Some(ServerRole::Host),
    )
    .map_err(map_err)?;

    let level_label = verified_server_map_presets()
        .into_iter()
        .find(|p| p.id == host_cfg.cypress.server_preset_id)
        .map(|p| p.label)
        .unwrap_or_else(|| host_cfg.cypress.server_level_path.clone());
    let port = host_cfg.cypress.port;
    let paths_clone = state.paths.clone();

    let managed = tokio::task::spawn_blocking(move || {
        spawn_managed_cypress_server(&paths_clone, &plan, port, level_label)
    })
    .await
    .map_err(map_err)?
    .map_err(map_err)?;

    let mut slot = state.cypress_server.lock().map_err(map_err)?;
    *slot = Some(managed);
    Ok(poll_cypress_server_status(&mut slot, port))
}

#[tauri::command]
pub fn stop_cypress_server(
    state: State<'_, SharedAppState>,
) -> Result<ManagedServerStatus, String> {
    let port = state.config.lock().map_err(map_err)?.cypress.port;
    let running_proc = state.cypress_server.lock().map_err(map_err)?.take();
    if let Some(proc) = running_proc {
        stop_managed_cypress_server(proc, true).map_err(map_err)?;
    }
    Ok(ManagedServerStatus {
        running: false,
        pid: None,
        port,
        level_label: String::new(),
        started_at: None,
    })
}

#[tauri::command]
pub async fn launch_gw1(
    app: AppHandle,
    state: State<'_, SharedAppState>,
    profile_id: String,
    disable_mod_ids: Vec<String>,
    role_override: Option<ServerRole>,
) -> Result<LaunchSessionOutcome, String> {
    validate_profile_id(&profile_id).map_err(map_err)?;
    let _launch_guard = LaunchInProgressGuard::acquire(&state.launch_in_progress)?;
    let cfg = state.config.lock().map_err(map_err)?.clone();
    {
        let store = state.store.lock().map_err(map_err)?;
        store.get_profile(&profile_id).map_err(map_err)?;
    }
    if !disable_mod_ids.is_empty() {
        let store = state.store.lock().map_err(map_err)?;
        for id in &disable_mod_ids {
            let _ = store.set_profile_mod_enabled(&profile_id, id, false);
        }
    }
    let needs_mods = cfg.active_mode != LaunchMode::OfficialEa || cfg.official_ea_modded;
    let (enabled_mod_paths, enabled_mod_ids) = if needs_mods {
        resolve_and_sync_enabled_mods(&app, &state, &profile_id).await?
    } else {
        (Vec::new(), Vec::new())
    };

    let has_mods = !enabled_mod_paths.is_empty() && needs_mods;

    if has_mods {
        compile_profile_if_needed(&app, &state, &cfg, &profile_id, &enabled_mod_paths).await?;
    }

    // Clear prior session banners right before launching
    if let Ok(mut slot) = state.last_session_outcome.lock() {
        *slot = None;
    }
    if let Ok(mut err_slot) = state.last_launch_error.lock() {
        *err_slot = None;
    }

    let plan = prepare_launch_plan(&state.paths, &cfg, &profile_id, has_mods, role_override)
        .map_err(map_err)?;

    // Preserve staged dinput8.dll on client exit if our managed Cypress Dedicated Server is still running.
    let preserve_proxy = {
        let mut slot = state.cypress_server.lock().map_err(map_err)?;
        poll_cypress_server_status(&mut slot, cfg.cypress.port).running
    };

    let paths_clone = state.paths.clone();
    let launch_res = tokio::task::spawn_blocking(move || {
        execute_launch_plan_with_options(&paths_clone, &plan, preserve_proxy)
    })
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

            if let Ok(mut slot) = state.last_session_outcome.lock() {
                *slot = Some(outcome.clone());
            }

            let _ = app.emit("launch://finished", &outcome);
            Ok(outcome)
        }
        Err(err_msg) => {
            if let Ok(mut err_slot) = state.last_launch_error.lock() {
                *err_slot = Some(err_msg.clone());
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
pub async fn export_diagnostics_archive(
    state: State<'_, SharedAppState>,
    output_path: String,
) -> Result<String, String> {
    let trimmed = output_path.trim();
    if trimmed.is_empty() || !trimmed.to_ascii_lowercase().ends_with(".zip") {
        return Err("Diagnostics export destination must be a .zip file path.".into());
    }
    let cfg = state.config.lock().map_err(map_err)?.clone();
    let paths = state.paths.clone();
    let out_path = PathBuf::from(trimmed);
    let out = tokio::task::spawn_blocking(move || export_diagnostics_zip(&paths, &cfg, &out_path))
        .await
        .map_err(map_err)?
        .map_err(map_err)?;
    Ok(out.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn rollback_lkg_profile(
    state: State<'_, SharedAppState>,
    profile_id: String,
) -> Result<Option<LkgSnapshot>, String> {
    validate_profile_id(&profile_id).map_err(map_err)?;
    let store = state.store.lock().map_err(map_err)?;
    store.restore_lkg_snapshot(&profile_id).map_err(map_err)
}

#[tauri::command]
pub async fn run_panic_vanilla_reset(
    state: State<'_, SharedAppState>,
) -> Result<PanicResetReport, String> {
    let cfg = state.config.lock().map_err(map_err)?.clone();
    let paths = state.paths.clone();
    let game_dir = cfg.gw1_install_dir.as_deref().map(PathBuf::from);
    tokio::task::spawn_blocking(move || panic_vanilla_reset(&paths, game_dir.as_deref()))
        .await
        .map_err(map_err)?
        .map_err(map_err)
}

#[tauri::command]
pub async fn check_app_update(state: State<'_, SharedAppState>) -> Result<AppUpdateCheck, String> {
    check_github_app_update(
        &state.http,
        "SirDank/LawnLauncher",
        env!("CARGO_PKG_VERSION"),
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
    if state.launch_in_progress.load(Ordering::SeqCst) {
        return Err(
            "Cannot apply an app update while a GW1 launch or server startup is in progress."
                .into(),
        );
    }
    let cypress_running = {
        let port = state.config.lock().map_err(map_err)?.cypress.port;
        let mut slot = state.cypress_server.lock().map_err(map_err)?;
        poll_cypress_server_status(&mut slot, port).running
    };
    if cypress_running {
        return Err("Stop the running Cypress Dedicated Server before applying an update.".into());
    }

    let safe_zip_url = validate_github_release_asset_url(&zip_url).map_err(map_err)?;
    let safe_sums_url = validate_github_release_asset_url(&sha256sums_url).map_err(map_err)?;

    let sums_text = state
        .http
        .get(&safe_sums_url)
        .send()
        .await
        .map_err(map_err)?
        .error_for_status()
        .map_err(map_err)?
        .text()
        .await
        .map_err(map_err)?;

    let zip_name = safe_zip_url
        .rsplit('/')
        .next()
        .filter(|s| is_safe_zip_name(s))
        .unwrap_or("lawnlauncher-update-win64-portable.zip")
        .to_string();
    let zip_dest = state.paths.update_staging_dir.join(&zip_name);

    download_update_zip_streaming(&state.http, &safe_zip_url, &zip_dest)
        .await
        .map_err(map_err)?;

    let paths_clone = state.paths.clone();
    let zip_dest_clone = zip_dest.clone();
    let current_pid = std::process::id();
    let script = tokio::task::spawn_blocking(move || -> gw1_assets::Result<PathBuf> {
        verify_zip_against_sha256sums(&zip_dest_clone, &sums_text)?;
        let unpacked = stage_app_update_zip(&paths_clone, &zip_dest_clone)?;
        write_detached_swapper_script(&paths_clone, &unpacked, current_pid)
    })
    .await
    .map_err(map_err)?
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

    Ok(zip_name)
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
        cypress_server: Mutex::new(None),
        launch_in_progress: Arc::new(AtomicBool::new(false)),
        theme_watcher_stop: Arc::new(AtomicBool::new(false)),
    })
}

fn is_safe_zip_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')
}

fn is_safe_zip_name(name: &str) -> bool {
    name.ends_with(".zip") && !name.contains("..") && name.bytes().all(is_safe_zip_char)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_url_validation_allows_only_expected_https_targets() {
        for ok in [
            "https://www.nexusmods.com/plantsvszombiesgardenwarfare/mods/13",
            "https://gamebanana.com/mods/12345",
            "https://github.com/SirDank/LawnLauncher/releases",
            "https://dankware.alwaysdata.net/discord",
            "https://buymeacoffee.com/sirdankk",
        ] {
            assert!(validate_external_url(ok).is_ok(), "should allow {ok}");
        }

        for bad in [
            "http://github.com/SirDank/LawnLauncher",
            "javascript:alert(1)",
            "https://www.nexusmods.com@evil.example/path",
            "https://github.com/SirDank/LawnLauncher --flag",
            "https://dankware.alwaysdata.net/other",
            "https://evil.example/discord",
            "https://github.com:8443/SirDank/LawnLauncher",
        ] {
            assert!(validate_external_url(bad).is_err(), "should block {bad}");
        }
    }

    #[test]
    fn mod_uninstall_path_validation_rejects_traversal_and_non_fbmod() {
        assert!(is_safe_mod_relpath("mods/core/FreshBloom.fbmod"));
        assert!(is_safe_mod_relpath("mods/local/custom.fbmod"));
        assert!(!is_safe_mod_relpath("../secret.fbmod"));
        assert!(!is_safe_mod_relpath("mods/core/FreshBloom.dll"));
        assert!(!is_safe_mod_relpath("/abs/path.fbmod"));
        assert!(!is_safe_mod_relpath(""));
    }
}
