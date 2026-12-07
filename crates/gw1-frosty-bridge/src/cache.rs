// LawnLauncher — Deterministic SHA-256 ModData Build Cache
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::Result;
use gw1_core::hash::sha256_file;
use sha2::{Digest, Sha256};
use std::path::Path;

pub const WORKER_PROTOCOL_VERSION: &str = "1.0.0-net48";

#[derive(Debug, Clone)]
pub struct BuildFingerprintInput {
    pub ordered_mod_sha256s: Vec<String>,
    pub gw1_patch_fingerprint: String,
    pub worker_version: String,
}

/// Computes deterministic SHA-256 build key for `(ordered_mod_sha256s, gw1_patch_fingerprint, worker_version)`.
/// Order-sensitive: swapping two mods in load order always invalidates the cache.
pub fn compute_build_fingerprint(input: &BuildFingerprintInput) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"lawnlauncher-moddata-v1\0");
    hasher.update(input.worker_version.as_bytes());
    hasher.update(b"\0");
    hasher.update(input.gw1_patch_fingerprint.as_bytes());
    hasher.update(b"\0");
    for mod_hash in &input.ordered_mod_sha256s {
        hasher.update(mod_hash.to_ascii_lowercase().as_bytes());
        hasher.update(b"\n");
    }
    hex::encode(hasher.finalize())
}

/// Computes a lightweight fingerprint of `<GameDir>\Update\Patch\Data\layout.toc`
/// (falling back to `PVZ.Main_Win64_Retail.exe` metadata if absent in synthetic fixtures).
pub fn fingerprint_gw1_patch(game_dir: &Path) -> Result<String> {
    let patch_toc = game_dir
        .join("Update")
        .join("Patch")
        .join("Data")
        .join("layout.toc");
    if patch_toc.is_file() {
        return Ok(sha256_file(&patch_toc)?);
    }
    let exe = game_dir.join(gw1_core::GW1_EXE_NAME);
    if exe.is_file() {
        let meta = std::fs::metadata(&exe)?;
        return Ok(format!("exe-len-{}", meta.len()));
    }
    Ok("synthetic-gw1-patch".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_fingerprint_is_order_sensitive() {
        let a = compute_build_fingerprint(&BuildFingerprintInput {
            ordered_mod_sha256s: vec!["aaa".into(), "bbb".into()],
            gw1_patch_fingerprint: "patch1".into(),
            worker_version: WORKER_PROTOCOL_VERSION.into(),
        });
        let b = compute_build_fingerprint(&BuildFingerprintInput {
            ordered_mod_sha256s: vec!["bbb".into(), "aaa".into()],
            gw1_patch_fingerprint: "patch1".into(),
            worker_version: WORKER_PROTOCOL_VERSION.into(),
        });
        assert_ne!(a, b);
    }
}
