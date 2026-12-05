// LawnLauncher — Portable GW1 Mod Manager & Launch Hub
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::models::{LaunchMode, ModeProfileBindings, ServerRole, ThemePreference};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivateServerSettings {
    pub role: ServerRole,
    pub target_ip: String,
    pub port: u16,
    pub player_name: String,
    pub server_password: String,
    pub enable_map_loader: bool,
    pub enable_cinematic_tools: bool,
}

impl Default for PrivateServerSettings {
    fn default() -> Self {
        Self {
            role: ServerRole::Local,
            target_ip: "127.0.0.1".to_string(),
            port: 25200,
            player_name: "LawnPlayer".to_string(),
            server_password: String::new(),
            enable_map_loader: false,
            enable_cinematic_tools: false,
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
    pub mode_profiles: ModeProfileBindings,
    pub theme: ThemePreference,
    pub tray_memory_drop: bool,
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
            tray_memory_drop: true,
            auto_fetch_core_assets: true,
            offline_ai: OfflineAiSettings::default(),
            gardengate: PrivateServerSettings::default(),
            cypress: PrivateServerSettings {
                port: 25201,
                ..PrivateServerSettings::default()
            },
        }
    }
}

impl AppConfig {
    pub fn load_or_default(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)?;
        Ok(toml::from_str(&raw)?)
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let encoded = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("toml.tmp");
        fs::write(&tmp_path, encoded)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }

    pub fn profile_for_mode(&self, mode: LaunchMode) -> String {
        self.mode_profiles
            .map
            .get(&mode)
            .cloned()
            .unwrap_or_else(|| "official-safe".to_string())
    }

    pub fn bind_profile_for_mode(&mut self, mode: LaunchMode, profile_id: String) {
        self.mode_profiles.map.insert(mode, profile_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn roundtrips_config_atomically() {
        let dir = tempdir().unwrap();
        let cfg_path = dir.path().join("config.toml");
        let mut cfg = AppConfig {
            gw1_install_dir: Some(
                r"C:\Program Files\EA Games\Plants vs Zombies Garden Warfare".into(),
            ),
            ..Default::default()
        };
        cfg.bind_profile_for_mode(LaunchMode::Cypress, "custom-cypress".into());
        cfg.save_atomic(&cfg_path).unwrap();

        let loaded = AppConfig::load_or_default(&cfg_path).unwrap();
        assert_eq!(loaded.gw1_install_dir, cfg.gw1_install_dir);
        assert_eq!(
            loaded.profile_for_mode(LaunchMode::Cypress),
            "custom-cypress"
        );
    }
}
