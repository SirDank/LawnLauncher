// LawnLauncher — Portable GW1 Mod Manager & Launch Hub
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::models::{
    AccentPreference, LaunchMode, ModeProfileBindings, ServerRole, ThemePreference,
};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfflineAiSettings {
    pub preset_id: String,
    pub level_path: String,
    pub layer_inclusion: String,
    pub enable_cinematic_tools: bool,
}

impl Default for OfflineAiSettings {
    fn default() -> Self {
        Self {
            preset_id: "ops-garden-center".to_string(),
            level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet"
                .to_string(),
            layer_inclusion: "GameMode=Coop0".to_string(),
            enable_cinematic_tools: false,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_server_preset_id() -> String {
    "ops-garden-center".to_string()
}

fn default_server_level_path() -> String {
    "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet".to_string()
}

fn default_server_layer_inclusion() -> String {
    "GameMode=Coop0".to_string()
}

fn default_max_players() -> u8 {
    24
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivateServerSettings {
    pub role: ServerRole,
    pub target_ip: String,
    pub port: u16,
    pub player_name: String,
    pub server_password: String,
    #[serde(default = "default_true")]
    pub enable_map_loader: bool,
    pub enable_cinematic_tools: bool,
    #[serde(default = "default_server_preset_id")]
    pub server_preset_id: String,
    #[serde(default = "default_server_level_path")]
    pub server_level_path: String,
    #[serde(default = "default_server_layer_inclusion")]
    pub server_layer_inclusion: String,
    #[serde(default = "default_true")]
    pub server_console: bool,
    #[serde(default = "default_max_players")]
    pub max_players: u8,
    /// When enabled on GardenGate, stage `GardenGate_GW1.dll` directly as `dinput8.dll`
    /// without the Rust chain-loader proxy (fixes MinHook recursion/AV on affected PCs).
    #[serde(default)]
    pub direct_proxy_mode: bool,
}

impl Default for PrivateServerSettings {
    fn default() -> Self {
        Self {
            role: ServerRole::Local,
            target_ip: "127.0.0.1".to_string(),
            port: 25200,
            player_name: "LawnPlayer".to_string(),
            server_password: String::new(),
            enable_map_loader: true,
            enable_cinematic_tools: false,
            server_preset_id: default_server_preset_id(),
            server_level_path: default_server_level_path(),
            server_layer_inclusion: default_server_layer_inclusion(),
            server_console: true,
            max_players: default_max_players(),
            direct_proxy_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub gw1_install_dir: Option<String>,
    pub active_mode: LaunchMode,
    pub official_ea_modded: bool,
    #[serde(default)]
    pub auto_restart_ea_service_uac: bool,
    #[serde(default)]
    pub mode_profiles: ModeProfileBindings,
    pub theme: ThemePreference,
    #[serde(default)]
    pub accent: AccentPreference,
    pub auto_fetch_core_assets: bool,
    pub offline_ai: OfflineAiSettings,
    pub gardengate: PrivateServerSettings,
    pub cypress: PrivateServerSettings,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            gw1_install_dir: None,
            active_mode: LaunchMode::OfflineAi,
            official_ea_modded: false,
            auto_restart_ea_service_uac: false,
            mode_profiles: ModeProfileBindings::default(),
            theme: ThemePreference::System,
            accent: AccentPreference::LawnGreen,
            auto_fetch_core_assets: true,
            offline_ai: OfflineAiSettings::default(),
            gardengate: PrivateServerSettings::default(),
            cypress: PrivateServerSettings {
                port: 25201,
                server_preset_id: "tv-garden-center".to_string(),
                server_layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day".to_string(),
                ..PrivateServerSettings::default()
            },
        }
    }
}

impl AppConfig {
    pub fn sanitize_in_place(&mut self) {
        for mode in [
            LaunchMode::OfficialEa,
            LaunchMode::OfflineAi,
            LaunchMode::Gardengate,
            LaunchMode::Cypress,
        ] {
            let valid = self
                .mode_profiles
                .map
                .get(&mode)
                .is_some_and(|pid| !pid.is_empty() && crate::paths::validate_profile_id(pid).is_ok());
            if !valid {
                self.mode_profiles
                    .map
                    .insert(mode, mode.locked_profile_id().to_string());
            }
        }
        self.gardengate.max_players = self.gardengate.max_players.clamp(2, 24);
        self.cypress.max_players = self.cypress.max_players.clamp(2, 24);
        if self.gardengate.port == 0 {
            self.gardengate.port = 25200;
        }
        if self.cypress.port == 0 {
            self.cypress.port = 25201;
        }
    }

    pub fn load_or_default(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Ok(Self::default());
        }
        let raw = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(_) => {
                let _ = fs::rename(path, path.with_extension("toml.corrupt"));
                return Ok(Self::default());
            }
        };
        let mut cfg: Self = match toml::from_str(&raw) {
            Ok(parsed) => parsed,
            Err(_) => {
                let _ = fs::rename(path, path.with_extension("toml.corrupt"));
                return Ok(Self::default());
            }
        };
        cfg.sanitize_in_place();
        Ok(cfg)
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        let mut clean = self.clone();
        clean.sanitize_in_place();
        let encoded = toml::to_string_pretty(&clean)?;
        crate::paths::write_bytes_atomic(path, encoded.as_bytes())?;
        Ok(())
    }

    pub fn profile_for_mode(&self, mode: LaunchMode) -> String {
        self.mode_profiles
            .map
            .get(&mode)
            .filter(|pid| !pid.is_empty() && crate::paths::validate_profile_id(pid).is_ok())
            .cloned()
            .unwrap_or_else(|| mode.locked_profile_id().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn roundtrips_config_atomically_with_locked_mode_profiles() {
        let dir = tempdir().unwrap();
        let cfg_path = dir.path().join("config.toml");
        let cfg = AppConfig {
            gw1_install_dir: Some(
                r"C:\Program Files\EA Games\Plants vs Zombies Garden Warfare".into(),
            ),
            accent: AccentPreference::System,
            ..Default::default()
        };
        assert!(cfg.gardengate.enable_map_loader);
        assert!(cfg.cypress.enable_map_loader);
        assert!(cfg.cypress.server_console);
        cfg.save_atomic(&cfg_path).unwrap();

        let loaded = AppConfig::load_or_default(&cfg_path).unwrap();
        assert_eq!(loaded.gw1_install_dir, cfg.gw1_install_dir);
        assert_eq!(loaded.accent, AccentPreference::System);
        assert_eq!(
            loaded.profile_for_mode(LaunchMode::OfficialEa),
            "official-safe"
        );
        assert_eq!(loaded.profile_for_mode(LaunchMode::OfflineAi), "private");
        assert_eq!(loaded.profile_for_mode(LaunchMode::Gardengate), "private");
        assert_eq!(loaded.profile_for_mode(LaunchMode::Cypress), "private");
        assert_eq!(loaded.gardengate.max_players, 24);
    }

    #[test]
    fn defaults_accent_and_server_fields_for_new_and_legacy_configs() {
        assert_eq!(AppConfig::default().accent, AccentPreference::LawnGreen);

        let dir = tempdir().unwrap();
        let cfg_path = dir.path().join("legacy.toml");
        let encoded = toml::to_string_pretty(&AppConfig::default()).unwrap();
        let legacy: String = encoded
            .lines()
            .filter(|line| {
                !line.starts_with("accent =")
                    && !line.starts_with("server_preset_id =")
                    && !line.starts_with("server_level_path =")
                    && !line.starts_with("server_layer_inclusion =")
                    && !line.starts_with("server_console =")
                    && !line.starts_with("max_players =")
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&cfg_path, legacy).unwrap();

        let loaded = AppConfig::load_or_default(&cfg_path).unwrap();
        assert_eq!(loaded.accent, AccentPreference::LawnGreen);
        assert!(loaded.gardengate.server_console);
        assert_eq!(loaded.gardengate.max_players, 24);
        assert_eq!(loaded.gardengate.server_preset_id, "ops-garden-center");
    }

    #[test]
    fn quarantines_corrupt_config_and_clamps_invalid_server_values() {
        let dir = tempdir().unwrap();
        let corrupt_path = dir.path().join("config.toml");
        fs::write(&corrupt_path, "not valid = = toml [[\n").unwrap();

        let recovered = AppConfig::load_or_default(&corrupt_path).unwrap();
        assert_eq!(recovered.active_mode, LaunchMode::OfflineAi);
        assert!(dir.path().join("config.toml.corrupt").is_file());

        let mut invalid = AppConfig::default();
        invalid.gardengate.max_players = 99;
        invalid.gardengate.port = 0;
        invalid.cypress.max_players = 1;
        invalid.cypress.port = 0;
        let sanitized_path = dir.path().join("sanitized.toml");
        invalid.save_atomic(&sanitized_path).unwrap();

        let reloaded = AppConfig::load_or_default(&sanitized_path).unwrap();
        assert_eq!(reloaded.gardengate.max_players, 24);
        assert_eq!(reloaded.gardengate.port, 25200);
        assert_eq!(reloaded.cypress.max_players, 2);
        assert_eq!(reloaded.cypress.port, 25201);
    }

    #[test]
    fn preserves_valid_custom_mode_profile_bindings_and_direct_proxy_mode() {
        let dir = tempdir().unwrap();
        let cfg_path = dir.path().join("custom.toml");
        let mut cfg = AppConfig::default();
        cfg.mode_profiles
            .map
            .insert(LaunchMode::Gardengate, "custom-night-ops-1a2b".into());
        cfg.mode_profiles
            .map
            .insert(LaunchMode::OfflineAi, "../bad".into());
        cfg.gardengate.direct_proxy_mode = true;
        cfg.save_atomic(&cfg_path).unwrap();

        let loaded = AppConfig::load_or_default(&cfg_path).unwrap();
        assert_eq!(
            loaded.profile_for_mode(LaunchMode::Gardengate),
            "custom-night-ops-1a2b"
        );
        assert_eq!(loaded.profile_for_mode(LaunchMode::OfflineAi), "private");
        assert!(loaded.gardengate.direct_proxy_mode);
        assert!(!loaded.cypress.direct_proxy_mode);
    }
}
