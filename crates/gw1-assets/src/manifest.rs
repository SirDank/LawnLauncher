// LawnLauncher — mods-manifest.json Schema & Sync into SQLite StateStore
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::Result;
use gw1_core::db::StateStore;
use gw1_core::models::{ModGuardrails, ModRecord};
use gw1_core::paths::PortablePaths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolAssetEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
    pub asset_filename: String,
    pub install_relpath: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub download_policy: String,
    pub verification_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestModEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub tier: String,
    pub format: String,
    pub fbmod_version: Option<u32>,
    pub asset_filename: String,
    pub install_relpath: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub download_policy: String,
    pub default_enabled: bool,
    pub opt_in_mutator: bool,
    pub category: String,
    pub description: String,
    pub guardrails: ModGuardrails,
    pub verification_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModsManifest {
    pub schema_version: u32,
    pub manifest_revision: String,
    pub assets_release_base_url: String,
    pub tools: Vec<ToolAssetEntry>,
    pub mods: Vec<ManifestModEntry>,
}

impl ModsManifest {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn asset_url(&self, asset_filename: &str) -> String {
        let base = self.assets_release_base_url.trim_end_matches('/');
        let encoded: String = asset_filename
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect();
        format!("{base}/{encoded}")
    }

    pub fn sync_to_store(&self, paths: &PortablePaths, store: &StateStore) -> Result<()> {
        for entry in &self.mods {
            let full_path = paths.root.join(&entry.install_relpath);
            let installed = full_path.is_file();
            let touched_assets = if installed && entry.format == "fbmod" {
                gw1_fbmod::inspect_fbmod_file(&full_path)
                    .map(|m| m.touched_assets)
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            let rec = ModRecord {
                id: entry.id.clone(),
                name: entry.name.clone(),
                version: entry.version.clone(),
                tier: entry.tier.clone(),
                category: entry.category.clone(),
                format: entry.format.clone(),
                fbmod_version: entry.fbmod_version,
                source_relpath: entry.install_relpath.clone(),
                size_bytes: entry.size_bytes,
                sha256: entry.sha256.clone(),
                download_policy: entry.download_policy.clone(),
                installed,
                local_import: false,
                opt_in_mutator: entry.opt_in_mutator,
                description: entry.description.clone(),
                guardrails: entry.guardrails.clone(),
                touched_assets,
            };
            store.upsert_mod(&rec)?;
        }
        Ok(())
    }
}
