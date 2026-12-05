// LawnLauncher — Portable Tauri v2 Entry Point
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod theme;
mod tray;
mod webview_guard;

use commands::{
    apply_app_update, check_app_update, create_mod_profile, download_manifest_asset,
    evaluate_launch_guardrails, export_diagnostics_archive, get_bootstrap_state, get_diagnostics,
    get_log_tail, import_local_mod_file, init_shared_state, launch_gw1, reorder_profile_mods,
    rollback_app_version, rollback_lkg_profile, run_panic_vanilla_reset, save_app_config,
    set_mode_and_profile, toggle_profile_mod,
};
use gw1_core::paths::PortablePaths;
use tauri::Manager;
use tray::{create_or_show_main_window, init_system_tray, AppLifecycle};

fn main() {
    tracing_subscriber::fmt().with_env_filter("info").init();

    let paths = PortablePaths::from_current_exe().expect("failed to resolve portable root");
    let _ = paths.ensure_layout();

    // Check optional sibling runtime\webview2\ or Evergreen WebView2 before Tauri init
    if !webview_guard::ensure_webview2_runtime(&paths) {
        return;
    }

    let shared_state =
        init_shared_state(paths.clone()).expect("failed to initialize LawnLauncher state");
    let lifecycle = AppLifecycle::new(paths.clone());

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
            download_manifest_asset,
            evaluate_launch_guardrails,
            launch_gw1,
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
