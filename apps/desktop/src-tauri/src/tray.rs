// LawnLauncher — Tray Controller & WebView2 Destroy-to-Memory-Drop (< 10 MB RAM) Lifecycle
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use gw1_core::paths::PortablePaths;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub struct AppLifecycle {
    stay_resident: AtomicBool,
    paths: PortablePaths,
}

impl AppLifecycle {
    pub fn new(paths: PortablePaths) -> Self {
        Self {
            stay_resident: AtomicBool::new(false),
            paths,
        }
    }

    pub fn set_stay_resident(&self, value: bool) {
        self.stay_resident.store(value, Ordering::SeqCst);
    }

    pub fn should_stay_resident(&self) -> bool {
        self.stay_resident.load(Ordering::SeqCst)
    }

    pub fn paths(&self) -> &PortablePaths {
        &self.paths
    }
}

/// Creates or restores the primary WebviewWindow pinned strictly to `<AppRoot>\data\webview\`
/// with transparency enabled so Windows 11 Mica renders cleanly via `window-vibrancy`.
pub fn create_or_show_main_window(
    app: &AppHandle,
    paths: &PortablePaths,
) -> tauri::Result<WebviewWindow> {
    if let Some(existing) = app.get_webview_window("main") {
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(existing);
    }

    let icon = app
        .default_window_icon()
        .map(|img| img.clone().to_owned())
        .unwrap_or_else(fallback_tray_icon);

    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("LawnLauncher")
        .icon(icon)?
        .inner_size(1200.0, 780.0)
        .min_inner_size(960.0, 640.0)
        .resizable(true)
        .decorations(true)
        .transparent(true)
        .data_directory(paths.webview_dir.clone())
        .build()?;

    #[cfg(target_os = "windows")]
    {
        let _ = window_vibrancy::apply_mica(&window, None);
    }

    Ok(window)
}

/// Destroys the WebView2 window during gameplay so resident RAM drops below `< 10 MB`,
/// keeping only the headless Rust core + system tray icon alive.
pub fn drop_webview_to_tray(app: &AppHandle, status_tooltip: &str) {
    if let Some(lifecycle) = app.try_state::<AppLifecycle>() {
        lifecycle.set_stay_resident(true);
    }
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(status_tooltip));
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.destroy();
    }
}

/// Recreates the isolated WebView2 window after GW1 exits or user clicks the tray icon.
pub fn restore_webview_from_tray(app: &AppHandle) {
    if let Some(lifecycle) = app.try_state::<AppLifecycle>() {
        lifecycle.set_stay_resident(false);
        let _ = create_or_show_main_window(app, lifecycle.paths());
    }
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some("LawnLauncher — Ready"));
    }
}

/// Embedded 32x32 RGBA LawnLauncher lawnmower emblem (generated from `logo.svg`) so both the
/// Windows system tray and main window taskbar icon render cleanly even when
/// `"bundle": { "active": false }` omits bundle icon lists.
fn fallback_tray_icon() -> Image<'static> {
    const ICON_RGBA: &[u8] = include_bytes!("../icons/tray_32x32.rgba");
    Image::new_owned(ICON_RGBA.to_vec(), 32, 32)
}

pub fn init_system_tray(app: &AppHandle) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, "open", "Open LawnLauncher", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit LawnLauncher", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open_item, &quit_item])?;

    let icon = app
        .default_window_icon()
        .map(|img| img.clone().to_owned())
        .unwrap_or_else(fallback_tray_icon);

    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("LawnLauncher — Ready")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => restore_webview_from_tray(app),
            "quit" => {
                if let Some(lifecycle) = app.try_state::<AppLifecycle>() {
                    lifecycle.set_stay_resident(false);
                }
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}
