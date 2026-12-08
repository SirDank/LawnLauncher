// LawnLauncher — WebView2 Portable Isolation & Missing-Runtime Win32 winget Preflight
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use gw1_core::paths::PortablePaths;

/// Verifies that LawnLauncher is not running from a UAC-protected folder (`%ProgramFiles%`,
/// `%ProgramFiles(x86)%`, `%WINDIR%`) and that `<AppRoot>\data` is writable BEFORE initializing
/// WebView2. On failure, displays a native Win32 `MessageBoxW` and returns `false` so the app
/// exits cleanly without creating partial state or falling back to `%LOCALAPPDATA%`.
pub fn ensure_portable_root_writable(paths: &PortablePaths) -> bool {
    let protected = paths.is_in_protected_program_files();
    let writable = !protected && paths.ensure_layout().is_ok() && paths.is_writable();
    if writable {
        return true;
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

        let title: Vec<u16> = "LawnLauncher — Portable Folder Is Not Writable\0"
            .encode_utf16()
            .collect();
        let reason = if protected {
            format!(
                "LawnLauncher cannot run from a UAC-protected system folder:\n{}\n\n\
                 Move the LawnLauncher folder to a user-writable location (for example, C:\\Games\\LawnLauncher\\) and launch it again.",
                paths.root.display()
            )
        } else {
            format!(
                "LawnLauncher cannot write to its portable data folder:\n{}\n\n\
                 Move the LawnLauncher folder to a writable directory or check folder permissions, then launch it again.",
                paths.data_dir.display()
            )
        };
        let body: Vec<u16> = reason.encode_utf16().chain(std::iter::once(0)).collect();

        // SAFETY: NUL-terminated UTF-16 strings passed to standard Win32 MessageBoxW.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                body.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }

    #[cfg(not(windows))]
    {
        tracing::error!(
            "Portable root {} is protected or not writable (protected={})",
            paths.root.display(),
            protected
        );
    }

    false
}

/// Configures optional sibling Fixed-Version WebView2 (`<AppRoot>\runtime\webview2\`),
/// verifies Evergreen WebView2 availability on Windows 10/11, and prompts with a native
/// Win32 `MessageBoxW` offering 1-click `winget install -e --id Microsoft.EdgeWebView2Runtime`
/// if neither runtime is available.
pub fn ensure_webview2_runtime(paths: &PortablePaths) -> bool {
    if paths.has_fixed_webview2_runtime() {
        std::env::set_var(
            "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
            &paths.runtime_webview2_dir,
        );
        return true;
    }

    #[cfg(windows)]
    {
        if is_evergreen_webview2_installed() {
            return true;
        }
        prompt_winget_webview2_install()
    }

    #[cfg(not(windows))]
    {
        true
    }
}

#[cfg(windows)]
fn is_evergreen_webview2_installed() -> bool {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_READ,
    };

    const WEBVIEW2_CLIENT_GUID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let checks: [(HKEY, String); 3] = [
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLIENT_GUID}"),
        ),
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLIENT_GUID}"),
        ),
        (
            HKEY_CURRENT_USER,
            format!(r"Software\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLIENT_GUID}"),
        ),
    ];

    let pv_wide: Vec<u16> = "pv\0".encode_utf16().collect();
    for (root, subkey) in checks {
        let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hkey: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) } == 0 {
            let mut dtype = 0u32;
            let mut buf = [0u8; 128];
            let mut len = buf.len() as u32;
            let ok = unsafe {
                RegQueryValueExW(
                    hkey,
                    pv_wide.as_ptr(),
                    std::ptr::null_mut(),
                    &mut dtype,
                    buf.as_mut_ptr(),
                    &mut len,
                )
            } == 0
                && len > 4;
            unsafe { RegCloseKey(hkey) };
            if ok {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
fn prompt_winget_webview2_install() -> bool {
    use std::process::Command;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDYES, MB_ICONWARNING, MB_YESNO,
    };

    let title: Vec<u16> = "LawnLauncher — Microsoft Edge WebView2 Required\0"
        .encode_utf16()
        .collect();
    let body: Vec<u16> = concat!(
        "Microsoft Edge WebView2 Runtime was not found (and no portable runtime\\webview2\\ folder exists).\n\n",
        "Install Evergreen WebView2 Runtime now via winget?\n",
        "(winget install -e --id Microsoft.EdgeWebView2Runtime)\0"
    )
    .encode_utf16()
    .collect();

    // SAFETY: NUL-terminated UTF-16 strings passed to standard Win32 MessageBoxW.
    let choice = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONWARNING,
        )
    };
    if choice == IDYES {
        let status = Command::new("winget")
            .args([
                "install",
                "-e",
                "--id",
                "Microsoft.EdgeWebView2Runtime",
                "--accept-source-agreements",
                "--accept-package-agreements",
            ])
            .status();
        return status.map(|s| s.success()).unwrap_or(false);
    }
    false
}
