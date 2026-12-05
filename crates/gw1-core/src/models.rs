// LawnLauncher — Portable GW1 Mod Manager & Launch Hub
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    System,
    Light,
    Dark,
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
    pub local_import: bool,
    pub opt_in_mutator: bool,
    pub description: String,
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
        map.insert(LaunchMode::OfficialEa, "official-safe".to_string());
        map.insert(LaunchMode::OfflineAi, "offline-ai".to_string());
        map.insert(LaunchMode::Gardengate, "gardengate-coop".to_string());
        map.insert(LaunchMode::Cypress, "cypress-host".to_string());
        Self { map }
    }
}
