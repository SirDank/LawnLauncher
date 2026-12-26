// Dev-only browser preview adapter active strictly when running outside the Tauri WebView2 runtime.
// Implements the full LawnLauncher state machine, guardrail engine, preset matrix, and simulated
// Frosty / asset download streams so every interactive control works live in browser preview.

import manifestData from "../../../../mods-manifest.json" with { type: "json" };
import {
  autoSortProfileEntries,
  defaultProfileIdForMode,
  isBuiltinProfileId,
  matchCuratedModByFilename
} from "./rules";
import type {
  AppConfig,
  AppUpdateCheck,
  BootstrapPayload,
  DiagnosticsSnapshot,
  DownloadProgress,
  FrostyProgressEvent,
  GuardrailFinding,
  LaunchMode,
  LaunchSessionOutcome,
  LkgSnapshot,
  ManagedServerStatus,
  ModProfile,
  ModRecord,
  OfflineMapPreset,
  PanicResetReport,
  ServerRole,
  ToolStatusRecord,
  UninstallModResult
} from "./types";

const INITIAL_TOOLS: ToolStatusRecord[] = manifestData.tools.map((tool) => ({
  id: tool.id,
  name: tool.name,
  version: tool.version,
  license: tool.license,
  asset_filename: tool.asset_filename,
  install_relpath: tool.install_relpath,
  size_bytes: tool.size_bytes,
  sha256: tool.sha256,
  download_policy: tool.download_policy,
  verification_status: tool.verification_status,
  installed: true
}));

const OFFLINE_PRESETS: OfflineMapPreset[] = [
  {
    id: "ops-garden-center",
    label: "Garden Center — Garden Ops (Recommended Default)",
    mode_group: "Garden Ops",
    level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet",
    layer_inclusion: "GameMode=Coop0",
    notes:
      "Verified GW1 Garden Ops entry point (press INSERT in-game for Map Loader; enter Garden Ops first before switching to Team Vanquish, Suburbination, or Gardens & Graveyards)."
  },
  {
    id: "ops-chomp-town",
    label: "Chomp Town — Garden Ops",
    mode_group: "Garden Ops",
    level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet",
    layer_inclusion: "GameMode=Coop1",
    notes: "Downtown Garden Ops variant (Coop1 on Level_COOP_Mainstreet)."
  },
  {
    id: "ops-sharkbite-shores",
    label: "Sharkbite Shores — Garden Ops",
    mode_group: "Garden Ops",
    level_path: "_pvz/Levels/Coastal/Level_COOP_Coastal/Level_COOP_Coastal",
    layer_inclusion: "GameMode=Coop0",
    notes: "Coastal Garden Ops arena (Coop0 on Level_COOP_Coastal)."
  },
  {
    id: "ops-port-scallywag",
    label: "Port Scallywag — Garden Ops",
    mode_group: "Garden Ops",
    level_path: "_pvz/Levels/Coastal/Level_COOP_Coastal/Level_COOP_Coastal",
    layer_inclusion: "GameMode=Coop1",
    notes: "Harbor Garden Ops arena (Coop1 on Level_COOP_Coastal)."
  },
  {
    id: "ops-suburban-flats",
    label: "Suburban Flats — Garden Ops",
    mode_group: "Garden Ops",
    level_path: "_pvz/Levels/COOP_Suburbia/Level_COOP_Suburbia/Level_COOP_Suburbia",
    layer_inclusion: "GameMode=Coop0",
    notes: "Classic suburban Garden Ops arena (Coop0 on Level_COOP_Suburbia)."
  },
  {
    id: "ops-zomboss-estate",
    label: "Zomboss Estate — Garden Ops",
    mode_group: "Garden Ops",
    level_path: "_pvz/Levels/COOP_Suburbia/Level_COOP_Suburbia/Level_COOP_Suburbia",
    layer_inclusion: "GameMode=Coop1",
    notes: "Mansion courtyard Garden Ops arena (Coop1 on Level_COOP_Suburbia)."
  },
  {
    id: "ops-jewel-junction",
    label: "Jewel Junction — Garden Ops (Day)",
    mode_group: "Garden Ops",
    level_path: "_pvz/Levels/Desert/Level_COOP_Desert/Level_COOP_Desert",
    layer_inclusion: "GameMode=Coop0;TOD=Day",
    notes: "Desert canyon rail yard (switch TOD=Day to TOD=Night for Night variant)."
  },
  {
    id: "ops-crash-course",
    label: "Crash Course — Garden Ops (Day)",
    mode_group: "Garden Ops",
    level_path: "_pvz/Levels/Desert/Level_COOP_Palms/Level_COOP_Palms",
    layer_inclusion: "GameMode=Coop0;TOD=Day",
    notes: "Golf course Garden Ops arena (switch TOD=Day to TOD=Night for Night variant)."
  }
];

const SERVER_PRESETS: OfflineMapPreset[] = [
  ...OFFLINE_PRESETS,
  {
    id: "tv-garden-center",
    label: "Garden Center — Team Vanquish (Day)",
    mode_group: "Team Vanquish",
    level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet",
    layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day",
    notes: "Team Vanquish on Garden Center (24v24 bots active when PrivatePlayGW1 is enabled)."
  },
  {
    id: "tv-sharkbite-shores",
    label: "Sharkbite Shores — Team Vanquish (Day)",
    mode_group: "Team Vanquish",
    level_path: "_pvz/Levels/Coastal/Level_COOP_Coastal/Level_COOP_Coastal",
    layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day",
    notes: "Coastal Team Vanquish arena (TeamDeathMatch0 on Level_COOP_Coastal)."
  },
  {
    id: "tv-suburban-flats",
    label: "Suburban Flats — Team Vanquish (Day)",
    mode_group: "Team Vanquish",
    level_path: "_pvz/Levels/COOP_Suburbia/Level_COOP_Suburbia/Level_COOP_Suburbia",
    layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day",
    notes: "Suburban Team Vanquish arena (TeamDeathMatch0 on Level_COOP_Suburbia)."
  },
  {
    id: "tv-jewel-junction",
    label: "Jewel Junction — Team Vanquish (Day)",
    mode_group: "Team Vanquish",
    level_path: "_pvz/Levels/Desert/Level_COOP_Desert/Level_COOP_Desert",
    layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day",
    notes: "Desert rail yard Team Vanquish arena (TeamDeathMatch0 on Level_COOP_Desert)."
  },
  {
    id: "sub-garden-center",
    label: "Garden Center — Suburbination (Day)",
    mode_group: "Suburbination",
    level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet",
    layer_inclusion: "GameMode=Domination0;TOD=Day",
    notes: "3-point Suburbination control match on Garden Center."
  },
  {
    id: "sub-crash-course",
    label: "Crash Course — Suburbination (Day)",
    mode_group: "Suburbination",
    level_path: "_pvz/Levels/Desert/Level_COOP_Palms/Level_COOP_Palms",
    layer_inclusion: "GameMode=Domination0;TOD=Day",
    notes: "3-point Suburbination control match on Crash Course."
  },
  {
    id: "gng-main-street",
    label: "Main Street — Gardens & Graveyards",
    mode_group: "Gardens & Graveyards",
    level_path: "_pvz/Levels/Sandbox/Level_Suburbia2/Level_Suburbia2",
    layer_inclusion: "GameMode=RushLarge0;TOD=Day",
    notes: "Full Gardens & Graveyards objective chain on Main Street."
  },
  {
    id: "gng-driftwood-shores",
    label: "Driftwood Shores — Gardens & Graveyards",
    mode_group: "Gardens & Graveyards",
    level_path: "_pvz/Levels/Coastal/Rush_Coastal_001/Rush_Coastal_001",
    layer_inclusion: "GameMode=RushLarge0;TOD=Day",
    notes: "Island lighthouse Gardens & Graveyards objective chain."
  },
  {
    id: "gng-wallnut-hills",
    label: "Wall-nut Hills — Gardens & Graveyards",
    mode_group: "Gardens & Graveyards",
    level_path: "_pvz/Levels/Sandbox/Level_SuburbiaC/Level_SuburbiaC",
    layer_inclusion: "GameMode=RushLarge0;TOD=Day",
    notes: "Classic Wall-nut Hills mansion finale objective chain."
  },
  {
    id: "gng-cactus-canyon",
    label: "Cactus Canyon — Gardens & Graveyards",
    mode_group: "Gardens & Graveyards",
    level_path: "_pvz/Levels/Desert/Rush_Desert_001/Rush_Desert_001",
    layer_inclusion: "GameMode=RushLarge0;TOD=Day",
    notes: "Canyon golf-bomb finale objective chain."
  }
];

const INITIAL_MODS: ModRecord[] = manifestData.mods.map((mod) => ({
  id: mod.id,
  name: mod.name,
  version: mod.version,
  tier: mod.tier,
  category: mod.category,
  format: mod.format,
  fbmod_version: mod.fbmod_version ?? null,
  source_relpath: mod.install_relpath,
  size_bytes: mod.size_bytes,
  sha256: mod.sha256,
  download_policy: mod.download_policy,
  installed: true,
  update_available: false,
  local_import: false,
  opt_in_mutator: mod.opt_in_mutator,
  description: mod.description,
  external_url: mod.external_url ?? null,
  guardrails: {
    warn_in_modes: (mod.guardrails.warn_in_modes ?? []) as LaunchMode[],
    conflicts_with: mod.guardrails.conflicts_with ?? [],
    requires_tools: mod.guardrails.requires_tools ?? [],
    warning_message: mod.guardrails.warning_message ?? null,
    runtime_notes: mod.guardrails.runtime_notes ?? []
  },
  touched_assets: []
}));

const OFFICIAL_DEFAULT_MOD_IDS = [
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
  "less-splatty-crossbow"
];

const PRIVATE_DEFAULT_MOD_IDS = [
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
  "did-my-mods-load"
];

function buildProfileEntries(modIds: string[]) {
  return autoSortProfileEntries(
    INITIAL_MODS,
    modIds.map((mod_id, idx) => ({ mod_id, enabled: true, load_order: idx }))
  );
}

function clone<T>(val: T): T {
  return JSON.parse(JSON.stringify(val));
}

class MockBackend {
  private appVersion = "1.0.4";
  private dinputStaged = false;
  private gameDataDirClean = true;
  private lastSessionOutcome: LaunchSessionOutcome | null = null;
  private lastLaunchError: string | null = null;
  private mods: ModRecord[] = clone(INITIAL_MODS);
  private tools: ToolStatusRecord[] = clone(INITIAL_TOOLS);
  private cypressServer: ManagedServerStatus = {
    running: false,
    pid: null,
    port: 25201,
    level_label: "Garden Center — Team Vanquish (Day)",
    started_at: null
  };
  private profiles: ModProfile[] = [
    {
      id: "official-safe",
      name: "Official",
      description: "Client-side quality-of-life and visual mods safe for Official EA play.",
      mods: buildProfileEntries(OFFICIAL_DEFAULT_MOD_IDS)
    },
    {
      id: "private",
      name: "Private",
      description:
        "Shared preset for Offline AI, GardenGate, and Cypress with conflict-free defaults.",
      mods: buildProfileEntries(PRIVATE_DEFAULT_MOD_IDS)
    }
  ];

  private config: AppConfig = {
    gw1_install_dir: "C:\\Program Files\\EA Games\\Plants vs Zombies Garden Warfare",
    active_mode: "offline_ai",
    official_ea_modded: false,
    auto_restart_ea_service_uac: false,
    mode_profiles: {
      map: {
        official_ea: "official-safe",
        offline_ai: "private",
        gardengate: "private",
        cypress: "private"
      }
    },
    theme: "dark",
    accent: "lawn_green",
    auto_fetch_core_assets: true,
    offline_ai: {
      preset_id: "ops-garden-center",
      level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet",
      layer_inclusion: "GameMode=Coop0",
      enable_cinematic_tools: false
    },
    gardengate: {
      role: "local",
      target_ip: "127.0.0.1",
      port: 25200,
      player_name: "LawnPlayer",
      server_password: "",
      enable_map_loader: true,
      enable_cinematic_tools: false,
      server_preset_id: "ops-garden-center",
      server_level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet",
      server_layer_inclusion: "GameMode=Coop0",
      server_console: true,
      max_players: 24,
      direct_proxy_mode: false
    },
    cypress: {
      role: "local",
      target_ip: "127.0.0.1",
      port: 25201,
      player_name: "LawnPlayer",
      server_password: "",
      enable_map_loader: true,
      enable_cinematic_tools: false,
      server_preset_id: "tv-garden-center",
      server_level_path: "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet",
      server_layer_inclusion: "GameMode=TeamDeathMatch0;TOD=Day",
      server_console: true,
      max_players: 24,
      direct_proxy_mode: false
    }
  };

  private lkgByProfile: Record<string, LkgSnapshot> = {
    private: {
      id: "lkg-seed-01",
      profile_id: "private",
      mode: "offline_ai",
      captured_at: "2026-12-04T09:15:00Z",
      session_duration_secs: 642,
      enabled_mod_ids: [...PRIVATE_DEFAULT_MOD_IDS]
    }
  };

  private logs: Record<string, string[]> = {
    "lawnlauncher.log": [
      "[2026-12-07T10:01:02Z] INFO  Portable root verified at C:\\Games\\LawnLauncher (data\\webview isolated)",
      "[2026-12-07T10:01:02Z] INFO  Clean boot — no interrupted data\\session_guard.json sentinel found",
      "[2026-12-07T10:01:03Z] INFO  Discovered PVZ.Main_Win64_Retail.exe via EA / Origin Uninstall Registry",
      "[2026-12-07T10:01:03Z] INFO  Verified x64 VC++ Redistributables (vcruntime140.dll, vcruntime140_1.dll, msvcp140.dll)",
      "[2026-12-07T10:01:04Z] INFO  Synced 87 curated GW1 mods (32 auto-sync) against mod-assets manifest (100% SHA-256 verified)"
    ],
    "frosty-worker.log": [
      '[2026-12-07T10:01:05Z] {"event":"self_test","stage":"ready","percent":100,"ok":true,"worker_version":"1.0.0-net48"}'
    ],
    "dinput8-proxy.log": [
      "[dinput8-proxy] Ready — waiting for next Private/Offline launch_manifest.json (unstaged on Official EA)"
    ],
    "gardengate.log": [
      "[GardenGate] Ready — GardenGate.log is copied here automatically after each GardenGate session."
    ],
    "cypress-server.log": [
      "[cypress-server] Idle — start Managed Cypress Dedicated Server to capture live stdout/stderr here."
    ]
  };

  getBootstrap(): BootstrapPayload {
    const bound = this.config.mode_profiles.map[this.config.active_mode];
    const activeProfile = this.profiles.some((p) => p.id === bound)
      ? bound
      : defaultProfileIdForMode(this.config.active_mode);
    return clone({
      app_version: this.appVersion,
      portable_root: "C:\\Games\\LawnLauncher",
      in_protected_program_files: false,
      config: this.config,
      os_theme: {
        dark: true,
        accent_hex: "#0078d4",
        accent_light_hex: "#60cdff"
      },
      discovery: {
        detected_path: this.config.gw1_install_dir,
        source: "EA / Origin Uninstall Registry",
        exe_valid: Boolean(this.config.gw1_install_dir),
        vcpp_x64_ok: true,
        missing_vcpp_dlls: []
      },
      boot_recovery: {
        recovered: false,
        summary: "Clean boot — no interrupted session sentinel found.",
        cleaned_paths: []
      },
      mods: this.mods,
      tools: this.tools,
      profiles: this.profiles,
      offline_presets: OFFLINE_PRESETS,
      server_presets: SERVER_PRESETS,
      cypress_server: this.cypressServer,
      latest_lkg: this.lkgByProfile[activeProfile] ?? null,
      last_session_outcome: this.lastSessionOutcome,
      last_launch_error: this.lastLaunchError
    });
  }

  saveConfig(next: AppConfig): AppConfig {
    this.config = clone(next);
    if (!this.cypressServer.running) {
      const preset = SERVER_PRESETS.find((p) => p.id === this.config.cypress.server_preset_id);
      this.cypressServer = {
        ...this.cypressServer,
        port: this.config.cypress.port,
        level_label: preset?.label ?? this.config.cypress.server_level_path
      };
    }
    this.appendLog("lawnlauncher.log", `Saved portable config.toml (mode=${next.active_mode})`);
    return clone(this.config);
  }

  setModeAndProfile(mode: LaunchMode, profileId?: string | null): AppConfig {
    if (profileId) {
      if (!this.profiles.some((p) => p.id === profileId)) {
        throw new Error(`Profile not found: ${profileId}`);
      }
      this.config.mode_profiles.map[mode] = profileId;
    }
    this.config.active_mode = mode;
    return clone(this.config);
  }

  createProfile(name: string, description = ""): ModProfile {
    const cleanName = name.trim();
    if (!cleanName) throw new Error("Preset name cannot be empty.");
    if (cleanName.length > 64) throw new Error("Preset name must be 64 characters or fewer.");
    const slug =
      cleanName
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-+|-+$/g, "")
        .slice(0, 24) || "preset";
    const id = `custom-${slug}-${Math.random().toString(16).slice(2, 6)}`;
    const profile: ModProfile = {
      id,
      name: cleanName,
      description: description.trim(),
      mods: []
    };
    this.profiles = [...this.profiles, profile];
    this.appendLog("lawnlauncher.log", `Created custom preset '${cleanName}' (${id}).`);
    return clone(profile);
  }

  duplicateProfile(sourceProfileId: string, newName: string): ModProfile {
    const source = this.profiles.find((p) => p.id === sourceProfileId);
    if (!source) throw new Error(`Profile not found: ${sourceProfileId}`);
    const created = this.createProfile(
      newName,
      source.description || `Copied from ${source.name}.`
    );
    const target = this.profiles.find((p) => p.id === created.id);
    if (target) {
      target.mods = clone(source.mods);
      this.appendLog(
        "lawnlauncher.log",
        `Duplicated preset '${source.name}' into '${target.name}' (${target.mods.filter((m) => m.enabled).length} enabled).`
      );
      return clone(target);
    }
    return created;
  }

  renameProfile(profileId: string, newName: string, description?: string | null): ModProfile {
    if (isBuiltinProfileId(profileId)) {
      throw new Error("Built-in Official and Private presets cannot be renamed.");
    }
    const profile = this.profiles.find((p) => p.id === profileId);
    if (!profile) throw new Error(`Profile not found: ${profileId}`);
    const cleanName = newName.trim();
    if (!cleanName) throw new Error("Preset name cannot be empty.");
    if (cleanName.length > 64) throw new Error("Preset name must be 64 characters or fewer.");
    profile.name = cleanName;
    if (description !== undefined && description !== null) {
      profile.description = description.trim();
    }
    this.appendLog("lawnlauncher.log", `Renamed preset '${profileId}' to '${cleanName}'.`);
    return clone(profile);
  }

  deleteProfile(profileId: string): AppConfig {
    if (isBuiltinProfileId(profileId)) {
      throw new Error("Built-in Official and Private presets cannot be deleted.");
    }
    const idx = this.profiles.findIndex((p) => p.id === profileId);
    if (idx < 0) throw new Error(`Profile not found: ${profileId}`);
    const [removed] = this.profiles.splice(idx, 1);
    delete this.lkgByProfile[profileId];
    for (const mode of ["official_ea", "offline_ai", "gardengate", "cypress"] as LaunchMode[]) {
      if (this.config.mode_profiles.map[mode] === profileId) {
        this.config.mode_profiles.map[mode] = defaultProfileIdForMode(mode);
      }
    }
    this.appendLog("lawnlauncher.log", `Deleted custom preset '${removed.name}' (${profileId}).`);
    return clone(this.config);
  }

  uninstallMod(modId: string): UninstallModResult {
    const idx = this.mods.findIndex((m) => m.id === modId);
    if (idx < 0) throw new Error(`Mod not found: ${modId}`);
    const mod = this.mods[idx];
    if (mod.local_import) {
      this.mods.splice(idx, 1);
      for (const profile of this.profiles) {
        profile.mods = profile.mods.filter((e) => e.mod_id !== modId);
      }
      this.appendLog(
        "lawnlauncher.log",
        `Removed local mod '${mod.name}' (${mod.source_relpath}).`
      );
      return { mod: clone(mod), deleted_row: true };
    }
    mod.installed = false;
    mod.update_available = false;
    for (const profile of this.profiles) {
      for (const entry of profile.mods) {
        if (entry.mod_id === modId) {
          entry.enabled = false;
        }
      }
    }
    this.appendLog(
      "lawnlauncher.log",
      `Uninstalled curated mod file '${mod.name}' (${mod.source_relpath}).`
    );
    return { mod: clone(mod), deleted_row: false };
  }

  toggleProfileMod(profileId: string, modId: string, enabled: boolean): ModProfile {
    const profile = this.profiles.find((p) => p.id === profileId);
    if (!profile) throw new Error(`Profile not found: ${profileId}`);
    const existing = profile.mods.find((m) => m.mod_id === modId);
    if (existing) {
      existing.enabled = enabled;
    } else {
      profile.mods.push({ mod_id: modId, enabled, load_order: profile.mods.length });
    }
    if (enabled) {
      profile.mods = autoSortProfileEntries(this.mods, profile.mods);
    }
    this.appendLog(
      "lawnlauncher.log",
      `Profile '${profile.name}': ${enabled ? "enabled" : "disabled"} ${modId}`
    );
    return clone(profile);
  }

  autoSortProfileMods(profileId: string): ModProfile {
    const profile = this.profiles.find((p) => p.id === profileId);
    if (!profile) throw new Error(`Profile not found: ${profileId}`);
    profile.mods = autoSortProfileEntries(this.mods, profile.mods);
    this.appendLog("lawnlauncher.log", `Auto-sorted load order for profile '${profile.name}'.`);
    return clone(profile);
  }

  resetProfileModsToDefaults(profileId: string): ModProfile {
    const profile = this.profiles.find((p) => p.id === profileId);
    if (!profile) throw new Error(`Profile not found: ${profileId}`);
    const defaultIds = new Set(
      profileId === "official-safe" ? OFFICIAL_DEFAULT_MOD_IDS : PRIVATE_DEFAULT_MOD_IDS
    );
    const knownIds = new Set(this.mods.map((m) => m.id));
    const entryMap = new Map(profile.mods.map((m) => [m.mod_id, { ...m, enabled: false }]));
    for (const id of defaultIds) {
      if (!knownIds.has(id)) continue;
      entryMap.set(id, { mod_id: id, enabled: true, load_order: entryMap.size });
    }
    profile.mods = autoSortProfileEntries(this.mods, Array.from(entryMap.values()));
    this.appendLog(
      "lawnlauncher.log",
      `Reset profile '${profile.name}' to default mods (${profile.mods.filter((m) => m.enabled).length} enabled).`
    );
    return clone(profile);
  }

  reorderProfileMods(profileId: string, orderedIds: string[]): ModProfile {
    const profile = this.profiles.find((p) => p.id === profileId);
    if (!profile) throw new Error(`Profile not found: ${profileId}`);
    const map = new Map(profile.mods.map((m) => [m.mod_id, m]));
    profile.mods = orderedIds
      .map((id, idx) => {
        const entry = map.get(id);
        return entry ? { ...entry, load_order: idx } : null;
      })
      .filter((x): x is NonNullable<typeof x> => x !== null);
    return clone(profile);
  }

  async importLocalFile(file: File): Promise<ModRecord[]> {
    const ext = file.name.split(".").pop()?.toLowerCase() ?? "";
    if (!["fbmod", "zip", "rar", "7z"].includes(ext)) {
      throw new Error(`Unsupported file extension '.${ext}'. Expected .fbmod, .zip, .rar, or .7z.`);
    }

    let fbmodVersion: number | null = 5;
    if (ext === "fbmod") {
      const header = new Uint8Array(await file.slice(0, 12).arrayBuffer());
      const magic = String.fromCharCode(...header.slice(0, 6));
      if (magic === "FROSTY" && header.length >= 12) {
        fbmodVersion = new DataView(header.buffer).getUint32(8, true);
      }
    }

    const matchedCurated = matchCuratedModByFilename(file.name, this.mods);
    if (matchedCurated) {
      matchedCurated.installed = true;
      matchedCurated.update_available = false;
      if (file.size > 0 && matchedCurated.size_bytes === 0) {
        matchedCurated.size_bytes = file.size;
      }
      this.appendLog(
        "lawnlauncher.log",
        `Auto-matched '${file.name}' directly into curated mod '${matchedCurated.name}' (${matchedCurated.source_relpath})`
      );
      return [clone(matchedCurated)];
    }

    const stem = file.name.replace(/\.[^/.]+$/, "");
    const id = `local-${stem.toLowerCase().replace(/[^a-z0-9]+/g, "-")}-${Date.now().toString(36).slice(-4)}`;
    const record: ModRecord = {
      id,
      name: stem,
      version: "1.0",
      tier: "local",
      category: "local",
      format: "fbmod",
      fbmod_version: fbmodVersion,
      source_relpath: `mods/local/${file.name}`,
      size_bytes: file.size || 24576,
      sha256: "local-import-verified",
      download_policy: "local",
      installed: true,
      update_available: false,
      local_import: true,
      opt_in_mutator: false,
      description: `Imported locally from ${file.name} (${ext === "fbmod" ? `native Rust .fbmod v${fbmodVersion}` : `${ext.toUpperCase()} archive`}).`,
      external_url: null,
      guardrails: {
        warn_in_modes: [],
        conflicts_with: [],
        requires_tools: [],
        warning_message: null,
        runtime_notes: []
      },
      touched_assets: [`ebx:mods/local/${stem.toLowerCase()}.ebx`]
    };
    this.mods = [record, ...this.mods];
    this.appendLog("lawnlauncher.log", `Imported local mod '${record.name}' into mods/local/`);
    return [clone(record)];
  }

  async scanDownloadsForMods(preferredModId?: string | null): Promise<ModRecord[]> {
    await delay(240);
    const preferred = preferredModId
      ? this.mods.find((m) => m.id === preferredModId && !m.installed)
      : undefined;
    const candidate =
      preferred ??
      this.mods.find(
        (m) => !m.installed && !m.local_import && m.download_policy === "external_nexus"
      );
    if (!candidate) {
      this.appendLog(
        "lawnlauncher.log",
        "Scanned Downloads folder — all curated GW1 mods are already installed."
      );
      return [];
    }
    candidate.installed = true;
    this.appendLog(
      "lawnlauncher.log",
      `Scan Downloads auto-matched archive into curated card '${candidate.name}' (${candidate.source_relpath})`
    );
    return [clone(candidate)];
  }

  async refreshModManifest(): Promise<boolean> {
    await delay(180);
    this.appendLog(
      "lawnlauncher.log",
      "Checked rolling mod-assets manifest — all 87 curated SHA-256 digests are up to date."
    );
    return false;
  }

  async downloadAsset(assetId: string, onProgress: (ev: DownloadProgress) => void): Promise<void> {
    const mod = this.mods.find((m) => m.id === assetId);
    const tool = this.tools.find((t) => t.id === assetId);
    const total = mod?.size_bytes || tool?.size_bytes || 186272419;
    const filename =
      mod?.source_relpath.split("/").pop() ?? tool?.asset_filename ?? `${assetId}.fbmod`;

    for (const pct of [15, 42, 74, 100]) {
      await delay(180);
      onProgress({
        asset_id: assetId,
        filename,
        bytes_downloaded: Math.round((total * pct) / 100),
        total_bytes: total,
        status: pct === 100 ? "verified" : "downloading"
      });
    }

    if (mod) {
      mod.installed = true;
      mod.update_available = false;
      this.appendLog(
        "lawnlauncher.log",
        `Downloaded and SHA-256 verified ${filename} from mod-assets release`
      );
    } else if (tool) {
      tool.installed = true;
      this.appendLog(
        "lawnlauncher.log",
        `Verified and installed tool ${filename} into ${tool.install_relpath}`
      );
    }
  }

  evaluateGuardrails(mode: LaunchMode, profileId: string): GuardrailFinding[] {
    const profile = this.profiles.find((p) => p.id === profileId);
    if (!profile) return [];
    const enabledIds = new Set(profile.mods.filter((m) => m.enabled).map((m) => m.mod_id));
    const enabledMods = this.mods.filter((m) => enabledIds.has(m.id));
    const findings: GuardrailFinding[] = [];

    for (const mod of enabledMods) {
      if (mod.guardrails.warn_in_modes.includes(mode)) {
        findings.push({
          code: `mode_mismatch:${mod.id}`,
          severity: mode === "official_ea" || mod.opt_in_mutator ? "critical" : "warning",
          title: `${mod.name} in ${formatModeName(mode)} mode`,
          message:
            mod.guardrails.warning_message ??
            `${mod.name} is flagged as risky or incompatible in ${formatModeName(mode)} mode.`,
          affected_mod_ids: [mod.id],
          suggested_disable_ids: [mod.id]
        });
      } else if (mod.opt_in_mutator) {
        findings.push({
          code: `opt_in_mutator:${mod.id}`,
          severity: "warning",
          title: `Opt-in mutator active: ${mod.name}`,
          message: mod.guardrails.warning_message ?? "Mutates debug or progression state.",
          affected_mod_ids: [mod.id],
          suggested_disable_ids: [mod.id]
        });
      }
    }

    const seenPairs = new Set<string>();
    for (const mod of enabledMods) {
      for (const conflictId of mod.guardrails.conflicts_with) {
        if (enabledIds.has(conflictId)) {
          const key = [mod.id, conflictId].sort().join("::");
          if (!seenPairs.has(key)) {
            seenPairs.add(key);
            const other = enabledMods.find((m) => m.id === conflictId);
            findings.push({
              code: `declared_conflict:${key}`,
              severity: "warning",
              title: `Conflict: ${mod.name} vs ${other?.name ?? conflictId}`,
              message:
                mod.guardrails.warning_message ??
                `${mod.name} and ${other?.name ?? conflictId} modify conflicting GW1 systems.`,
              affected_mod_ids: [mod.id, conflictId],
              suggested_disable_ids: [conflictId]
            });
          }
        }
      }
    }

    return findings;
  }

  getCypressServerStatus(): ManagedServerStatus {
    return clone(this.cypressServer);
  }

  async startCypressServer(
    onProgress: (ev: FrostyProgressEvent) => void
  ): Promise<ManagedServerStatus> {
    if (this.cypressServer.running) {
      return clone(this.cypressServer);
    }

    const profileId = this.config.mode_profiles.map.cypress ?? "private";
    const profile = this.profiles.find((p) => p.id === profileId);
    const enabledCount = profile?.mods.filter((m) => m.enabled).length ?? 0;

    if (enabledCount > 0) {
      const steps: FrostyProgressEvent[] = [
        {
          event: "progress",
          stage: "compile",
          percent: 45,
          message: `Compiling ${enabledCount} Cypress server mod(s) into ModData\\${profileId}...`
        },
        {
          event: "complete",
          stage: "complete",
          percent: 100,
          ok: true,
          message: `ModData\\${profileId} ready for Cypress Dedicated Server.`
        }
      ];
      for (const step of steps) {
        onProgress(step);
        this.appendLog("frosty-worker.log", JSON.stringify(step));
        await delay(180);
      }
    }

    const preset = SERVER_PRESETS.find((p) => p.id === this.config.cypress.server_preset_id);
    const levelLabel = preset?.label ?? this.config.cypress.server_level_path;
    const maxPlayers = Math.min(24, Math.max(2, this.config.cypress.max_players || 24));
    this.dinputStaged = true;
    this.cypressServer = {
      running: true,
      pid: 14820,
      port: this.config.cypress.port,
      level_label: levelLabel,
      started_at: new Date().toISOString()
    };

    this.appendLog(
      "dinput8-proxy.log",
      `Staged launch_manifest.json (mode=cypress, role=host, port=${this.cypressServer.port}, max_players=${maxPlayers}) with verified Cypress_GW1.dll.`
    );
    this.appendLog(
      "cypress-server.log",
      `CYPRESS_EMBEDDED=1 started (PID ${this.cypressServer.pid}, UDP ${this.cypressServer.port}, -Network.MaxClientCount ${maxPlayers}, ${levelLabel}, ${this.config.cypress.server_layer_inclusion})`
    );
    this.appendLog(
      "lawnlauncher.log",
      `Started managed Cypress Dedicated Server (PID ${this.cypressServer.pid}, UDP ${this.cypressServer.port}, max_players=${maxPlayers}, ${levelLabel}, console=${this.config.cypress.server_console})`
    );
    return clone(this.cypressServer);
  }

  async stopCypressServer(): Promise<ManagedServerStatus> {
    if (this.cypressServer.running) {
      this.appendLog(
        "cypress-server.log",
        `Stopped Cypress Dedicated Server (PID ${this.cypressServer.pid ?? "unknown"}, UDP ${this.cypressServer.port})`
      );
      this.appendLog(
        "lawnlauncher.log",
        `Stopped managed Cypress Dedicated Server (PID ${this.cypressServer.pid ?? "unknown"}, UDP ${this.cypressServer.port})`
      );
    }
    this.dinputStaged = false;
    this.cypressServer = {
      running: false,
      pid: null,
      port: this.config.cypress.port,
      level_label: this.cypressServer.level_label,
      started_at: null
    };
    return clone(this.cypressServer);
  }

  async launchGw1(
    profileId: string,
    disableModIds: string[],
    onProgress: (ev: FrostyProgressEvent) => void,
    roleOverride: ServerRole | null = null
  ): Promise<LaunchSessionOutcome> {
    if (disableModIds.length > 0) {
      for (const id of disableModIds) {
        this.toggleProfileMod(profileId, id, false);
      }
    }
    const profile = this.profiles.find((p) => p.id === profileId);
    const enabledIds = profile?.mods.filter((m) => m.enabled).map((m) => m.mod_id) ?? [];
    const usesMods =
      enabledIds.length > 0 &&
      (this.config.active_mode !== "official_ea" || this.config.official_ea_modded);

    if (usesMods) {
      const steps: FrostyProgressEvent[] = [
        {
          event: "progress",
          stage: "junctions",
          percent: 15,
          message: "Mirroring base GW1 Data\\ via unprivileged NTFS Directory Junction..."
        },
        {
          event: "progress",
          stage: "load_sdk",
          percent: 45,
          message:
            "Loading gw1-frosty-worker.exe (.NET 4.8) + writable PVZ.Main_Win64_Retail profile..."
        },
        {
          event: "progress",
          stage: "compile",
          percent: 82,
          message: `Compiling ${enabledIds.length} active mod(s) into ModData\\${profileId}...`
        },
        {
          event: "complete",
          stage: "complete",
          percent: 100,
          ok: true,
          message: `ModData\\${profileId} ready (SHA-256 fingerprint cached).`
        }
      ];
      for (const step of steps) {
        onProgress(step);
        this.appendLog("frosty-worker.log", JSON.stringify(step));
        await delay(200);
      }
    }

    const effectiveRole =
      roleOverride ??
      (this.config.active_mode === "gardengate"
        ? this.config.gardengate.role
        : this.config.active_mode === "cypress"
          ? this.config.cypress.role
          : null);

    if (this.config.active_mode === "official_ea") {
      this.dinputStaged = false;
      this.appendLog(
        "dinput8-proxy.log",
        "Official EA launch — unstaged dinput8.dll and launch_manifest.json completely."
      );
    } else {
      this.dinputStaged = true;
      const useDirectGg =
        this.config.active_mode === "gardengate" &&
        (Boolean(this.config.gardengate.direct_proxy_mode) ||
          (!this.config.gardengate.enable_map_loader &&
            !this.config.gardengate.enable_cinematic_tools));
      if (this.config.active_mode === "gardengate") {
        this.appendLog(
          "gardengate.log",
          useDirectGg
            ? `[GardenGate] Direct mode staged GardenGate_GW1.dll as dinput8.dll (role=${effectiveRole ?? "local"}).`
            : `[GardenGate] Chained under LawnLauncher dinput8.dll proxy (role=${effectiveRole ?? "local"}, map_loader=${this.config.gardengate.enable_map_loader}).`
        );
      }
      this.appendLog(
        "dinput8-proxy.log",
        useDirectGg
          ? `Direct GardenGate mode — staged GardenGate_GW1.dll as dinput8.dll without launch_manifest.json.`
          : `Staged launch_manifest.json (mode=${this.config.active_mode}${effectiveRole ? `, role=${effectiveRole}` : ""}) and verified SHA-256 digests.`
      );
    }

    const roleTag = effectiveRole ? `, role=${effectiveRole}` : "";
    this.appendLog(
      "lawnlauncher.log",
      `Launched PVZ.Main_Win64_Retail.exe (${formatModeName(this.config.active_mode)}${roleTag}, profile=${profileId})`
    );

    const outcome: LaunchSessionOutcome = {
      session_id: `ll-${Date.now().toString(36)}`,
      exit_code: 0,
      duration_secs: 64,
      qualified_for_lkg: usesMods,
      proxy_status: null
    };
    this.lastSessionOutcome = outcome;
    this.lastLaunchError = null;

    if (outcome.qualified_for_lkg) {
      this.lkgByProfile[profileId] = {
        id: `lkg-${Date.now().toString(36)}`,
        profile_id: profileId,
        mode: this.config.active_mode,
        captured_at: new Date().toISOString(),
        session_duration_secs: outcome.duration_secs,
        enabled_mod_ids: [...enabledIds]
      };
    }

    return outcome;
  }

  async restartEaBackgroundServiceUac(): Promise<boolean> {
    await delay(220);
    this.appendLog(
      "lawnlauncher.log",
      "Requested on-demand UAC restart of EABackgroundService (recorded escalated_ea_service_restart=true in session_guard.json)."
    );
    return true;
  }

  dismissLastSessionOutcome(): void {
    this.lastSessionOutcome = null;
    this.lastLaunchError = null;
  }

  getDiagnostics(): DiagnosticsSnapshot {
    return {
      portable_root: "C:\\Games\\LawnLauncher",
      webview2_mode: "Evergreen WebView2 (data\\webview\\ isolated)",
      checks: [
        {
          id: "portable_root",
          label: "Portable Root Isolation",
          status: "ok",
          detail:
            "Writable portable root at C:\\Games\\LawnLauncher (zero %APPDATA% / %LOCALAPPDATA% writes)."
        },
        {
          id: "gw1_install",
          label: "GW1 Executable (PVZ.Main_Win64_Retail.exe)",
          status: this.config.gw1_install_dir ? "ok" : "error",
          detail: this.config.gw1_install_dir
            ? `${this.config.gw1_install_dir} (EA / Origin Uninstall Registry)`
            : "Not configured — pick your GW1 folder in Settings."
        },
        {
          id: "vcpp_x64",
          label: "Visual C++ x64 Redistributable",
          status: "ok",
          detail: "vcruntime140.dll, vcruntime140_1.dll, and msvcp140.dll verified in System32."
        },
        {
          id: "webview2",
          label: "WebView2 Runtime & Isolation",
          status: "ok",
          detail:
            "Evergreen WebView2 pinned to data\\webview\\ (optional runtime\\webview2\\ supported)."
        },
        {
          id: "ntfs_junction",
          label: "Unprivileged NTFS Directory Junctions",
          status: "ok",
          detail: "Verified 0-UAC NTFS junction creation for ModData mirroring."
        },
        {
          id: "game_data_dir",
          label: "Global GAME_DATA_DIR Hygiene",
          status: this.gameDataDirClean ? "ok" : "warning",
          detail: this.gameDataDirClean
            ? "Clean — no lingering HKCU GAME_DATA_DIR pollution detected."
            : "Lingering GAME_DATA_DIR detected; run Panic Vanilla Reset."
        },
        {
          id: "dinput8_state",
          label: "dinput8.dll Proxy Staging State",
          status: this.dinputStaged ? "warning" : "ok",
          detail: this.dinputStaged
            ? "dinput8.dll staged for Private/Offline launch (unstaged automatically before Official EA)."
            : "Clean — <GameDir> has no staged proxy DLL."
        },
        {
          id: "frosty_worker",
          label: "Frosty Worker Sidecar (.NET 4.8)",
          status: "ok",
          detail: "tools\\gw1-frosty-worker.exe handshake OK (net48, 1.0.0-net48)."
        }
      ]
    };
  }

  getLogTail(logName: string): string {
    return (this.logs[logName] ?? this.logs["lawnlauncher.log"]).join("\n");
  }

  rollbackLkg(profileId: string): LkgSnapshot | null {
    const snap = this.lkgByProfile[profileId];
    if (!snap) return null;
    const profile = this.profiles.find((p) => p.id === profileId);
    if (profile) {
      const enabledSet = new Set(snap.enabled_mod_ids);
      profile.mods = profile.mods.map((m) => ({ ...m, enabled: enabledSet.has(m.mod_id) }));
      for (const id of snap.enabled_mod_ids) {
        if (!profile.mods.some((m) => m.mod_id === id)) {
          profile.mods.push({ mod_id: id, enabled: true, load_order: profile.mods.length });
        }
      }
    }
    this.appendLog(
      "lawnlauncher.log",
      `Rolled back profile '${profileId}' to Last-Known-Good snapshot (${snap.captured_at})`
    );
    return clone(snap);
  }

  panicVanillaReset(): PanicResetReport {
    this.dinputStaged = false;
    this.gameDataDirClean = true;
    this.cypressServer = {
      ...this.cypressServer,
      running: false,
      pid: null,
      started_at: null
    };
    this.appendLog(
      "lawnlauncher.log",
      "Panic Vanilla Reset complete — unstaged dinput8.dll & launch_manifest.json, cleared ModData and GAME_DATA_DIR."
    );
    return {
      removed_proxy_files: ["dinput8.dll", "launch_manifest.json"],
      removed_moddata: true,
      cleared_game_data_dir: true,
      summary:
        "Panic Vanilla Reset complete — GW1 directory and GAME_DATA_DIR restored to 100% stock state."
    };
  }

  async checkAppUpdate(): Promise<AppUpdateCheck> {
    await delay(250);
    return {
      current_version: this.appVersion,
      latest_version: this.appVersion === "1.0.4" ? "v1.0.5" : `v${this.appVersion}`,
      update_available: this.appVersion === "1.0.4",
      zip_url:
        "https://github.com/SirDank/LawnLauncher/releases/download/v1.0.5/lawnlauncher-v1.0.5-win64-portable.zip",
      sha256sums_url:
        "https://github.com/SirDank/LawnLauncher/releases/download/v1.0.5/SHA256SUMS.txt",
      release_notes: [
        "### Mod Management, Custom Presets, GardenGate Crash Fixes & Maintenance",
        "",
        "- **Exact-Only Local Mod Matching & Collision-Safe Imports**: Local `.fbmod` imports match curated catalog cards strictly by exact SHA-256 or exact filename stem (`LEGACY_CORE_MOD_RENAMES`).",
        "- **Mod Uninstall / Remove**: Added validated file removal (`uninstall_mod`) with a confirmation dialog while preserving curated catalog rows.",
        "- **Custom Frosty-Style Presets**: Added create, duplicate, rename, delete, and per-mode assignment alongside **Official** (`official-safe`) and **Private** (`private`).",
        "",
        "---",
        "",
        "Verify downloads against `SHA256SUMS.txt` on [GitHub Releases](https://github.com/SirDank/LawnLauncher/releases)."
      ].join("\n")
    };
  }

  async applyMockAppUpdate(): Promise<string> {
    await delay(400);
    this.appVersion = "1.0.5";
    this.appendLog(
      "lawnlauncher.log",
      "Applied atomic app-only update to v1.0.5 (preserved data/, profiles/, mods/)."
    );
    return this.appVersion;
  }

  private appendLog(file: string, line: string) {
    const arr = this.logs[file] ?? (this.logs[file] = []);
    arr.push(`[${new Date().toISOString()}] ${line}`);
  }
}

function formatModeName(mode: LaunchMode): string {
  switch (mode) {
    case "official_ea":
      return "Official EA";
    case "offline_ai":
      return "Offline AI";
    case "gardengate":
      return "GardenGate";
    case "cypress":
      return "Cypress";
  }
}

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export const mockBackend = new MockBackend();
