// LawnLauncher — Portable GW1 Mod Manager & Launch Hub
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::{CoreError, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Executable-relative portable directory layout.
/// Never writes to `%APPDATA%` or `%LOCALAPPDATA%`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortablePaths {
    pub root: PathBuf,
    pub tools_dir: PathBuf,
    pub mods_dir: PathBuf,
    pub mods_core_dir: PathBuf,
    pub mods_heavy_dir: PathBuf,
    pub mods_local_dir: PathBuf,
    pub profiles_dir: PathBuf,
    pub data_dir: PathBuf,
    pub webview_dir: PathBuf,
    pub update_staging_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub runtime_webview2_dir: PathBuf,
    pub db_path: PathBuf,
    pub config_path: PathBuf,
    pub session_guard_path: PathBuf,
    pub manifest_path: PathBuf,
}

impl PortablePaths {
    pub fn from_current_exe() -> Result<Self> {
        let exe = std::env::current_exe().map_err(|e| CoreError::PortablePath(e.to_string()))?;
        let root = exe
            .parent()
            .ok_or_else(|| CoreError::PortablePath("executable has no parent directory".into()))?
            .to_path_buf();
        Ok(Self::from_root(root))
    }

    pub fn from_root(root: PathBuf) -> Self {
        let tools_dir = root.join("tools");
        let mods_dir = root.join("mods");
        let mods_core_dir = mods_dir.join("core");
        let mods_heavy_dir = mods_dir.join("heavy");
        let mods_local_dir = mods_dir.join("local");
        let profiles_dir = root.join("profiles");
        let data_dir = root.join("data");
        let webview_dir = data_dir.join("webview");
        let update_staging_dir = data_dir.join("update-staging");
        let logs_dir = data_dir.join("logs");
        let runtime_webview2_dir = root.join("runtime").join("webview2");
        let db_path = data_dir.join("app.db");
        let config_path = data_dir.join("config.toml");
        let session_guard_path = data_dir.join("session_guard.json");
        let manifest_path = root.join("mods-manifest.json");

        Self {
            root,
            tools_dir,
            mods_dir,
            mods_core_dir,
            mods_heavy_dir,
            mods_local_dir,
            profiles_dir,
            data_dir,
            webview_dir,
            update_staging_dir,
            logs_dir,
            runtime_webview2_dir,
            db_path,
            config_path,
            session_guard_path,
            manifest_path,
        }
    }

    pub fn ensure_layout(&self) -> Result<()> {
        for dir in [
            &self.tools_dir,
            &self.mods_core_dir,
            &self.mods_heavy_dir,
            &self.mods_local_dir,
            &self.profiles_dir,
            &self.data_dir,
            &self.webview_dir,
            &self.update_staging_dir,
            &self.logs_dir,
        ] {
            fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// Detects whether LawnLauncher was placed inside a read-only UAC-protected directory
    /// such as `%ProgramFiles%`, `%ProgramFiles(x86)%`, or `%WINDIR%`.
    pub fn is_in_protected_program_files(&self) -> bool {
        is_protected_windows_dir(&self.root)
    }

    pub fn has_fixed_webview2_runtime(&self) -> bool {
        self.runtime_webview2_dir
            .join("msedgewebview2.exe")
            .is_file()
    }

    pub fn is_writable(&self) -> bool {
        let probe = self.data_dir.join(".write_probe");
        match fs::write(&probe, b"ok") {
            Ok(()) => {
                let _ = fs::remove_file(&probe);
                true
            }
            Err(_) => false,
        }
    }
}

pub fn is_protected_windows_dir(path: &Path) -> bool {
    let normalized = path
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase();

    let env_prefixes = [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "WINDIR",
    ];
    for key in env_prefixes {
        if let Ok(val) = std::env::var(key) {
            let norm_val = val
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_ascii_lowercase();
            if !norm_val.is_empty()
                && (normalized == norm_val || normalized.starts_with(&format!("{norm_val}\\")))
            {
                return true;
            }
        }
    }

    normalized.contains("\\program files\\")
        || normalized.contains("\\program files (x86)\\")
        || normalized.ends_with("\\program files")
        || normalized.ends_with("\\program files (x86)")
        || normalized == "c:\\windows"
        || normalized.starts_with("c:\\windows\\")
}

/// Validates that a profile ID is safe to join into `<GameDir>\ModData\<profile_id>`
/// without path traversal or invalid Windows filename characters.
pub fn validate_profile_id(profile_id: &str) -> Result<()> {
    let trimmed = profile_id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(CoreError::PortablePath(
            "profile_id must be 1..=64 characters".into(),
        ));
    }
    if trimmed.contains("..")
        || trimmed.starts_with('.')
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(CoreError::PortablePath(format!(
            "profile_id '{profile_id}' contains invalid path characters"
        )));
    }
    Ok(())
}

/// Atomically writes `bytes` to `path` via a unique sibling temp file, retrying briefly on
/// transient Windows AV/indexer file-sharing locks and cleaning up the temp file on failure.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let tmp_name = format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    );
    let tmp_path = path.with_file_name(tmp_name);
    if let Err(err) = fs::write(&tmp_path, bytes) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    let mut last_err = None;
    for attempt in 0..4 {
        match fs::rename(&tmp_path, path) {
            Ok(()) => return Ok(()),
            Err(err) => {
                last_err = Some(err);
                if attempt < 3 {
                    std::thread::sleep(std::time::Duration::from_millis(25 * (attempt + 1)));
                }
            }
        }
    }
    let _ = fs::remove_file(&tmp_path);
    Err(last_err.unwrap_or_else(|| std::io::Error::other("atomic rename failed")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn creates_isolated_portable_layout() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().to_path_buf());
        paths.ensure_layout().unwrap();
        assert!(paths.webview_dir.is_dir());
        assert!(paths.mods_core_dir.is_dir());
        assert!(paths.mods_heavy_dir.is_dir());
        assert!(paths.mods_local_dir.is_dir());
        assert!(paths.logs_dir.is_dir());
        assert!(paths.is_writable());
    }

    #[test]
    fn flags_program_files_as_protected_with_boundary_check() {
        assert!(is_protected_windows_dir(Path::new(
            r"C:\Program Files\LawnLauncher"
        )));
        assert!(is_protected_windows_dir(Path::new(
            r"C:\Program Files (x86)\LawnLauncher"
        )));
        assert!(!is_protected_windows_dir(Path::new(
            r"C:\Games\LawnLauncher"
        )));
        assert!(!is_protected_windows_dir(Path::new(
            r"C:\Program Files-Portable\LawnLauncher"
        )));
    }

    #[test]
    fn validates_profile_ids_against_path_traversal() {
        assert!(validate_profile_id("offline-ai").is_ok());
        assert!(validate_profile_id("gardengate_coop_1").is_ok());
        assert!(validate_profile_id("../Data").is_err());
        assert!(validate_profile_id("a/b").is_err());
        assert!(validate_profile_id(r"a\b").is_err());
        assert!(validate_profile_id("").is_err());
    }
}
