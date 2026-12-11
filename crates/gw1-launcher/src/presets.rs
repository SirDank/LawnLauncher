// LawnLauncher — Verified Offline AI Map/Mode Presets & GardenGate/Cypress Config Helpers
// Copyright (C) 2026 SirDank and LawnLauncher contributors
//
// Upstream Verification Ledger (V-04 .. V-07):
// - V-04 (`nocss42/GardenGate`, GPL-3.0): Client uses `-name <player>` + `-Client.ServerIp <ip>:<port>`
//        (including `127.0.0.1:<port>` on Local Join so client connects to localhost instead of EA);
//        Listen Host uses `-server`, `-listen 0.0.0.0:<port>`, `-Network.ServerPort <port>`,
//        `-level <path>`, `-Game.DefaultLayerInclusion <inclusion>`, optional `-Server.ServerPassword`.
// - V-05 (`PvZ-Cypress/Cypress` + `PvZ-Cypress/Launcher`, GPL-3.0): Client requires `-playerName <player>`
//        (never `-name`), `-Client.ServerIp <ip>:<port>`, `-console`, `-allowMultipleInstances`,
//        optional `-password`; Host uses `-server`, `-level`, `-listen`, `-inclusion`, peer-backend
//        flags, and `GW_LAUNCH_ARGS` / `CYPRESS_HIDE_LAUNCHER_UI=1` / `CYPRESS_{CLIENT,SERVER}_PORT`.
//        Direct launch env `ContentId=1011216` + daily `EARtPLaunchCode` verified against
//        `MessageHandler.Core.cs`.
// - V-06 (`natv1337/PvZ-GW-Map-Loader`): GW1 Frostbite level paths start with `_pvz/Levels/...`
//        with `GameMode=Coop0`/`Coop1`/`RushLarge0` inclusion layers; INSERT opens in-game UI
//        after entering Garden Ops first.
// - V-07 (Third-party DLL & Frosty SDK binaries): Bundled tool DLLs in `sidecars/tools/` carry
//        verified SHA-256 digests in `mods-manifest.json` for `dinput8.dll` proxy verification.
// SPDX-License-Identifier: GPL-3.0-only

use gw1_core::config::PrivateServerSettings;
use gw1_core::models::{LaunchMode, ServerRole};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// EA Origin / EA App ContentId for Plants vs. Zombies: Garden Warfare (PC Retail).
pub const GW1_EA_CONTENT_ID: &str = "1011216";

/// Default verified GW1 level path (Garden Center — Garden Ops).
pub const DEFAULT_GW1_LEVEL_PATH: &str =
    "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet";

/// Default verified GW1 layer inclusion (Garden Ops variant 0).
pub const DEFAULT_GW1_LAYER_INCLUSION: &str = "GameMode=Coop0";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfflineMapPreset {
    pub id: String,
    pub label: String,
    pub mode_group: String,
    pub level_path: String,
    pub layer_inclusion: String,
    pub notes: String,
}

/// Verified GW1 Frostbite level & inclusion presets cross-checked against both
/// `nocss42/GardenGate` (`Docs/GW1_LIST.md`) and `PvZ-Cypress/Cypress` (`Docs/GW1/LEVEL_INFO.md`).
/// All real GW1 map paths begin with `_pvz/Levels/...` and use `0`/`1` GameMode variant suffixes.
pub fn verified_offline_presets() -> Vec<OfflineMapPreset> {
    vec![
        OfflineMapPreset {
            id: "ops-garden-center".into(),
            label: "Garden Center — Garden Ops (Recommended Default)".into(),
            mode_group: "Garden Ops".into(),
            level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet".into(),
            layer_inclusion: "GameMode=Coop0".into(),
            notes: "Verified GW1 Garden Ops entry point (press INSERT in-game for Map Loader; enter Garden Ops first before switching to Team Vanquish, Suburbination, or Gardens & Graveyards).".into(),
        },
        OfflineMapPreset {
            id: "ops-chomp-town".into(),
            label: "Chomp Town — Garden Ops".into(),
            mode_group: "Garden Ops".into(),
            level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet".into(),
            layer_inclusion: "GameMode=Coop1".into(),
            notes: "Downtown Garden Ops variant (Coop1 on Level_COOP_Mainstreet).".into(),
        },
        OfflineMapPreset {
            id: "ops-sharkbite-shores".into(),
            label: "Sharkbite Shores — Garden Ops".into(),
            mode_group: "Garden Ops".into(),
            level_path: "_pvz/Levels/Coastal/Level_COOP_Coastal/Level_COOP_Coastal".into(),
            layer_inclusion: "GameMode=Coop0".into(),
            notes: "Coastal Garden Ops arena (Coop0 on Level_COOP_Coastal).".into(),
        },
        OfflineMapPreset {
            id: "ops-port-scallywag".into(),
            label: "Port Scallywag — Garden Ops".into(),
            mode_group: "Garden Ops".into(),
            level_path: "_pvz/Levels/Coastal/Level_COOP_Coastal/Level_COOP_Coastal".into(),
            layer_inclusion: "GameMode=Coop1".into(),
            notes: "Harbor Garden Ops arena (Coop1 on Level_COOP_Coastal).".into(),
        },
        OfflineMapPreset {
            id: "ops-suburban-flats".into(),
            label: "Suburban Flats — Garden Ops".into(),
            mode_group: "Garden Ops".into(),
            level_path: "_pvz/Levels/COOP_Suburbia/Level_COOP_Suburbia/Level_COOP_Suburbia".into(),
            layer_inclusion: "GameMode=Coop0".into(),
            notes: "Classic suburban Garden Ops arena (Coop0 on Level_COOP_Suburbia).".into(),
        },
        OfflineMapPreset {
            id: "ops-zomboss-estate".into(),
            label: "Zomboss Estate — Garden Ops".into(),
            mode_group: "Garden Ops".into(),
            level_path: "_pvz/Levels/COOP_Suburbia/Level_COOP_Suburbia/Level_COOP_Suburbia".into(),
            layer_inclusion: "GameMode=Coop1".into(),
            notes: "Mansion courtyard Garden Ops arena (Coop1 on Level_COOP_Suburbia).".into(),
        },
        OfflineMapPreset {
            id: "ops-jewel-junction".into(),
            label: "Jewel Junction — Garden Ops (Day)".into(),
            mode_group: "Garden Ops".into(),
            level_path: "_pvz/Levels/Desert/Level_COOP_Desert/Level_COOP_Desert".into(),
            layer_inclusion: "GameMode=Coop0;TOD=Day".into(),
            notes: "Desert canyon rail yard (switch TOD=Day to TOD=Night for Night variant).".into(),
        },
        OfflineMapPreset {
            id: "ops-crash-course".into(),
            label: "Crash Course — Garden Ops (Day)".into(),
            mode_group: "Garden Ops".into(),
            level_path: "_pvz/Levels/Desert/Level_COOP_Palms/Level_COOP_Palms".into(),
            layer_inclusion: "GameMode=Coop0;TOD=Day".into(),
            notes: "Golf course Garden Ops arena (switch TOD=Day to TOD=Night for Night variant).".into(),
        },
    ]
}

/// Full GW1 server map & game-mode preset catalog for GardenGate Listen Host and Cypress
/// Dedicated Server (includes Garden Ops, Team Vanquish, Suburbination, and Gardens & Graveyards).
pub fn verified_server_map_presets() -> Vec<OfflineMapPreset> {
    let mut presets = verified_offline_presets();
    presets.extend([
        OfflineMapPreset {
            id: "tv-garden-center".into(),
            label: "Garden Center — Team Vanquish (Day)".into(),
            mode_group: "Team Vanquish".into(),
            level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet".into(),
            layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day".into(),
            notes:
                "Team Vanquish on Garden Center (AI bots active when PrivatePlayGW1 is enabled)."
                    .into(),
        },
        OfflineMapPreset {
            id: "tv-sharkbite-shores".into(),
            label: "Sharkbite Shores — Team Vanquish (Day)".into(),
            mode_group: "Team Vanquish".into(),
            level_path: "_pvz/Levels/Coastal/Level_COOP_Coastal/Level_COOP_Coastal".into(),
            layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day".into(),
            notes: "Coastal Team Vanquish arena (TeamDeathMatch0 on Level_COOP_Coastal).".into(),
        },
        OfflineMapPreset {
            id: "tv-suburban-flats".into(),
            label: "Suburban Flats — Team Vanquish (Day)".into(),
            mode_group: "Team Vanquish".into(),
            level_path: "_pvz/Levels/COOP_Suburbia/Level_COOP_Suburbia/Level_COOP_Suburbia".into(),
            layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day".into(),
            notes: "Suburban Team Vanquish arena (TeamDeathMatch0 on Level_COOP_Suburbia).".into(),
        },
        OfflineMapPreset {
            id: "tv-jewel-junction".into(),
            label: "Jewel Junction — Team Vanquish (Day)".into(),
            mode_group: "Team Vanquish".into(),
            level_path: "_pvz/Levels/Desert/Level_COOP_Desert/Level_COOP_Desert".into(),
            layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day".into(),
            notes: "Desert rail yard Team Vanquish arena (TeamDeathMatch0 on Level_COOP_Desert)."
                .into(),
        },
        OfflineMapPreset {
            id: "sub-garden-center".into(),
            label: "Garden Center — Suburbination (Day)".into(),
            mode_group: "Suburbination".into(),
            level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet".into(),
            layer_inclusion: "GameMode=Domination0;TOD=Day".into(),
            notes: "3-point Suburbination control match on Garden Center.".into(),
        },
        OfflineMapPreset {
            id: "sub-crash-course".into(),
            label: "Crash Course — Suburbination (Day)".into(),
            mode_group: "Suburbination".into(),
            level_path: "_pvz/Levels/Desert/Level_COOP_Palms/Level_COOP_Palms".into(),
            layer_inclusion: "GameMode=Domination0;TOD=Day".into(),
            notes: "3-point Suburbination control match on Crash Course.".into(),
        },
        OfflineMapPreset {
            id: "gng-main-street".into(),
            label: "Main Street — Gardens & Graveyards".into(),
            mode_group: "Gardens & Graveyards".into(),
            level_path: "_pvz/Levels/Sandbox/Level_Suburbia2/Level_Suburbia2".into(),
            layer_inclusion: "GameMode=RushLarge0;TOD=Day".into(),
            notes: "Full Gardens & Graveyards objective chain on Main Street.".into(),
        },
        OfflineMapPreset {
            id: "gng-driftwood-shores".into(),
            label: "Driftwood Shores — Gardens & Graveyards".into(),
            mode_group: "Gardens & Graveyards".into(),
            level_path: "_pvz/Levels/Coastal/Rush_Coastal_001/Rush_Coastal_001".into(),
            layer_inclusion: "GameMode=RushLarge0;TOD=Day".into(),
            notes: "Island lighthouse Gardens & Graveyards objective chain.".into(),
        },
        OfflineMapPreset {
            id: "gng-wallnut-hills".into(),
            label: "Wall-nut Hills — Gardens & Graveyards".into(),
            mode_group: "Gardens & Graveyards".into(),
            level_path: "_pvz/Levels/Sandbox/Level_SuburbiaC/Level_SuburbiaC".into(),
            layer_inclusion: "GameMode=RushLarge0;TOD=Day".into(),
            notes: "Classic Wall-nut Hills mansion finale objective chain.".into(),
        },
        OfflineMapPreset {
            id: "gng-cactus-canyon".into(),
            label: "Cactus Canyon — Gardens & Graveyards".into(),
            mode_group: "Gardens & Graveyards".into(),
            level_path: "_pvz/Levels/Desert/Rush_Desert_001/Rush_Desert_001".into(),
            layer_inclusion: "GameMode=RushLarge0;TOD=Day".into(),
            notes: "Canyon golf-bomb finale objective chain.".into(),
        },
    ]);
    presets
}

/// Computes EA's daily `EARtPLaunchCode` for direct GW1 launches without EA App.
/// Formula verified against `PvZ-Cypress/Launcher` (`MessageHandler.Core.cs`).
pub fn compute_ea_rtp_launch_code(year: u32, month: u32, day: u32) -> String {
    let num =
        (year.wrapping_mul(104_729)) ^ (month.wrapping_mul(224_737)) ^ (day.wrapping_mul(350_377));
    let code = num ^ (num.rotate_left(16));
    code.to_string()
}

/// Computes `EARtPLaunchCode` for the current UTC date.
pub fn current_ea_rtp_launch_code() -> String {
    let now = OffsetDateTime::now_utc();
    compute_ea_rtp_launch_code(
        now.year() as u32,
        u8::from(now.month()) as u32,
        now.day() as u32,
    )
}

/// Builds verified Frostbite CLI args for Offline AI launches.
pub fn build_offline_ai_args(
    level_path: &str,
    layer_inclusion: &str,
    moddata_relpath: Option<&str>,
) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(dp) = moddata_relpath {
        args.push("-dataPath".to_string());
        args.push(dp.to_string());
    }
    let level = if level_path.trim().is_empty() {
        DEFAULT_GW1_LEVEL_PATH
    } else {
        level_path
    };
    let inclusion = if layer_inclusion.trim().is_empty() {
        DEFAULT_GW1_LAYER_INCLUSION
    } else {
        layer_inclusion
    };
    args.push("-level".to_string());
    args.push(sanitize_frostbite_token(level));
    args.push("-Game.DefaultLayerInclusion".to_string());
    args.push(sanitize_frostbite_token(inclusion));
    args
}

/// Builds verified upstream CLI arguments for GardenGate or Cypress local, host, or direct-IP launch.
///
/// Key upstream differences enforced here:
/// - **Cypress** client requires `-playerName <name>` (passing `-name` crashes Cypress's assertion)
///   and `-Client.ServerIp <ip>:<port>`, `-console`, `-allowMultipleInstances`, plus `-password`.
/// - **Cypress** host passes `-server -level <level> -listen <bind_ip> -inclusion <inclusion>`
///   plus peer-backend/dedicated server flags and optional `-Server.ServerPassword`.
/// - **GardenGate** client uses `-name <name>` and `-Client.ServerIp <ip>:<port>` (using
///   `127.0.0.1:<port>` on Local Join so it targets localhost rather than EA servers).
/// - **GardenGate** listen host passes `-server -listen 0.0.0.0:<port> -Network.ServerPort <port>
///   -level <level> -Game.DefaultLayerInclusion <inclusion>`.
pub fn build_private_server_args(
    mode: LaunchMode,
    settings: &PrivateServerSettings,
    moddata_relpath: Option<&str>,
    host_level: &str,
    host_inclusion: &str,
) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(dp) = moddata_relpath {
        args.push("-dataPath".to_string());
        args.push(dp.to_string());
    }

    let clean_name = if settings.player_name.trim().is_empty() {
        "LawnPlayer".to_string()
    } else {
        sanitize_frostbite_token(&settings.player_name)
    };
    let clean_ip = if settings.target_ip.trim().is_empty() {
        "127.0.0.1".to_string()
    } else {
        sanitize_frostbite_token(&settings.target_ip)
    };
    let clean_level = if host_level.trim().is_empty() {
        DEFAULT_GW1_LEVEL_PATH.to_string()
    } else {
        sanitize_frostbite_token(host_level)
    };
    let clean_inclusion = if host_inclusion.trim().is_empty() {
        DEFAULT_GW1_LAYER_INCLUSION.to_string()
    } else {
        sanitize_frostbite_token(host_inclusion)
    };
    let clean_password = sanitize_frostbite_token(&settings.server_password);

    match mode {
        LaunchMode::Cypress => match settings.role {
            ServerRole::Host => {
                let bind_ip = if clean_ip == "127.0.0.1" {
                    "0.0.0.0"
                } else {
                    clean_ip.as_str()
                };
                args.extend([
                    "-server".to_string(),
                    "-level".to_string(),
                    clean_level,
                    "-listen".to_string(),
                    bind_ip.to_string(),
                    "-inclusion".to_string(),
                    clean_inclusion,
                    "-allowMultipleInstances".to_string(),
                    "-Network.ServerAddress".to_string(),
                    bind_ip.to_string(),
                    "-Online.ClientIsPresenceEnabled".to_string(),
                    "false".to_string(),
                    "-Online.ServerIsPresenceEnabled".to_string(),
                    "false".to_string(),
                    "-Online.Backend".to_string(),
                    "Backend_Peer".to_string(),
                    "-Online.PeerBackend".to_string(),
                    "Backend_Peer".to_string(),
                    "-Server.IsRanked".to_string(),
                    "false".to_string(),
                    "-Game.Platform".to_string(),
                    "GamePlatform_Win32".to_string(),
                    "-SyncedBFSettings.AllUnlocksUnlocked".to_string(),
                    "true".to_string(),
                    "-PingSite".to_string(),
                    "ams".to_string(),
                    "-name".to_string(),
                    "PVZGW Dedicated Server".to_string(),
                ]);
                let max_clients = settings.max_players.clamp(2, 24);
                args.extend([
                    "-Network.MaxClientCount".to_string(),
                    max_clients.to_string(),
                ]);
                if settings.server_console {
                    args.push("-console".to_string());
                }
                if !clean_password.is_empty() {
                    args.push("-Server.ServerPassword".to_string());
                    args.push(clean_password);
                }
            }
            ServerRole::Local | ServerRole::DirectIp => {
                let host_ip = if settings.role == ServerRole::Local {
                    "127.0.0.1"
                } else {
                    clean_ip.as_str()
                };
                args.extend([
                    "-playerName".to_string(),
                    clean_name,
                    "-console".to_string(),
                    "-Client.ServerIp".to_string(),
                    format_host_port(host_ip, settings.port),
                    "-allowMultipleInstances".to_string(),
                    "-RenderDevice.IntelMinDriverVersion".to_string(),
                    "0.0".to_string(),
                    "-GameTime.MaxSimFps".to_string(),
                    "-1".to_string(),
                ]);
                if !clean_password.is_empty() {
                    args.push("-password".to_string());
                    args.push(clean_password);
                }
            }
        },
        LaunchMode::Gardengate => match settings.role {
            ServerRole::Host => {
                let max_clients = settings.max_players.clamp(2, 24);
                args.extend([
                    "-server".to_string(),
                    "-listen".to_string(),
                    format!("0.0.0.0:{}", settings.port),
                    "-Network.ServerPort".to_string(),
                    settings.port.to_string(),
                    "-Network.MaxClientCount".to_string(),
                    max_clients.to_string(),
                    "-level".to_string(),
                    clean_level,
                    "-Game.DefaultLayerInclusion".to_string(),
                    clean_inclusion,
                ]);
                if !clean_password.is_empty() {
                    args.push("-Server.ServerPassword".to_string());
                    args.push(clean_password);
                }
            }
            ServerRole::Local => {
                args.extend([
                    "-name".to_string(),
                    clean_name,
                    "-Client.ServerIp".to_string(),
                    format_host_port("127.0.0.1", settings.port),
                ]);
                if !clean_password.is_empty() {
                    args.push("-Server.ServerPassword".to_string());
                    args.push(clean_password);
                }
            }
            ServerRole::DirectIp => {
                args.extend([
                    "-name".to_string(),
                    clean_name,
                    "-Client.ServerIp".to_string(),
                    format_host_port(&clean_ip, settings.port),
                ]);
                if !clean_password.is_empty() {
                    args.push("-Server.ServerPassword".to_string());
                    args.push(clean_password);
                }
            }
        },
        LaunchMode::OfficialEa | LaunchMode::OfflineAi => {}
    }

    args
}

/// Builds process-local environment variables required by direct GW1, GardenGate, and Cypress launches.
pub fn build_direct_launch_env(
    mode: LaunchMode,
    settings: Option<&PrivateServerSettings>,
    args: &[String],
) -> Vec<(String, String)> {
    let mut envs = vec![
        ("ContentId".to_string(), GW1_EA_CONTENT_ID.to_string()),
        ("EARtPLaunchCode".to_string(), current_ea_rtp_launch_code()),
    ];

    if mode == LaunchMode::Cypress {
        if let Some(srv) = settings {
            let joined = args
                .iter()
                .map(|a| {
                    if a.contains(' ') {
                        format!("\"{a}\"")
                    } else {
                        a.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            envs.push(("GW_LAUNCH_ARGS".to_string(), joined));
            envs.push(("CYPRESS_HIDE_LAUNCHER_UI".to_string(), "1".to_string()));
            if srv.role == ServerRole::Host {
                envs.push(("CYPRESS_SERVER_PORT".to_string(), srv.port.to_string()));
                envs.push(("CYPRESS_EMBEDDED".to_string(), "1".to_string()));
            } else {
                envs.push((
                    "CYPRESS_CLIENT_PORT".to_string(),
                    cypress_local_client_port(srv.port).to_string(),
                ));
            }
        }
    }

    envs
}

/// Picks a local UDP client bind port distinct from the remote Cypress server port.
/// Matches upstream CypressLauncher (`25100` default) and avoids colliding when hosting + joining locally.
pub fn cypress_local_client_port(server_port: u16) -> u16 {
    if server_port == 25100 {
        25102
    } else {
        25100
    }
}

fn format_host_port(host: &str, port: u16) -> String {
    if host.contains(':') {
        host.to_string()
    } else {
        format!("{host}:{port}")
    }
}

fn sanitize_frostbite_token(raw: &str) -> String {
    raw.trim()
        .replace("..", "")
        .replace(['\r', '\n', '\0', '"'], "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_presets_are_safe_garden_ops_only_and_server_presets_cover_all_modes() {
        let presets = verified_offline_presets();
        assert_eq!(presets.len(), 8);
        for preset in &presets {
            assert!(
                preset.level_path.starts_with("_pvz/Levels/"),
                "expected real GW1 _pvz/Levels/ prefix, got {}",
                preset.level_path
            );
            assert!(
                preset.layer_inclusion.contains("GameMode=Coop"),
                "cold-launch Offline AI presets must stay on safe Garden Ops maps, got {}",
                preset.layer_inclusion
            );
        }
        assert_eq!(presets[0].id, "ops-garden-center");
        assert_eq!(presets[0].level_path, DEFAULT_GW1_LEVEL_PATH);
        assert_eq!(presets[0].layer_inclusion, DEFAULT_GW1_LAYER_INCLUSION);

        let server_presets = verified_server_map_presets();
        assert!(server_presets
            .iter()
            .any(|p| p.layer_inclusion.contains("TeamDeathMatch0")));
        assert!(server_presets
            .iter()
            .any(|p| p.layer_inclusion.contains("Domination0")));
        assert!(server_presets
            .iter()
            .any(|p| p.layer_inclusion.contains("RushLarge0")));

        let args = build_offline_ai_args(
            &presets[0].level_path,
            &presets[0].layer_inclusion,
            Some("ModData/private"),
        );
        assert_eq!(
            args,
            vec![
                "-dataPath",
                "ModData/private",
                "-level",
                "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet",
                "-Game.DefaultLayerInclusion",
                "GameMode=Coop0"
            ]
        );
    }

    #[test]
    fn cypress_client_uses_player_name_and_env_vars() {
        let srv = PrivateServerSettings {
            role: ServerRole::DirectIp,
            target_ip: "192.168.1.50".into(),
            port: 25201,
            player_name: "Peashooter".into(),
            server_password: "secret".into(),
            ..PrivateServerSettings::default()
        };
        let args = build_private_server_args(
            LaunchMode::Cypress,
            &srv,
            Some("ModData/private"),
            DEFAULT_GW1_LEVEL_PATH,
            DEFAULT_GW1_LAYER_INCLUSION,
        );
        assert!(args.windows(2).any(|w| w == ["-playerName", "Peashooter"]));
        assert!(!args.iter().any(|a| a == "-name"));
        assert!(args
            .windows(2)
            .any(|w| w == ["-Client.ServerIp", "192.168.1.50:25201"]));
        assert!(args.windows(2).any(|w| w == ["-password", "secret"]));

        let envs = build_direct_launch_env(LaunchMode::Cypress, Some(&srv), &args);
        assert!(envs
            .iter()
            .any(|(k, v)| k == "ContentId" && v == GW1_EA_CONTENT_ID));
        assert!(envs
            .iter()
            .any(|(k, v)| k == "CYPRESS_CLIENT_PORT" && v == "25100"));
        assert!(envs
            .iter()
            .any(|(k, v)| k == "GW_LAUNCH_ARGS" && v.contains("-playerName Peashooter")));
        assert_eq!(cypress_local_client_port(25100), 25102);
        assert_eq!(cypress_local_client_port(25201), 25100);
    }

    #[test]
    fn cypress_host_emits_dedicated_server_flags() {
        let srv = PrivateServerSettings {
            role: ServerRole::Host,
            target_ip: "127.0.0.1".into(),
            port: 25201,
            player_name: "HostUser".into(),
            server_password: "".into(),
            server_console: true,
            max_players: 16,
            ..PrivateServerSettings::default()
        };
        let args = build_private_server_args(
            LaunchMode::Cypress,
            &srv,
            None,
            DEFAULT_GW1_LEVEL_PATH,
            "GameMode=TeamDeathMatch0;TOD=Day",
        );
        assert!(args.contains(&"-server".to_string()));
        assert!(args.contains(&"-console".to_string()));
        assert!(args
            .windows(2)
            .any(|w| w == ["-level", DEFAULT_GW1_LEVEL_PATH]));
        assert!(args
            .windows(2)
            .any(|w| w == ["-inclusion", "GameMode=TeamDeathMatch0;TOD=Day"]));
        assert!(args.windows(2).any(|w| w == ["-listen", "0.0.0.0"]));
        assert!(args
            .windows(2)
            .any(|w| w == ["-Network.MaxClientCount", "16"]));

        let envs = build_direct_launch_env(LaunchMode::Cypress, Some(&srv), &args);
        assert!(envs
            .iter()
            .any(|(k, v)| k == "CYPRESS_SERVER_PORT" && v == "25201"));
        assert!(envs
            .iter()
            .any(|(k, v)| k == "CYPRESS_EMBEDDED" && v == "1"));
    }

    #[test]
    fn gardengate_roles_emit_expected_flags() {
        let mut srv = PrivateServerSettings {
            role: ServerRole::Local,
            target_ip: "127.0.0.1".into(),
            port: 25200,
            player_name: "CrazyDave".into(),
            server_password: "".into(),
            ..PrivateServerSettings::default()
        };
        let local_args = build_private_server_args(
            LaunchMode::Gardengate,
            &srv,
            None,
            DEFAULT_GW1_LEVEL_PATH,
            DEFAULT_GW1_LAYER_INCLUSION,
        );
        assert!(local_args.windows(2).any(|w| w == ["-name", "CrazyDave"]));
        assert!(local_args
            .windows(2)
            .any(|w| w == ["-Client.ServerIp", "127.0.0.1:25200"]));

        srv.role = ServerRole::DirectIp;
        srv.target_ip = "10.0.0.42".into();
        let join_args = build_private_server_args(
            LaunchMode::Gardengate,
            &srv,
            None,
            DEFAULT_GW1_LEVEL_PATH,
            DEFAULT_GW1_LAYER_INCLUSION,
        );
        assert!(join_args
            .windows(2)
            .any(|w| w == ["-Client.ServerIp", "10.0.0.42:25200"]));

        srv.role = ServerRole::Host;
        let host_args = build_private_server_args(
            LaunchMode::Gardengate,
            &srv,
            None,
            DEFAULT_GW1_LEVEL_PATH,
            DEFAULT_GW1_LAYER_INCLUSION,
        );
        assert!(host_args.contains(&"-server".to_string()));
        assert!(host_args
            .windows(2)
            .any(|w| w == ["-listen", "0.0.0.0:25200"]));
        assert!(host_args
            .windows(2)
            .any(|w| w == ["-Network.ServerPort", "25200"]));
    }

    #[test]
    fn computes_deterministic_ea_rtp_launch_code() {
        // Cross-check formula against MessageHandler.Core.cs:
        // num = (2026 * 104729) ^ (12 * 224737) ^ (4 * 350377)
        let num = (2026u32 * 104_729) ^ (12u32 * 224_737) ^ (4u32 * 350_377);
        let expected = (num ^ ((num << 16) ^ (num >> 16))).to_string();
        assert_eq!(compute_ea_rtp_launch_code(2026, 12, 4), expected);
    }

    #[test]
    fn sanitize_frostbite_token_strips_quotes_and_traversal() {
        assert_eq!(
            sanitize_frostbite_token("  \"Crazy..Dave\"\r\n "),
            "CrazyDave"
        );
    }
}
