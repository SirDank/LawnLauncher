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
    apply_app_update, auto_sort_profile_mods, check_app_update, create_profile, delete_profile,
    dismiss_last_session_outcome, download_manifest_asset, duplicate_profile,
    evaluate_launch_guardrails, export_diagnostics_archive, get_bootstrap_state,
    get_cypress_server_status, get_diagnostics, get_log_tail, import_local_mod_file,
    init_shared_state, launch_gw1, open_external_url, refresh_mod_manifest, rename_profile,
    reorder_profile_mods, reset_profile_mods_to_defaults, restart_ea_background_service_uac,
    rollback_lkg_profile, run_panic_vanilla_reset, save_app_config, scan_downloads_for_mods,
    set_mode_and_profile, shutdown_managed_cypress_server, start_cypress_server,
    stop_cypress_server, toggle_profile_mod, uninstall_mod, SharedAppState,
};
use gw1_core::paths::PortablePaths;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::Manager;
use tray::create_or_show_main_window;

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
    let theme_watcher_stop = Arc::clone(&shared_state.theme_watcher_stop);

    let builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());

    #[cfg(all(debug_assertions, feature = "mcp-bridge"))]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init());

    let app = builder
        .manage(shared_state)
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            save_app_config,
            set_mode_and_profile,
            create_profile,
            duplicate_profile,
            rename_profile,
            delete_profile,
            toggle_profile_mod,
            uninstall_mod,
            auto_sort_profile_mods,
            reorder_profile_mods,
            reset_profile_mods_to_defaults,
            import_local_mod_file,
            scan_downloads_for_mods,
            open_external_url,
            refresh_mod_manifest,
            download_manifest_asset,
            evaluate_launch_guardrails,
            get_cypress_server_status,
            start_cypress_server,
            stop_cypress_server,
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
        ])
        .setup(move |app| {
            create_or_show_main_window(app.handle(), &paths)?;
            theme::spawn_windows_theme_watcher(app.handle().clone(), theme_watcher_stop);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build LawnLauncher Tauri runtime");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<SharedAppState>() {
                state.theme_watcher_stop.store(true, Ordering::Relaxed);
                shutdown_managed_cypress_server(&state);
            }
        }
    });
}
