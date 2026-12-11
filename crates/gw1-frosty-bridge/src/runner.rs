// LawnLauncher — Headless Frosty Worker NDJSON Stream Runner
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::cache::{
    compute_build_fingerprint, fingerprint_gw1_patch, BuildFingerprintInput,
    WORKER_PROTOCOL_VERSION,
};
use crate::junction::{prepare_safe_moddata_tree, remove_junction_safe};
use crate::{FrostyBridgeError, Result};
use gw1_core::paths::validate_profile_id;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrostyProgressEvent {
    pub event: String,
    pub stage: String,
    pub percent: u8,
    pub message: String,
    pub ok: Option<bool>,
    pub error: Option<String>,
    pub worker_version: Option<String>,
    pub frosty_assemblies_present: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrostyBuildOutcome {
    pub profile_id: String,
    pub moddata_dir: PathBuf,
    pub fingerprint: String,
    pub cache_hit: bool,
}

fn new_hidden_command(exe: &Path) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub async fn run_worker_self_test(worker_exe: &Path) -> Result<FrostyProgressEvent> {
    if !worker_exe.is_file() {
        return Err(FrostyBridgeError::WorkerMissing(
            worker_exe.display().to_string(),
        ));
    }

    let output = new_hidden_command(worker_exe)
        .arg("--self-test")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let first_line = stdout
        .lines()
        .find(|l| l.trim_start().starts_with('{'))
        .ok_or_else(|| FrostyBridgeError::WorkerFailed {
            code: output.status.code().unwrap_or(-1),
            message: format!("no NDJSON output from worker: {stdout}"),
        })?;

    Ok(serde_json::from_str(first_line)?)
}

/// Compiles `<GameDir>\ModData\<profile_id>` via the headless `.NET Framework 4.8` worker.
///
/// Takes `cached_fingerprint: Option<&str>` instead of `&StateStore` so callers (such as
/// async Tauri commands) never hold a `!Send` `MutexGuard<StateStore>` across `.await`.
/// Callers should persist `outcome.fingerprint` to `StateStore` when `!outcome.cache_hit`.
pub async fn compile_profile_moddata<F>(
    cached_fingerprint: Option<&str>,
    worker_exe: &Path,
    game_dir: &Path,
    profile_id: &str,
    ordered_mod_paths: &[(PathBuf, String)],
    mut on_progress: F,
) -> Result<FrostyBuildOutcome>
where
    F: FnMut(FrostyProgressEvent),
{
    validate_profile_id(profile_id)?;

    let moddata_dir = game_dir.join("ModData").join(profile_id);
    let gw1_patch_fingerprint = fingerprint_gw1_patch(game_dir)?;
    let fingerprint = compute_build_fingerprint(&BuildFingerprintInput {
        ordered_mod_sha256s: ordered_mod_paths.iter().map(|(_, h)| h.clone()).collect(),
        gw1_patch_fingerprint,
        worker_version: WORKER_PROTOCOL_VERSION.to_string(),
    });

    // Skip redundant compilation only if ModData contains real compiled output and fingerprint matches
    if moddata_has_compiled_output(&moddata_dir, !ordered_mod_paths.is_empty())
        && cached_fingerprint == Some(fingerprint.as_str())
    {
        on_progress(FrostyProgressEvent {
            event: "complete".into(),
            stage: "cache_hit".into(),
            percent: 100,
            message: format!("ModData cache hit for profile '{profile_id}' — skipping rebuild."),
            ok: Some(true),
            error: None,
            worker_version: Some(WORKER_PROTOCOL_VERSION.into()),
            frosty_assemblies_present: None,
        });
        return Ok(FrostyBuildOutcome {
            profile_id: profile_id.to_string(),
            moddata_dir,
            fingerprint,
            cache_hit: true,
        });
    }

    if !worker_exe.is_file() {
        return Err(FrostyBridgeError::WorkerMissing(
            worker_exe.display().to_string(),
        ));
    }

    let has_frosty_sdk = worker_exe
        .parent()
        .map(has_required_frosty_assemblies)
        .unwrap_or(false);
    let patch_data_dir = moddata_dir.join("Update").join("Patch").join("Data");

    if ordered_mod_paths.is_empty() || !has_frosty_sdk {
        on_progress(FrostyProgressEvent {
            event: "progress".into(),
            stage: "junctions".into(),
            percent: 10,
            message: "Preparing isolated ModData tree with unprivileged NTFS junctions...".into(),
            ok: None,
            error: None,
            worker_version: Some(WORKER_PROTOCOL_VERSION.into()),
            frosty_assemblies_present: None,
        });

        prepare_safe_moddata_tree(game_dir, &moddata_dir)?;
    } else if moddata_dir.is_dir() && !patch_data_dir.join("mods.json").is_file() {
        remove_junction_safe(&moddata_dir)?;
    }

    let moddata_root = game_dir.join("ModData");
    std::fs::create_dir_all(&moddata_root)?;
    let mods_json_path = moddata_root.join(format!(".lawnlauncher_{profile_id}_mods.json"));
    let raw_paths: Vec<String> = ordered_mod_paths
        .iter()
        .map(|(p, _)| p.to_string_lossy().into_owned())
        .collect();
    std::fs::write(&mods_json_path, serde_json::to_string_pretty(&raw_paths)?)?;
    let _mods_json_cleanup = TempFileCleanup(mods_json_path.clone());

    let mut cmd = new_hidden_command(worker_exe);
    cmd.arg("--compile");
    cmd.arg("--game-dir").arg(game_dir);
    cmd.arg("--profile").arg(profile_id);
    cmd.arg("--out-dir").arg(&moddata_dir);
    cmd.arg("--mods-json").arg(&mods_json_path);

    if let Some(app_root) = worker_exe.parent().and_then(|d| d.parent()) {
        let data_dir = app_root.join("data");
        if data_dir.is_dir() {
            cmd.arg("--cache-dir").arg(data_dir.join("frosty-cache"));
        }
    }

    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    let mut child = cmd.spawn()?;

    // Drain stderr completely to EOF concurrently so verbose .NET stack traces (>64 KiB)
    // can never block the worker on a full Win32 pipe buffer, while retaining up to 64 KiB.
    let stderr_task = child.stderr.take().map(|mut stderr| {
        tokio::spawn(async move {
            const MAX_CAPTURE_BYTES: usize = 64 * 1024;
            let mut captured = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                match stderr.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if captured.len() < MAX_CAPTURE_BYTES {
                            let remaining = MAX_CAPTURE_BYTES - captured.len();
                            captured.extend_from_slice(&chunk[..n.min(remaining)]);
                        }
                    }
                }
            }
            String::from_utf8_lossy(&captured).trim().to_string()
        })
    });

    let mut last_error: Option<String> = None;
    if let Some(stdout) = child.stdout.take() {
        let mut lines = BufReader::new(stdout).lines();
        while let Some(line) = lines.next_line().await? {
            if let Ok(ev) = serde_json::from_str::<FrostyProgressEvent>(&line) {
                if let Some(ref err) = ev.error {
                    last_error = Some(err.clone());
                }
                on_progress(ev);
            }
        }
    }

    let status = child.wait().await?;
    let stderr_text = match stderr_task {
        Some(handle) => handle.await.unwrap_or_default(),
        None => String::new(),
    };
    drop(_mods_json_cleanup);

    if !status.success() {
        let message = match (last_error, stderr_text.is_empty()) {
            (Some(err), true) => err,
            (Some(err), false) => format!("{err} (stderr: {stderr_text})"),
            (None, false) => stderr_text,
            (None, true) => "unknown worker failure".into(),
        };
        return Err(FrostyBridgeError::WorkerFailed {
            code: status.code().unwrap_or(-1),
            message,
        });
    }

    Ok(FrostyBuildOutcome {
        profile_id: profile_id.to_string(),
        moddata_dir,
        fingerprint,
        cache_hit: false,
    })
}

struct TempFileCleanup(PathBuf);

impl Drop for TempFileCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Checks that all four required upstream FrostyToolsuiteGW1Linux assemblies exist
/// alongside `gw1-frosty-worker.exe`.
pub fn has_required_frosty_assemblies(worker_dir: &Path) -> bool {
    worker_dir.join("FrostyCore.dll").is_file()
        && worker_dir.join("FrostySdk.dll").is_file()
        && worker_dir.join("FrostyModSupport.dll").is_file()
        && worker_dir.join("Profiles").join("PVZ1SDK.dll").is_file()
}

/// Verifies `ModData/<profile>` actually contains compiled output before allowing a cache hit.
/// Prevents stale SQLite fingerprints from skipping compilation when `ModData` is empty or incomplete.
pub fn moddata_has_compiled_output(moddata_dir: &Path, requires_mod_artifacts: bool) -> bool {
    if !moddata_dir.is_dir() || !moddata_dir.join("Data").is_dir() {
        return false;
    }
    if !requires_mod_artifacts {
        return true;
    }
    let patch_data = moddata_dir.join("Update").join("Patch").join("Data");
    patch_data.join("mods.json").is_file()
        || patch_data.join("layout.toc").is_file()
        || moddata_dir.join("Data").join("layout.toc").is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn empty_moddata_dir_does_not_satisfy_cache_hit() {
        let dir = tempdir().unwrap();
        let moddata = dir.path().join("ModData").join("offline-ai");
        std::fs::create_dir_all(&moddata).unwrap();
        assert!(!moddata_has_compiled_output(&moddata, true));

        // Data dir alone without compiled toc/mods.json still fails when mods are enabled
        std::fs::create_dir_all(moddata.join("Data")).unwrap();
        assert!(!moddata_has_compiled_output(&moddata, true));
        assert!(moddata_has_compiled_output(&moddata, false));

        // Once compiled Update/Patch/Data/mods.json exists, cache hit is valid
        let patch_data = moddata.join("Update").join("Patch").join("Data");
        std::fs::create_dir_all(&patch_data).unwrap();
        std::fs::write(patch_data.join("mods.json"), b"[]").unwrap();
        assert!(moddata_has_compiled_output(&moddata, true));
    }
}
