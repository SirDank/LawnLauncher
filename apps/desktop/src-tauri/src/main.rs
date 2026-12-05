// LawnLauncher — Portable Tauri v2 Entry Point
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(not(debug_assertions), feature = "mcp-bridge"))]
compile_error!("tauri-plugin-mcp-bridge must never be linked into release builds");

mod commands;
mod theme;
mod tray;
mod webview_guard;

use commands::{
    apply_app_update, check_app_update, create_mod_profile, dismiss_last_session_outcome,
    download_manifest_asset, evaluate_launch_guardrails, export_diagnostics_archive,
    get_bootstrap_state, get_diagnostics, get_log_tail, import_local_mod_file, init_shared_state,
    launch_gw1, open_external_url, reorder_profile_mods, restart_ea_background_service_uac,
    rollback_app_version, rollback_lkg_profile, run_panic_vanilla_reset, save_app_config,
    scan_downloads_for_mods, set_mode_and_profile, toggle_profile_mod,
};
use gw1_core::paths::PortablePaths;
use tauri::Manager;
use tray::{create_or_show_main_window, init_system_tray, AppLifecycle};

fn main() {
    tracing_subscriber::fmt().with_env_filter("info").init();

    let paths = PortablePaths::from_current_exe().expect("failed to resolve portable root");

    // Block startup cleanly if running inside a read-only or UAC-protected %ProgramFiles% folder
    // BEFORE creating WebView2 or touching disk state.
    if !webview_guard::ensure_portable_root_writable(&paths) {
        return;
    }

    let _ = paths.ensure_layout();

    // Check optional sibling runtime\webview2\ or Evergreen WebView2 before Tauri init
    if !webview_guard::ensure_webview2_runtime(&paths) {
        return;
    }

    let shared_state =
        init_shared_state(paths.clone()).expect("failed to initialize LawnLauncher state");
    let lifecycle = AppLifecycle::new(paths.clone());

    let builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());

    #[cfg(all(debug_assertions, feature = "mcp-bridge"))]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init());

    let app = builder
        .manage(shared_state)
        .manage(lifecycle)
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            save_app_config,
            set_mode_and_profile,
            toggle_profile_mod,
            reorder_profile_mods,
            create_mod_profile,
            import_local_mod_file,
            scan_downloads_for_mods,
            open_external_url,
            download_manifest_asset,
            evaluate_launch_guardrails,
            launch_gw1,
            restart_ea_background_service_uac,
            dismiss_last_session_outcome,
            get_diagnostics,
            get_log_tail,
            export_diagnostics_archive,
            rollback_lkg_profile,
            run_panic_vanilla_reset,
            check_app_update,
            apply_app_update,
            rollback_app_version,
        ])
        .setup(move |app| {
            init_system_tray(app.handle())?;
            create_or_show_main_window(app.handle(), &paths)?;
            theme::spawn_windows_theme_watcher(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build LawnLauncher Tauri runtime");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::ExitRequested { code, api, .. } = event {
            // Keep headless Rust core + tray resident (< 10 MB RAM) when WebView2 window is destroyed for gameplay.
            if code.is_none()
                && app_handle
                    .try_state::<AppLifecycle>()
                    .map(|s| s.should_stay_resident())
                    .unwrap_or(false)
            {
                api.prevent_exit();
            }
        }
    });
}
