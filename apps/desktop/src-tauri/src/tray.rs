// LawnLauncher — Portable WebView2 Window & Mica Builder
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use gw1_core::paths::PortablePaths;
use tauri::image::Image;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Creates or focuses the primary WebviewWindow pinned strictly to `<AppRoot>\data\webview\`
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
        .unwrap_or_else(fallback_window_icon);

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

/// Embedded 32x32 RGBA LawnLauncher lawnmower emblem (generated from `logo.svg`) so the
/// Windows taskbar and title bar icon render cleanly even when `"bundle": { "active": false }`.
fn fallback_window_icon() -> Image<'static> {
    const ICON_RGBA: &[u8] = include_bytes!("../icons/tray_32x32.rgba");
    Image::new_owned(ICON_RGBA.to_vec(), 32, 32)
}
