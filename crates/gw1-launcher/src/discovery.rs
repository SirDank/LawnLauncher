// LawnLauncher — GW1 Installation Discovery (EA App / Legacy Origin Only; Never Steam) & VC++ Check
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use gw1_core::GW1_EXE_NAME;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryReport {
    pub detected_path: Option<String>,
    pub source: String,
    pub exe_valid: bool,
    pub vcpp_x64_ok: bool,
    pub missing_vcpp_dlls: Vec<String>,
}

pub fn validate_gw1_dir(dir: &Path) -> bool {
    dir.join(GW1_EXE_NAME).is_file()
}

/// Checks for x64 Visual C++ Redistributable runtime DLLs (`vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140.dll`)
/// to prevent silent 0xC0000005 crashes in GardenGate / Cypress server DLLs.
pub fn check_vcpp_x64_redist() -> (bool, Vec<String>) {
    #[cfg(windows)]
    {
        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        let sys32 = PathBuf::from(sys_root).join("System32");
        let required = ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"];
        let mut missing = Vec::new();
        for dll in required {
            if !sys32.join(dll).is_file() {
                missing.push(dll.to_string());
            }
        }
        (missing.is_empty(), missing)
    }
    #[cfg(not(windows))]
    {
        (true, Vec::new())
    }
}

/// Auto-discovers GW1 via EA App / legacy Origin Registry entries and common EA Games folders.
/// Strictly GW1-only (never probes Steam, as GW1 never shipped on Steam).
pub fn discover_gw1_installation(configured: Option<&str>) -> DiscoveryReport {
    let (vcpp_x64_ok, missing_vcpp_dlls) = check_vcpp_x64_redist();

    if let Some(path_str) = configured {
        let p = PathBuf::from(path_str);
        if validate_gw1_dir(&p) {
            return DiscoveryReport {
                detected_path: Some(p.to_string_lossy().into_owned()),
                source: "Configured path".into(),
                exe_valid: true,
                vcpp_x64_ok,
                missing_vcpp_dlls,
            };
        }
    }

    if let Some((reg_path, reg_source)) = probe_ea_origin_registry() {
        if validate_gw1_dir(&reg_path) {
            return DiscoveryReport {
                detected_path: Some(reg_path.to_string_lossy().into_owned()),
                source: reg_source,
                exe_valid: true,
                vcpp_x64_ok,
                missing_vcpp_dlls,
            };
        }
    }

    let common_candidates = [
        r"C:\Program Files\EA Games\Plants vs Zombies Garden Warfare",
        r"C:\Program Files (x86)\Origin Games\Plants vs Zombies Garden Warfare",
        r"D:\EA Games\Plants vs Zombies Garden Warfare",
        r"D:\Games\Plants vs Zombies Garden Warfare",
        r"E:\EA Games\Plants vs Zombies Garden Warfare",
    ];
    for cand in common_candidates {
        let p = PathBuf::from(cand);
        if validate_gw1_dir(&p) {
            return DiscoveryReport {
                detected_path: Some(cand.to_string()),
                source: "EA App / Origin default folder".into(),
                exe_valid: true,
                vcpp_x64_ok,
                missing_vcpp_dlls,
            };
        }
    }

    DiscoveryReport {
        detected_path: None,
        source: "Not detected".into(),
        exe_valid: false,
        vcpp_x64_ok,
        missing_vcpp_dlls,
    }
}

#[cfg(windows)]
fn probe_ea_origin_registry() -> Option<(PathBuf, String)> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ,
    };

    let probes = [
        (
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{A5AC7D7B-C1D5-4AF9-8829-993DA335BE1B}",
            "InstallLocation",
            "EA / Origin Uninstall Registry",
        ),
        (
            r"SOFTWARE\PopCap\Plants vs Zombies Garden Warfare",
            "Install Dir",
            "PopCap GW1 Registry",
        ),
        (
            r"SOFTWARE\PopCap\Plants vs Zombies Garden Warfare",
            "Path",
            "PopCap GW1 Registry (Path)",
        ),
        (
            r"SOFTWARE\WOW6432Node\PopCap\Plants vs Zombies Garden Warfare",
            "Install Dir",
            "PopCap GW1 Registry (WOW6432Node)",
        ),
        (
            r"SOFTWARE\WOW6432Node\PopCap\Plants vs Zombies Garden Warfare",
            "Path",
            "PopCap GW1 Registry (WOW6432Node Path)",
        ),
    ];

    for (subkey, value_name, label) in probes {
        let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let val_w: Vec<u16> = value_name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut hkey: HKEY = std::ptr::null_mut();
        // SAFETY: Read-only HKLM registry lookup using NUL-terminated UTF-16 strings.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                subkey_w.as_ptr(),
                0,
                KEY_READ,
                &mut hkey,
            )
        };
        if status != 0 {
            continue;
        }
        let mut data_type: u32 = 0;
        let mut buf = [0u8; 1024];
        let mut buf_len = buf.len() as u32;
        // SAFETY: Queries string value into stack buffer and closes handle unconditionally.
        let q_status = unsafe {
            RegQueryValueExW(
                hkey,
                val_w.as_ptr(),
                std::ptr::null_mut(),
                &mut data_type,
                buf.as_mut_ptr(),
                &mut buf_len,
            )
        };
        unsafe { RegCloseKey(hkey) };
        if q_status == 0 && data_type == REG_SZ && buf_len >= 2 {
            let u16s: Vec<u16> = buf[..buf_len as usize]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&c| u16::from_le_bytes(c))
                .take_while(|&w| w != 0)
                .collect();
            let s = String::from_utf16_lossy(&u16s).trim().to_string();
            if !s.is_empty() {
                return Some((PathBuf::from(s), label.to_string()));
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn probe_ea_origin_registry() -> Option<(PathBuf, String)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn validates_synthetic_gw1_directory() {
        let dir = tempdir().unwrap();
        assert!(!validate_gw1_dir(dir.path()));
        std::fs::write(dir.path().join(GW1_EXE_NAME), b"MZ").unwrap();
        assert!(validate_gw1_dir(dir.path()));
        let report = discover_gw1_installation(Some(dir.path().to_str().unwrap()));
        assert!(report.exe_valid);
    }
}
