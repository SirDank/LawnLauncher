// LawnLauncher — Portable GW1 Mod Manager & Launch Hub
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::{CoreError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchMode {
    OfficialEa,
    OfflineAi,
    Gardengate,
    Cypress,
}

impl LaunchMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OfficialEa => "official_ea",
            Self::OfflineAi => "offline_ai",
            Self::Gardengate => "gardengate",
            Self::Cypress => "cypress",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::OfficialEa => "Official EA",
            Self::OfflineAi => "Offline AI",
            Self::Gardengate => "GardenGate",
            Self::Cypress => "Cypress",
        }
    }

    pub fn locked_profile_id(&self) -> &'static str {
        match self {
            Self::OfficialEa => "official-safe",
            Self::OfflineAi | Self::Gardengate | Self::Cypress => "private",
        }
    }
}

pub const OFFICIAL_PROFILE_ID: &str = "official-safe";
pub const PRIVATE_PROFILE_ID: &str = "private";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccentPreference {
    #[default]
    LawnGreen,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerRole {
    Local,
    Host,
    DirectIp,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModGuardrails {
    #[serde(default)]
    pub warn_in_modes: Vec<LaunchMode>,
    #[serde(default)]
    pub conflicts_with: Vec<String>,
    #[serde(default)]
    pub requires_tools: Vec<String>,
    pub warning_message: Option<String>,
    #[serde(default)]
    pub runtime_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    pub tier: String,
    pub category: String,
    pub format: String,
    pub fbmod_version: Option<u32>,
    pub source_relpath: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub download_policy: String,
    pub installed: bool,
    #[serde(default)]
    pub update_available: bool,
    pub local_import: bool,
    pub opt_in_mutator: bool,
    pub description: String,
    #[serde(default)]
    pub external_url: Option<String>,
    pub guardrails: ModGuardrails,
    #[serde(default)]
    pub touched_assets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileModEntry {
    pub mod_id: String,
    pub enabled: bool,
    pub load_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub mods: Vec<ProfileModEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LkgSnapshot {
    pub id: String,
    pub profile_id: String,
    pub mode: LaunchMode,
    pub captured_at: String,
    pub session_duration_secs: u64,
    pub enabled_mod_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardrailSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardrailFinding {
    pub code: String,
    pub severity: GuardrailSeverity,
    pub title: String,
    pub message: String,
    pub affected_mod_ids: Vec<String>,
    pub suggested_disable_ids: Vec<String>,
}

/// Computes Frosty compile load-order priority (lower loads earlier; later mods override earlier
/// ones on shared assets):
/// `QoL / Network (0)` -> `Gamemode / Gameplay (1)` -> `Local Imports (2)` ->
/// `Visuals, UI & Audio Overhauls (3)` -> `Opt-in Mutators / Utilities (4)` -> `Diagnostics Last (5)`.
pub fn recommended_mod_load_rank(mod_record: &ModRecord) -> (u8, u8, String, String) {
    let cat = mod_record.category.to_ascii_lowercase();
    let layer = if cat == "diagnostic" || mod_record.id == "did-my-mods-load" {
        5
    } else if mod_record.opt_in_mutator || cat == "utility" {
        4
    } else if cat == "visuals" || cat == "audio" {
        3
    } else if mod_record.local_import || mod_record.tier == "local" || cat == "local" {
        2
    } else if cat == "gamemode" || cat == "gameplay" {
        1
    } else {
        0
    };

    let sub_rank = match mod_record.id.as_str() {
        "gw1-faster-loading" => 0,
        "global-matchmaking" => 1,
        "gw1-text-polish-patch" => 2,
        "gw1-privateplay-ai" => 0,
        "performance-lighting" => 1,
        "pvz-gw1-night-maps" => 2,
        "fresh-bloom" => 3,
        "ui-remastered" => 4,
        _ if cat == "audio" => 11,
        _ => 10,
    };

    (
        layer,
        sub_rank,
        mod_record.name.to_ascii_lowercase(),
        mod_record.id.clone(),
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolStatusRecord {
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
    pub installed: bool,
}

pub const LAUNCH_MANIFEST_FILENAME: &str = "launch_manifest.json";
pub const PROXY_STATUS_FILENAME: &str = "proxy_status.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerBackendKind {
    Gardengate,
    Cypress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadTiming {
    Immediate,
    DelayedMs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerBackendSpec {
    pub kind: ServerBackendKind,
    pub dll_path: String,
    pub expected_sha256: String,
    pub role: String,
    pub target_ip: String,
    pub port: u16,
    pub config_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionDllSpec {
    pub id: String,
    pub dll_path: String,
    pub expected_sha256: String,
    pub load_timing: LoadTiming,
    pub delay_ms: u64,
    pub required: bool,
}

/// Core schema definition of `launch_manifest.json` shared with `gw1-dinput8-proxy`.
/// Verified for exact JSON wire-format parity via unit tests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchManifest {
    pub schema_version: u32,
    pub session_id: String,
    pub mode: String,
    pub log_path: String,
    pub server_backend: Option<ServerBackendSpec>,
    #[serde(default)]
    pub companions: Vec<CompanionDllSpec>,
}

impl LaunchManifest {
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != 1 {
            return Err(CoreError::InvalidManifest(format!(
                "unsupported launch manifest schema version {}",
                self.schema_version
            )));
        }
        if self.mode.eq_ignore_ascii_case("official_ea") {
            return Err(CoreError::InvalidManifest(
                "proxy chain-loading is forbidden in official_ea mode".into(),
            ));
        }

        // Enforce strict GardenGate XOR Cypress mutual exclusion across backend and companions
        let mut has_gardengate = matches!(
            self.server_backend.as_ref().map(|b| b.kind),
            Some(ServerBackendKind::Gardengate)
        );
        let mut has_cypress = matches!(
            self.server_backend.as_ref().map(|b| b.kind),
            Some(ServerBackendKind::Cypress)
        );

        for companion in &self.companions {
            let lower_id = companion.id.to_ascii_lowercase();
            let lower_path = companion.dll_path.to_ascii_lowercase();
            if lower_id.contains("gardengate") || lower_path.contains("gardengate") {
                has_gardengate = true;
            }
            if lower_id.contains("cypress") || lower_path.contains("cypress") {
                has_cypress = true;
            }
        }

        if has_gardengate && has_cypress {
            return Err(CoreError::InvalidManifest(
                "GardenGate and Cypress cannot be loaded in the same GW1 session".into(),
            ));
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyDllFailure {
    pub id: String,
    pub dll_path: String,
    pub reason: String,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyStatusReport {
    pub session_id: String,
    pub mode: String,
    pub ok: bool,
    #[serde(default)]
    pub failures: Vec<ProxyDllFailure>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModeProfileBindings {
    pub map: BTreeMap<LaunchMode, String>,
}

impl Default for ModeProfileBindings {
    fn default() -> Self {
        let mut map = BTreeMap::new();
        map.insert(LaunchMode::OfficialEa, OFFICIAL_PROFILE_ID.to_string());
        map.insert(LaunchMode::OfflineAi, PRIVATE_PROFILE_ID.to_string());
        map.insert(LaunchMode::Gardengate, PRIVATE_PROFILE_ID.to_string());
        map.insert(LaunchMode::Cypress, PRIVATE_PROFILE_ID.to_string());
        Self { map }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy_manifest;

    #[test]
    fn launch_manifest_schema_parity_between_core_and_proxy() {
        let proxy_launch_name = proxy_manifest::LAUNCH_MANIFEST_FILENAME;
        let proxy_status_name = proxy_manifest::PROXY_STATUS_FILENAME;
        assert_eq!(LAUNCH_MANIFEST_FILENAME, proxy_launch_name);
        assert_eq!(PROXY_STATUS_FILENAME, proxy_status_name);

        let proxy_doc = proxy_manifest::LaunchManifest {
            schema_version: 1,
            session_id: "parity-001".into(),
            mode: "gardengate".into(),
            log_path: "data/logs/dinput8-proxy.log".into(),
            server_backend: Some(proxy_manifest::ServerBackendSpec {
                kind: proxy_manifest::ServerBackendKind::Gardengate,
                dll_path: "tools/GardenGate_GW1.dll".into(),
                expected_sha256: "a".repeat(64),
                role: "direct_ip".into(),
                target_ip: "127.0.0.1".into(),
                port: 25200,
                config_path: None,
            }),
            companions: vec![proxy_manifest::CompanionDllSpec {
                id: "pvz-gw-map-loader".into(),
                dll_path: "tools/PvZ-GW-Map-Loader.dll".into(),
                expected_sha256: "b".repeat(64),
                load_timing: proxy_manifest::LoadTiming::DelayedMs,
                delay_ms: 2500,
                required: true,
            }],
        };

        let core_manifest = LaunchManifest {
            schema_version: 1,
            session_id: "parity-001".into(),
            mode: "gardengate".into(),
            log_path: "data/logs/dinput8-proxy.log".into(),
            server_backend: Some(ServerBackendSpec {
                kind: ServerBackendKind::Gardengate,
                dll_path: "tools/GardenGate_GW1.dll".into(),
                expected_sha256: "a".repeat(64),
                role: "direct_ip".into(),
                target_ip: "127.0.0.1".into(),
                port: 25200,
                config_path: None,
            }),
            companions: vec![CompanionDllSpec {
                id: "pvz-gw-map-loader".into(),
                dll_path: "tools/PvZ-GW-Map-Loader.dll".into(),
                expected_sha256: "b".repeat(64),
                load_timing: LoadTiming::DelayedMs,
                delay_ms: 2500,
                required: true,
            }],
        };

        let proxy_val = serde_json::to_value(&proxy_doc).unwrap();
        let core_val = serde_json::to_value(&core_manifest).unwrap();
        assert_eq!(proxy_val, core_val);
        assert!(core_manifest.validate().is_ok());

        let proxy_report = proxy_manifest::ProxyStatusReport {
            session_id: "parity-001".into(),
            mode: "gardengate".into(),
            ok: false,
            failures: vec![proxy_manifest::ProxyDllFailure {
                id: "pvz-gw-map-loader".into(),
                dll_path: "tools/PvZ-GW-Map-Loader.dll".into(),
                reason: "sha256_mismatch".into(),
                required: true,
            }],
        };
        let core_report: ProxyStatusReport =
            serde_json::from_value(serde_json::to_value(&proxy_report).unwrap()).unwrap();
        assert_eq!(core_report.session_id, "parity-001");
        assert!(!core_report.ok);
        assert_eq!(core_report.failures.len(), 1);
    }
}
