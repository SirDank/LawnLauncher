// LawnLauncher — Live Windows 11 Theme & DWM AccentColor (ABGR -> RGB) Sync
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tauri::AppHandle;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsThemePayload {
    pub dark: bool,
    pub accent_hex: String,
    pub accent_light_hex: String,
}

/// Spawns a lightweight background watcher on Windows that monitors `AppsUseLightTheme` and
/// `DWM\AccentColor`, emitting `theme://changed` and refreshing Mica tint whenever OS settings change.
pub fn spawn_windows_theme_watcher(app: AppHandle, stop: Arc<AtomicBool>) {
    #[cfg(target_os = "windows")]
    {
        use std::sync::atomic::Ordering;
        use std::time::Duration;
        use tauri::{Emitter, Manager};

        std::thread::spawn(move || {
            let mut last = read_windows_theme();
            while !stop.load(Ordering::Relaxed) {
                for _ in 0..8 {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
                let current = read_windows_theme();
                if current != last {
                    last = current.clone();
                    let _ = app.emit("theme://changed", &current);
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = window_vibrancy::apply_mica(&win, Some(current.dark));
                    }
                }
            }
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, stop);
    }
}

/// Reads `AppsUseLightTheme` and `DWM\AccentColor` (`0xAABBGGRR`) from HKCU on Windows.
pub fn read_windows_theme() -> OsThemePayload {
    #[cfg(windows)]
    {
        let dark = read_hkcu_dword(
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "AppsUseLightTheme",
        )
        .map(|v| v == 0)
        .unwrap_or(true);

        let accent_abgr = read_hkcu_dword(r"Software\Microsoft\Windows\DWM", "AccentColor");
        let (accent_hex, accent_light_hex) = match accent_abgr {
            Some(abgr) => unpack_abgr_accent(abgr),
            None => ("#0078d4".to_string(), "#60cdff".to_string()),
        };

        OsThemePayload {
            dark,
            accent_hex,
            accent_light_hex,
        }
    }
    #[cfg(not(windows))]
    {
        OsThemePayload {
            dark: true,
            accent_hex: "#0078d4".to_string(),
            accent_light_hex: "#60cdff".to_string(),
        }
    }
}

/// Unpacks Windows DWM `0xAABBGGRR` DWORD into `#RRGGBB` and an accessible dark-mode lifted tint.
pub fn unpack_abgr_accent(abgr: u32) -> (String, String) {
    let r = (abgr & 0xFF) as u8;
    let g = ((abgr >> 8) & 0xFF) as u8;
    let b = ((abgr >> 16) & 0xFF) as u8;

    let lift = |c: u8| -> u8 {
        let f = f32::from(c) + (255.0 - f32::from(c)) * 0.35;
        f.round().clamp(0.0, 255.0) as u8
    };

    (
        format!("#{r:02x}{g:02x}{b:02x}"),
        format!("#{:02x}{:02x}{:02x}", lift(r), lift(g), lift(b)),
    )
}

#[cfg(windows)]
fn read_hkcu_dword(subkey: &str, value_name: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    };
    let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let val_w: Vec<u16> = value_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut hkey: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return None;
    }
    let mut dtype = 0u32;
    let mut val = 0u32;
    let mut len = 4u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            std::ptr::null_mut(),
            &mut dtype,
            (&mut val as *mut u32).cast::<u8>(),
            &mut len,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if status == 0 && dtype == REG_DWORD && len == 4 {
        Some(val)
    } else {
        None
    }
}
