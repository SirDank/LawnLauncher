// LawnLauncher — mods-manifest.json Schema & Sync into SQLite StateStore
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::Result;
use gw1_core::db::StateStore;
use gw1_core::models::{
    ModGuardrails, ModProfile, ModRecord, ToolStatusRecord, OFFICIAL_PROFILE_ID, PRIVATE_PROFILE_ID,
};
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

pub const MAX_BUNDLED_MOD_BYTES: u64 = 350 * 1024 * 1024;

/// Default enabled Core Pack mods for `official-safe` (Official EA Modded).
pub const OFFICIAL_SAFE_DEFAULT_MODS: &[&str] =
    &["gw1-faster-loading", "global-matchmaking", "fresh-bloom"];

/// Default enabled Core Pack mods for the shared `private` preset
/// (Offline AI, GardenGate, and Cypress). Excludes `gw2-abilities-in-gw1` and
/// `pvz-gw1-graveyard-ops` because combining them with `gw1-privateplay-ai`
/// overwrites shared EBX kit/AI/NetworkRegistry assets and crashes `Server::update`.
pub const PRIVATE_MODE_DEFAULT_MODS: &[&str] = &[
    "gw1-faster-loading",
    "gestures-without-restriction",
    "unlock-all-achievements",
    "did-my-mods-load",
    "fresh-bloom",
    "gw1-privateplay-ai",
];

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

        // Seed curated default profile toggles strictly when a preset has zero entries
        // yet (`profile_mods` empty), preserving any user-customized enable/disable state.
        for profile_id in [OFFICIAL_PROFILE_ID, PRIVATE_PROFILE_ID] {
            let Ok(existing) = store.list_profile_mods(profile_id) else {
                continue;
            };
            if !existing.is_empty() {
                continue;
            }
            let Some(defaults) = Self::default_mod_ids_for_profile(profile_id) else {
                continue;
            };
            for mod_id in defaults {
                let is_installed = self
                    .mods
                    .iter()
                    .any(|m| m.id == *mod_id && paths.root.join(&m.install_relpath).is_file());
                if is_installed {
                    let _ = store.set_profile_mod_enabled(profile_id, mod_id, true);
                }
            }
            let _ = store.auto_sort_profile_mods(profile_id);
        }
        Ok(())
    }

    pub fn default_mod_ids_for_profile(profile_id: &str) -> Option<&'static [&'static str]> {
        match profile_id {
            OFFICIAL_PROFILE_ID => Some(OFFICIAL_SAFE_DEFAULT_MODS),
            PRIVATE_PROFILE_ID => Some(PRIVATE_MODE_DEFAULT_MODS),
            _ => None,
        }
    }

    /// Resets a single preset (`official-safe` or `private`) back to its canonical default
    /// enabled mods, disables all other/local/opt-in mods on that preset, re-runs Frosty
    /// auto-sort, and clears that preset's build cache fingerprint without affecting the other
    /// preset.
    pub fn reset_profile_to_defaults(
        &self,
        paths: &PortablePaths,
        store: &StateStore,
        profile_id: &str,
    ) -> Result<ModProfile> {
        let defaults = Self::default_mod_ids_for_profile(profile_id).ok_or_else(|| {
            gw1_core::CoreError::NotFound(format!("unknown preset '{profile_id}'"))
        })?;

        store.disable_all_profile_mods(profile_id)?;
        for mod_id in defaults {
            let is_installed = self
                .mods
                .iter()
                .any(|m| m.id == *mod_id && paths.root.join(&m.install_relpath).is_file());
            if is_installed {
                store.set_profile_mod_enabled(profile_id, mod_id, true)?;
            }
        }
        store.auto_sort_profile_mods(profile_id)?;
        store.clear_build_fingerprint(profile_id)?;
        Ok(store.get_profile(profile_id)?)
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

    fn stub_mod(id: &str, filename: &str, category: &str) -> ManifestModEntry {
        ManifestModEntry {
            id: id.into(),
            name: id.into(),
            version: "1.0".into(),
            tier: "core".into(),
            format: "fbmod".into(),
            fbmod_version: Some(5),
            asset_filename: filename.into(),
            install_relpath: format!("mods/core/{filename}"),
            size_bytes: 14,
            sha256: "bundled".into(),
            download_policy: "bundled".into(),
            default_enabled: true,
            opt_in_mutator: false,
            category: category.into(),
            description: "Test mod".into(),
            external_url: None,
            guardrails: ModGuardrails::default(),
            verification_status: "bundled".into(),
            redistribution: None,
        }
    }

    #[test]
    fn sync_to_store_splits_official_and_private_defaults_without_overwriting_user_toggles() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();

        let fixtures = [
            ("gw1-faster-loading", "GW1_fasterloadingtimes.fbmod", "qol"),
            ("global-matchmaking", "global-matchmaking.fbmod", "qol"),
            ("fresh-bloom", "FreshBloom.fbmod", "visuals"),
            ("gw1-privateplay-ai", "PrivatePlayGW1.fbmod", "gamemode"),
            (
                "gw2-abilities-in-gw1",
                "gw2-abilities-in-gw1-v3.fbmod",
                "gameplay",
            ),
            (
                "unlock-all-achievements",
                "unlock-all-achievements.fbmod",
                "utility",
            ),
            (
                "pvz-gw1-graveyard-ops",
                "pvz-gw1-graveyard-ops-v1.1.fbmod",
                "gamemode",
            ),
        ];
        for (_, fname, _) in fixtures {
            fs::write(paths.mods_core_dir.join(fname), b"not-real-fbmod").unwrap();
        }

        let manifest = ModsManifest {
            schema_version: 1,
            manifest_revision: "test".into(),
            assets_release_base_url: "https://example.invalid".into(),
            tools: vec![],
            mods: fixtures
                .iter()
                .map(|(id, fname, cat)| stub_mod(id, fname, cat))
                .collect(),
        };

        manifest.sync_to_store(&paths, &store).unwrap();

        let official = store.get_profile("official-safe").unwrap();
        let official_ids: Vec<&str> = official
            .mods
            .iter()
            .filter(|m| m.enabled)
            .map(|m| m.mod_id.as_str())
            .collect();
        assert!(official_ids.contains(&"gw1-faster-loading"));
        assert!(official_ids.contains(&"global-matchmaking"));
        assert!(official_ids.contains(&"fresh-bloom"));
        assert!(!official_ids.contains(&"gw1-privateplay-ai"));
        assert!(!official_ids.contains(&"gw2-abilities-in-gw1"));
        assert!(!official_ids.contains(&"unlock-all-achievements"));
        assert!(!official_ids.contains(&"pvz-gw1-graveyard-ops"));

        let private = store.get_profile(PRIVATE_PROFILE_ID).unwrap();
        let private_ids: Vec<&str> = private
            .mods
            .iter()
            .filter(|m| m.enabled)
            .map(|m| m.mod_id.as_str())
            .collect();
        assert!(private_ids.contains(&"gw1-privateplay-ai"));
        assert!(private_ids.contains(&"unlock-all-achievements"));
        assert!(private_ids.contains(&"fresh-bloom"));
        assert!(!private_ids.contains(&"gw2-abilities-in-gw1"));
        assert!(!private_ids.contains(&"pvz-gw1-graveyard-ops"));
        assert!(!private_ids.contains(&"global-matchmaking"));

        // Verify QoL sorts BEFORE PrivatePlay and Fresh-Bloom Remastered
        let qol_pos = private_ids
            .iter()
            .position(|id| *id == "gw1-faster-loading")
            .unwrap();
        let bloom_pos = private_ids
            .iter()
            .position(|id| *id == "fresh-bloom")
            .unwrap();
        assert!(qol_pos < bloom_pos);

        // Disabling a mod must stick across subsequent sync_to_store calls
        store
            .set_profile_mod_enabled(PRIVATE_PROFILE_ID, "gw1-privateplay-ai", false)
            .unwrap();
        manifest.sync_to_store(&paths, &store).unwrap();
        let private_after = store.get_profile(PRIVATE_PROFILE_ID).unwrap();
        assert!(private_after
            .mods
            .iter()
            .any(|m| m.mod_id == "gw1-privateplay-ai" && !m.enabled));

        // Reset to Defaults restores exact defaults, clears build cache, and isolates other preset
        store
            .set_profile_mod_enabled(PRIVATE_PROFILE_ID, "gw2-abilities-in-gw1", true)
            .unwrap();
        store
            .set_profile_mod_enabled(OFFICIAL_PROFILE_ID, "fresh-bloom", false)
            .unwrap();
        store
            .set_build_fingerprint(PRIVATE_PROFILE_ID, "stale-fp")
            .unwrap();

        let reset_private = manifest
            .reset_profile_to_defaults(&paths, &store, PRIVATE_PROFILE_ID)
            .unwrap();
        let reset_ids: Vec<&str> = reset_private
            .mods
            .iter()
            .filter(|m| m.enabled)
            .map(|m| m.mod_id.as_str())
            .collect();
        assert!(reset_ids.contains(&"gw1-privateplay-ai"));
        assert!(!reset_ids.contains(&"gw2-abilities-in-gw1"));
        assert!(store
            .get_build_fingerprint(PRIVATE_PROFILE_ID)
            .unwrap()
            .is_none());

        // Official preset was not touched by resetting Private
        let official_after = store.get_profile(OFFICIAL_PROFILE_ID).unwrap();
        assert!(official_after
            .mods
            .iter()
            .any(|m| m.mod_id == "fresh-bloom" && !m.enabled));
    }
}
