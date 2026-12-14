// LawnLauncher — mods-manifest.json Schema & Sync into SQLite StateStore
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::{AssetsError, Result};
use gw1_core::db::StateStore;
use gw1_core::hash::sha256_file;
use gw1_core::models::{
    ModGuardrails, ModProfile, ModRecord, ToolStatusRecord, OFFICIAL_PROFILE_ID, PRIVATE_PROFILE_ID,
};
use gw1_core::paths::{write_bytes_atomic, PortablePaths};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const STANDING_MOD_ASSETS_BASE_URL: &str =
    "https://github.com/SirDank/LawnLauncher/releases/download/mod-assets";
const MAX_REMOTE_MANIFEST_BYTES: usize = 2 * 1024 * 1024;

/// Legacy version-suffixed Core Pack filenames from v1.0.0/v1.0.1 portable bundles that are
/// migrated in-place to static filenames so SHA-256 delta updates target stable paths.
pub const LEGACY_CORE_MOD_RENAMES: &[(&str, &str)] = &[
    (
        "gw2-abilities-in-gw1-v3.fbmod",
        "gw2-abilities-in-gw1.fbmod",
    ),
    (
        "pvz-gw1-graveyard-ops-v1.1.fbmod",
        "pvz-gw1-graveyard-ops.fbmod",
    ),
];

pub fn is_sha256_hex(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn is_safe_static_asset_filename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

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

pub const MAX_BUNDLED_MOD_BYTES: u64 = 750 * 1024 * 1024;

/// Default enabled mods for `official-safe` (Official EA Modded).
/// Strictly client-side QoL, matchmaking, cosmetics, UI, lighting, and audio mods with zero
/// gameplay/weapon-physics/network-registry changes and zero mutual conflicts.
pub const OFFICIAL_SAFE_DEFAULT_MODS: &[&str] = &[
    "gw1-faster-loading",
    "global-matchmaking",
    "gw1-text-polish-patch",
    "consistent-sensitivity",
    "infinity-fix",
    "quick-start-coop",
    "size-camera",
    "fresh-bloom",
    "archaeologist-paleontologist-fix",
    "beta-hud-imitation",
    "gw1-mesh-import-character-pack",
    "hotline-miami-colombian",
    "nametag-sky-blue",
    "night-time-menu",
    "restore-slenderman",
    "scarecrow-chomper",
    "suburban-flats-zombot-ambiance",
    "sunflower-baldpatch",
    "sunrise-main-street",
    "super-party-info",
    "beta-zombie-healing-audio",
    "e3-graveyard-ops-spawn-sound",
    "extended-sound-range",
    "higher-quality-soundtrack",
    "less-splatty-crossbow",
];

/// Default enabled mods for the shared `private` preset
/// (Offline AI, GardenGate, and Cypress). Excludes conflicting total conversions (`gw2-abilities-in-gw1`,
/// `pvz-gw1-graveyard-ops`, `gw1-character-pack`, `ops-kaizo`) because combining them with
/// `gw1-privateplay-ai` overwrites shared EBX kit/AI/NetworkRegistry assets and crashes `Server::update`.
pub const PRIVATE_MODE_DEFAULT_MODS: &[&str] = &[
    "gw1-faster-loading",
    "gestures-without-restriction",
    "gw1-text-polish-patch",
    "consistent-sensitivity",
    "infinity-fix",
    "no-cosmetic-restrictions",
    "quick-start-coop",
    "size-camera",
    "gw1-privateplay-ai",
    "gw1-polish-patch",
    "no-pre-round",
    "fresh-bloom",
    "archaeologist-paleontologist-fix",
    "beta-hud-imitation",
    "gw1-mesh-import-character-pack",
    "hotline-miami-colombian",
    "restore-slenderman",
    "scarecrow-chomper",
    "suburban-flats-zombot-ambiance",
    "sunflower-baldpatch",
    "sunrise-main-street",
    "super-party-info",
    "beta-zombie-healing-audio",
    "e3-graveyard-ops-spawn-sound",
    "extended-sound-range",
    "higher-quality-soundtrack",
    "less-splatty-crossbow",
    "unlock-all-achievements",
    "did-my-mods-load",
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

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        let serialized = format!("{}\n", serde_json::to_string_pretty(self)?);
        write_bytes_atomic(path, serialized.as_bytes())?;
        Ok(())
    }

    /// Validates a remotely fetched `mods-manifest.json` from the standing `mod-assets` release
    /// before writing it to disk, blocking path traversal, URL hijacking, or unhashed auto-downloads.
    pub fn validate_remote(&self) -> Result<()> {
        if self.schema_version != 1 {
            return Err(AssetsError::Update(format!(
                "Unsupported remote mods-manifest schema_version: {}",
                self.schema_version
            )));
        }
        if self.assets_release_base_url.trim_end_matches('/') != STANDING_MOD_ASSETS_BASE_URL {
            return Err(AssetsError::Update(
                "Remote mods-manifest assets_release_base_url must match official mod-assets release."
                    .into(),
            ));
        }
        if self.mods.is_empty() {
            return Err(AssetsError::Update(
                "Remote mods-manifest contains no mods.".into(),
            ));
        }

        for m in &self.mods {
            if !is_safe_static_asset_filename(&m.asset_filename) {
                return Err(AssetsError::Update(format!(
                    "Remote mods-manifest has invalid asset_filename '{}' for mod '{}'.",
                    m.asset_filename, m.id
                )));
            }
            let expected_prefix = if m.tier.eq_ignore_ascii_case("heavy") {
                "mods/heavy/"
            } else {
                "mods/core/"
            };
            let expected_relpath = format!("{expected_prefix}{}", m.asset_filename);
            if m.install_relpath != expected_relpath {
                return Err(AssetsError::Update(format!(
                    "Remote mods-manifest install_relpath '{}' does not match '{}'.",
                    m.install_relpath, expected_relpath
                )));
            }
            if matches!(
                m.download_policy.as_str(),
                "auto_on_setup" | "manual" | "on_enable"
            ) && !is_sha256_hex(&m.sha256)
            {
                return Err(AssetsError::Update(format!(
                    "Remote mods-manifest mod '{}' requires a 64-char SHA-256 digest.",
                    m.id
                )));
            }
        }

        for t in &self.tools {
            if !is_safe_static_asset_filename(&t.asset_filename) {
                return Err(AssetsError::Update(format!(
                    "Remote mods-manifest has invalid tool asset_filename '{}'.",
                    t.asset_filename
                )));
            }
            if t.install_relpath.contains("..")
                || t.install_relpath.starts_with('/')
                || t.install_relpath.starts_with('\\')
            {
                return Err(AssetsError::Update(format!(
                    "Remote mods-manifest has unsafe tool install_relpath '{}'.",
                    t.install_relpath
                )));
            }
        }

        Ok(())
    }

    pub async fn fetch_remote_manifest(client: &reqwest::Client, base_url: &str) -> Result<Self> {
        let url = format!("{}/mods-manifest.json", base_url.trim_end_matches('/'));
        let safe_url = crate::updater::validate_github_release_asset_url(&url)?;
        let resp = client.get(&safe_url).send().await?.error_for_status()?;
        if let Some(len) = resp.content_length() {
            if len > MAX_REMOTE_MANIFEST_BYTES as u64 {
                return Err(AssetsError::Update(format!(
                    "Remote mods-manifest.json ({len} bytes) exceeds 2 MiB limit."
                )));
            }
        }
        let body = resp.bytes().await?;
        if body.len() > MAX_REMOTE_MANIFEST_BYTES {
            return Err(AssetsError::Update(
                "Remote mods-manifest.json exceeded 2 MiB size limit.".into(),
            ));
        }
        let parsed: Self = serde_json::from_slice(&body)?;
        parsed.validate_remote()?;
        Ok(parsed)
    }

    pub fn migrate_legacy_core_mod_filenames(paths: &PortablePaths) {
        for (legacy_name, static_name) in LEGACY_CORE_MOD_RENAMES {
            let legacy_path = paths.mods_core_dir.join(legacy_name);
            let static_path = paths.mods_core_dir.join(static_name);
            if legacy_path.is_file() && !static_path.exists() {
                let _ = fs::rename(&legacy_path, &static_path);
            }
        }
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
        Self::migrate_legacy_core_mod_filenames(paths);

        for entry in &self.mods {
            let full_path = paths.root.join(&entry.install_relpath);
            let installed = full_path.is_file();
            let mut touched_assets = Vec::new();
            let mut sha256 = entry.sha256.clone();
            let mut size_bytes = entry.size_bytes;
            let mut fbmod_version = entry.fbmod_version;
            let mut update_available = false;
            let manifest_has_hash = is_sha256_hex(&entry.sha256);

            if installed {
                if entry.format == "fbmod" {
                    match gw1_fbmod::inspect_fbmod_file(&full_path) {
                        Ok(meta) => {
                            touched_assets = meta.touched_assets;
                            fbmod_version = Some(meta.format_version);
                            if !manifest_has_hash {
                                sha256 = meta.sha256;
                            } else if !meta.sha256.eq_ignore_ascii_case(entry.sha256.trim()) {
                                update_available = true;
                            }
                            if size_bytes == 0 {
                                size_bytes = meta.file_size_bytes;
                            }
                        }
                        Err(_) => {
                            if manifest_has_hash {
                                update_available = match sha256_file(&full_path) {
                                    Ok(actual) => !actual.eq_ignore_ascii_case(entry.sha256.trim()),
                                    Err(_) => true,
                                };
                            }
                        }
                    }
                } else if manifest_has_hash {
                    update_available = match sha256_file(&full_path) {
                        Ok(actual) => !actual.eq_ignore_ascii_case(entry.sha256.trim()),
                        Err(_) => true,
                    };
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
                update_available,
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
        // Seed directly from manifest membership so fresh portable installs (before mods
        // finish downloading from `mod-assets`) still receive the exact canonical presets.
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
                if self.mods.iter().any(|m| m.id == *mod_id) {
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
        _paths: &PortablePaths,
        store: &StateStore,
        profile_id: &str,
    ) -> Result<ModProfile> {
        let defaults = Self::default_mod_ids_for_profile(profile_id).ok_or_else(|| {
            gw1_core::CoreError::NotFound(format!("unknown preset '{profile_id}'"))
        })?;

        store.disable_all_profile_mods(profile_id)?;
        for mod_id in defaults {
            if self.mods.iter().any(|m| m.id == *mod_id) {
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
    use gw1_core::hash::sha256_bytes;
    use tempfile::tempdir;

    #[test]
    fn frosty_sdk_status_requires_concrete_assemblies_not_empty_tools_dir() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();

        let manifest = ModsManifest {
            schema_version: 1,
            manifest_revision: "test".into(),
            assets_release_base_url: STANDING_MOD_ASSETS_BASE_URL.into(),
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

    fn stub_mod(id: &str, filename: &str, category: &str, sha256: &str) -> ManifestModEntry {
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
            sha256: sha256.into(),
            download_policy: "auto_on_setup".into(),
            default_enabled: true,
            opt_in_mutator: false,
            category: category.into(),
            description: "Test mod".into(),
            external_url: None,
            guardrails: ModGuardrails::default(),
            verification_status: "verified_staged".into(),
            redistribution: None,
        }
    }

    #[test]
    fn sync_to_store_splits_official_and_private_defaults_without_overwriting_user_toggles() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();

        let payload = b"not-real-fbmod";
        let payload_sha = sha256_bytes(payload);
        let fixtures = [
            ("gw1-faster-loading", "GW1_fasterloadingtimes.fbmod", "qol"),
            ("global-matchmaking", "global-matchmaking.fbmod", "qol"),
            ("fresh-bloom", "FreshBloom.fbmod", "visuals"),
            ("gw1-privateplay-ai", "PrivatePlayGW1.fbmod", "gamemode"),
            (
                "gw2-abilities-in-gw1",
                "gw2-abilities-in-gw1.fbmod",
                "gameplay",
            ),
            (
                "unlock-all-achievements",
                "unlock-all-achievements.fbmod",
                "utility",
            ),
            (
                "pvz-gw1-graveyard-ops",
                "pvz-gw1-graveyard-ops.fbmod",
                "gamemode",
            ),
        ];
        for (_, fname, _) in fixtures {
            fs::write(paths.mods_core_dir.join(fname), payload).unwrap();
        }

        let manifest = ModsManifest {
            schema_version: 1,
            manifest_revision: "test".into(),
            assets_release_base_url: STANDING_MOD_ASSETS_BASE_URL.into(),
            tools: vec![],
            mods: fixtures
                .iter()
                .map(|(id, fname, cat)| stub_mod(id, fname, cat, &payload_sha))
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

    #[test]
    fn sync_to_store_detects_missing_matching_and_outdated_sha256_and_migrates_legacy_names() {
        let tmp = tempdir().unwrap();
        let paths = PortablePaths::from_root(tmp.path().join("app"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();

        let fresh_bytes = b"current-mod-bytes";
        let fresh_sha = sha256_bytes(fresh_bytes);
        let stale_bytes = b"older-mod-bytes";

        // 1. Up-to-date mod migrated from legacy versioned filename
        fs::write(
            paths.mods_core_dir.join("gw2-abilities-in-gw1-v3.fbmod"),
            fresh_bytes,
        )
        .unwrap();
        // 2. Outdated local mod (SHA mismatch)
        fs::write(paths.mods_core_dir.join("FreshBloom.fbmod"), stale_bytes).unwrap();
        // 3. Missing mod (not written to disk)

        let manifest = ModsManifest {
            schema_version: 1,
            manifest_revision: "2026.12.08.2".into(),
            assets_release_base_url: STANDING_MOD_ASSETS_BASE_URL.into(),
            tools: vec![],
            mods: vec![
                stub_mod(
                    "gw2-abilities-in-gw1",
                    "gw2-abilities-in-gw1.fbmod",
                    "gameplay",
                    &fresh_sha,
                ),
                stub_mod("fresh-bloom", "FreshBloom.fbmod", "visuals", &fresh_sha),
                stub_mod(
                    "gw1-faster-loading",
                    "GW1_fasterloadingtimes.fbmod",
                    "qol",
                    &fresh_sha,
                ),
            ],
        };

        manifest.sync_to_store(&paths, &store).unwrap();

        // Legacy file was migrated to static filename
        assert!(paths
            .mods_core_dir
            .join("gw2-abilities-in-gw1.fbmod")
            .is_file());
        assert!(!paths
            .mods_core_dir
            .join("gw2-abilities-in-gw1-v3.fbmod")
            .exists());

        let mods = store.list_mods().unwrap();
        let gw2 = mods
            .iter()
            .find(|m| m.id == "gw2-abilities-in-gw1")
            .unwrap();
        assert!(gw2.installed);
        assert!(!gw2.update_available);

        let bloom = mods.iter().find(|m| m.id == "fresh-bloom").unwrap();
        assert!(bloom.installed);
        assert!(bloom.update_available);

        let fast = mods.iter().find(|m| m.id == "gw1-faster-loading").unwrap();
        assert!(!fast.installed);
        assert!(!fast.update_available);

        // Fresh install still seeded canonical defaults even for not-yet-downloaded mods
        let official = store.get_profile(OFFICIAL_PROFILE_ID).unwrap();
        assert!(official
            .mods
            .iter()
            .any(|m| m.mod_id == "gw1-faster-loading" && m.enabled));
    }

    #[test]
    fn validate_remote_rejects_unpinned_urls_or_bad_filenames() {
        let valid_sha = sha256_bytes(b"ok");
        let mut manifest = ModsManifest {
            schema_version: 1,
            manifest_revision: "2026.12.08.2".into(),
            assets_release_base_url: STANDING_MOD_ASSETS_BASE_URL.into(),
            tools: vec![],
            mods: vec![stub_mod(
                "fresh-bloom",
                "FreshBloom.fbmod",
                "visuals",
                &valid_sha,
            )],
        };
        assert!(manifest.validate_remote().is_ok());

        manifest.assets_release_base_url = "https://evil.example/mod-assets".into();
        assert!(manifest.validate_remote().is_err());

        manifest.assets_release_base_url = STANDING_MOD_ASSETS_BASE_URL.into();
        manifest.mods[0].install_relpath = "../escape.fbmod".into();
        assert!(manifest.validate_remote().is_err());

        manifest.mods[0].install_relpath = "mods/core/FreshBloom.fbmod".into();
        manifest.mods[0].sha256 = "bundled".into();
        assert!(manifest.validate_remote().is_err());
    }

    #[test]
    fn checked_in_mods_manifest_validates_presets_and_conflicts() {
        let raw = include_str!("../../../mods-manifest.json");
        let manifest: ModsManifest = serde_json::from_str(raw).unwrap();
        manifest.validate_remote().unwrap();
        assert_eq!(manifest.mods.len(), 87);

        let by_id: std::collections::HashMap<&str, &ManifestModEntry> =
            manifest.mods.iter().map(|m| (m.id.as_str(), m)).collect();

        for (preset_name, defaults) in [
            ("official-safe", OFFICIAL_SAFE_DEFAULT_MODS),
            ("private", PRIVATE_MODE_DEFAULT_MODS),
        ] {
            let default_set: std::collections::HashSet<&str> = defaults.iter().copied().collect();
            for id in defaults {
                let entry = by_id
                    .get(id)
                    .unwrap_or_else(|| panic!("{preset_name} default '{id}' missing from manifest"));
                assert_eq!(
                    entry.download_policy, "auto_on_setup",
                    "{preset_name} default '{id}' must be auto_on_setup"
                );
                assert!(
                    entry.default_enabled,
                    "{preset_name} default '{id}' must mark default_enabled = true"
                );
                for conflict_id in &entry.guardrails.conflicts_with {
                    assert!(
                        !default_set.contains(conflict_id.as_str()),
                        "{preset_name} default '{id}' conflicts with '{conflict_id}'"
                    );
                }
            }
        }
    }
}
