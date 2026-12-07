// LawnLauncher — mods-manifest.json Schema & Sync into SQLite StateStore
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::Result;
use gw1_core::db::StateStore;
use gw1_core::models::{ModGuardrails, ModRecord, ToolStatusRecord};
use gw1_core::paths::PortablePaths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const VALID_REDISTRIBUTION_STATUSES: &[&str] = &[
    "permitted",
    "open_source_gpl3",
    "open_source_mit",
    "author_granted",
    "pending",
    "pending_permission",
    "local_import_only",
    "denied",
    "prohibited",
];

pub const ALLOWED_FOR_HOSTING_STATUSES: &[&str] = &[
    "permitted",
    "open_source_gpl3",
    "open_source_mit",
    "author_granted",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedistributionMetadata {
    pub source: String,
    pub permission_status: String,
    #[serde(default)]
    pub evidence_url: Option<String>,
    #[serde(default)]
    pub checked_utc: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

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
    #[serde(default)]
    pub redistribution: Option<RedistributionMetadata>,
}

pub const MAX_BUNDLED_MOD_BYTES: u64 = 100 * 1024 * 1024;

/// Required assemblies confirming the bundled Frosty Mod Manager GW1 Runtime SDK is intact.
pub const FROSTY_SDK_REQUIRED_RELPATHS: &[&str] = &[
    "FrostyCore.dll",
    "FrostySdk.dll",
    "FrostyModSupport.dll",
    "Profiles/PVZ1SDK.dll",
];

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
    #[serde(default)]
    pub external_url: Option<String>,
    pub guardrails: ModGuardrails,
    pub verification_status: String,
    #[serde(default)]
    pub redistribution: Option<RedistributionMetadata>,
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

    pub fn list_tool_statuses(&self, paths: &PortablePaths) -> Vec<ToolStatusRecord> {
        self.tools
            .iter()
            .map(|t| {
                let installed = if t.id == "frosty-gw1-sdk" {
                    FROSTY_SDK_REQUIRED_RELPATHS
                        .iter()
                        .all(|rel| paths.tools_dir.join(rel).is_file())
                } else {
                    let target = paths.root.join(&t.install_relpath);
                    target.is_file()
                };
                ToolStatusRecord {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    version: t.version.clone(),
                    license: t.license.clone(),
                    asset_filename: t.asset_filename.clone(),
                    install_relpath: t.install_relpath.clone(),
                    size_bytes: t.size_bytes,
                    sha256: t.sha256.clone(),
                    download_policy: t.download_policy.clone(),
                    verification_status: t.verification_status.clone(),
                    installed,
                }
            })
            .collect()
    }

    pub fn sync_to_store(&self, paths: &PortablePaths, store: &StateStore) -> Result<()> {
        for entry in &self.mods {
            let full_path = paths.root.join(&entry.install_relpath);
            let installed = full_path.is_file();
            let mut touched_assets = Vec::new();
            let mut sha256 = entry.sha256.clone();
            let mut size_bytes = entry.size_bytes;
            let mut fbmod_version = entry.fbmod_version;

            if installed && entry.format == "fbmod" {
                if let Ok(meta) = gw1_fbmod::inspect_fbmod_file(&full_path) {
                    touched_assets = meta.touched_assets;
                    fbmod_version = Some(meta.format_version);
                    if sha256 == "pending_staging" || sha256.is_empty() {
                        sha256 = meta.sha256;
                    }
                    if size_bytes == 0 {
                        size_bytes = meta.file_size_bytes;
                    }
                }
            }

            let rec = ModRecord {
                id: entry.id.clone(),
                name: entry.name.clone(),
                version: entry.version.clone(),
                tier: entry.tier.clone(),
                category: entry.category.clone(),
                format: entry.format.clone(),
                fbmod_version,
                source_relpath: entry.install_relpath.clone(),
                size_bytes,
                sha256,
                download_policy: entry.download_policy.clone(),
                installed,
                local_import: false,
                opt_in_mutator: entry.opt_in_mutator,
                description: entry.description.clone(),
                external_url: entry.external_url.clone(),
                guardrails: entry.guardrails.clone(),
                touched_assets,
            };
            store.upsert_mod(&rec)?;
        }

        let keep_ids: Vec<&str> = self.mods.iter().map(|m| m.id.as_str()).collect();
        store.prune_removed_manifest_mods(&keep_ids)?;

        // Seed curated default profile toggles strictly when a default profile has zero entries
        // yet (`profile_mods` empty), preserving any user-customized enable/disable state.
        let installed_default_ids: Vec<&str> = self
            .mods
            .iter()
            .filter(|m| m.default_enabled && paths.root.join(&m.install_relpath).is_file())
            .map(|m| m.id.as_str())
            .collect();

        for profile_id in ["official-safe", "offline-ai", "gardengate-coop", "cypress-host"] {
            let Ok(existing) = store.list_profile_mods(profile_id) else {
                continue;
            };
            if !existing.is_empty() {
                continue;
            }
            for mod_id in &installed_default_ids {
                let _ = store.set_profile_mod_enabled(profile_id, mod_id, true);
            }
            let extra_id = match profile_id {
                "official-safe" => Some("global-matchmaking"),
                "offline-ai" => Some("gw1-privateplay-ai"),
                _ => None,
            };
            if let Some(mod_id) = extra_id {
                let is_installed = self
                    .mods
                    .iter()
                    .any(|m| m.id == mod_id && paths.root.join(&m.install_relpath).is_file());
                if is_installed {
                    let _ = store.set_profile_mod_enabled(profile_id, mod_id, true);
                }
            }
            let _ = store.auto_sort_profile_mods(profile_id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn frosty_sdk_status_requires_concrete_assemblies_not_empty_tools_dir() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();

        let manifest = ModsManifest {
            schema_version: 1,
            manifest_revision: "test".into(),
            assets_release_base_url: "https://example.invalid".into(),
            tools: vec![ToolAssetEntry {
                id: "frosty-gw1-sdk".into(),
                name: "Frosty SDK".into(),
                version: "1.0.7".into(),
                license: "CC-BY-NC-ND-4.0".into(),
                asset_filename: "frosty-gw1-sdk.zip".into(),
                install_relpath: "tools/".into(),
                size_bytes: 0,
                sha256: "bundled".into(),
                download_policy: "bundled".into(),
                verification_status: "bundled".into(),
                redistribution: None,
            }],
            mods: vec![],
        };

        // Empty tools/ directory must NOT report Frosty SDK as installed
        let before = manifest.list_tool_statuses(&paths);
        assert!(!before[0].installed);

        // Once all required Frosty assemblies exist, it reports installed
        fs::create_dir_all(paths.tools_dir.join("Profiles")).unwrap();
        for rel in FROSTY_SDK_REQUIRED_RELPATHS {
            fs::write(paths.tools_dir.join(rel), b"MZ").unwrap();
        }
        let after = manifest.list_tool_statuses(&paths);
        assert!(after[0].installed);
    }

    #[test]
    fn sync_to_store_seeds_offline_ai_defaults_without_overwriting_user_toggles() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();

        let fbmod_path = paths.mods_core_dir.join("PrivatePlayGW1.fbmod");
        fs::write(fbmod_path, b"not-real-fbmod").unwrap();

        let manifest = ModsManifest {
            schema_version: 1,
            manifest_revision: "test".into(),
            assets_release_base_url: "https://example.invalid".into(),
            tools: vec![],
            mods: vec![ManifestModEntry {
                id: "gw1-privateplay-ai".into(),
                name: "GW1 PrivatePlay (with AI)".into(),
                version: "1.1".into(),
                tier: "core".into(),
                format: "fbmod".into(),
                fbmod_version: Some(5),
                asset_filename: "PrivatePlayGW1.fbmod".into(),
                install_relpath: "mods/core/PrivatePlayGW1.fbmod".into(),
                size_bytes: 14,
                sha256: "pending_staging".into(),
                download_policy: "auto_on_setup".into(),
                default_enabled: false,
                opt_in_mutator: false,
                category: "gamemode".into(),
                description: "Offline AI".into(),
                guardrails: ModGuardrails::default(),
                verification_status: "verified_fixture".into(),
                redistribution: None,
            }],
        };

        manifest.sync_to_store(&paths, &store).unwrap();
        let offline = store.get_profile("offline-ai").unwrap();
        assert_eq!(offline.mods.len(), 1);
        assert!(offline.mods[0].enabled);

        // Disabling the mod must stick across subsequent sync_to_store calls
        store
            .set_profile_mod_enabled("offline-ai", "gw1-privateplay-ai", false)
            .unwrap();
        manifest.sync_to_store(&paths, &store).unwrap();
        let offline_after = store.get_profile("offline-ai").unwrap();
        assert!(!offline_after.mods[0].enabled);
    }
}
