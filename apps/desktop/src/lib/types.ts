export type NavTab = "play" | "mods" | "diagnostics" | "settings";

export type LaunchMode = "official_ea" | "offline_ai" | "gardengate" | "cypress";

export type ThemePreference = "system" | "light" | "dark";

export type AccentPreference = "lawn_green" | "system";

export type ServerRole = "local" | "host" | "direct_ip";

export type GuardrailSeverity = "info" | "warning" | "critical";

export type CheckStatus = "ok" | "warning" | "error";

export type LogFileName =
  | "lawnlauncher.log"
  | "frosty-worker.log"
  | "dinput8-proxy.log"
  | "gardengate.log"
  | "cypress-server.log";

export interface ModGuardrails {
  warn_in_modes: LaunchMode[];
  conflicts_with: string[];
  requires_tools: string[];
  warning_message: string | null;
  runtime_notes: string[];
}

export interface ModRecord {
  id: string;
  name: string;
  version: string;
  tier: "core" | "heavy" | "local" | string;
  category: string;
  format: string;
  fbmod_version: number | null;
  source_relpath: string;
  size_bytes: number;
  sha256: string;
  download_policy: string;
  installed: boolean;
  update_available?: boolean;
  local_import: boolean;
  opt_in_mutator: boolean;
  description: string;
  external_url?: string | null;
  guardrails: ModGuardrails;
  touched_assets: string[];
}

export interface UninstallModResult {
  mod: ModRecord;
  deleted_row: boolean;
}

export interface ToolStatusRecord {
  id: string;
  name: string;
  version: string;
  license: string;
  asset_filename: string;
  install_relpath: string;
  size_bytes: number;
  sha256: string;
  download_policy: string;
  verification_status: string;
  installed: boolean;
}

export interface ProfileModEntry {
  mod_id: string;
  enabled: boolean;
  load_order: number;
}

export interface ModProfile {
  id: string;
  name: string;
  description: string;
  mods: ProfileModEntry[];
}

export interface OfflineAiSettings {
  preset_id: string;
  level_path: string;
  layer_inclusion: string;
  enable_cinematic_tools: boolean;
}

export interface PrivateServerSettings {
  role: ServerRole;
  target_ip: string;
  port: number;
  player_name: string;
  server_password: string;
  enable_map_loader: boolean;
  enable_cinematic_tools: boolean;
  server_preset_id: string;
  server_level_path: string;
  server_layer_inclusion: string;
  server_console: boolean;
  max_players: number;
  direct_proxy_mode?: boolean;
}

export interface ManagedServerStatus {
  running: boolean;
  pid: number | null;
  port: number;
  level_label: string;
  started_at: string | null;
}

export interface AppConfig {
  gw1_install_dir: string | null;
  active_mode: LaunchMode;
  official_ea_modded: boolean;
  auto_restart_ea_service_uac: boolean;
  mode_profiles: {
    map: Record<LaunchMode, string>;
  };
  theme: ThemePreference;
  accent: AccentPreference;
  auto_fetch_core_assets: boolean;
  offline_ai: OfflineAiSettings;
  gardengate: PrivateServerSettings;
  cypress: PrivateServerSettings;
}

export interface OsThemePayload {
  dark: boolean;
  accent_hex: string;
  accent_light_hex: string;
}

export interface DiscoveryReport {
  detected_path: string | null;
  source: string;
  exe_valid: boolean;
  vcpp_x64_ok: boolean;
  missing_vcpp_dlls: string[];
}

export interface RecoveryReport {
  recovered: boolean;
  summary: string;
  cleaned_paths: string[];
}

export interface OfflineMapPreset {
  id: string;
  label: string;
  mode_group: string;
  level_path: string;
  layer_inclusion: string;
  notes: string;
}

export interface LkgSnapshot {
  id: string;
  profile_id: string;
  mode: LaunchMode;
  captured_at: string;
  session_duration_secs: number;
  enabled_mod_ids: string[];
}

export interface GuardrailFinding {
  code: string;
  severity: GuardrailSeverity;
  title: string;
  message: string;
  affected_mod_ids: string[];
  suggested_disable_ids: string[];
}

export interface BootstrapPayload {
  app_version: string;
  portable_root: string;
  in_protected_program_files: boolean;
  config: AppConfig;
  os_theme: OsThemePayload;
  discovery: DiscoveryReport;
  boot_recovery: RecoveryReport;
  mods: ModRecord[];
  tools: ToolStatusRecord[];
  profiles: ModProfile[];
  offline_presets: OfflineMapPreset[];
  server_presets: OfflineMapPreset[];
  cypress_server: ManagedServerStatus;
  latest_lkg: LkgSnapshot | null;
  last_session_outcome: LaunchSessionOutcome | null;
  last_launch_error: string | null;
}

export interface FrostyProgressEvent {
  event: string;
  stage: string;
  percent: number;
  message: string;
  ok?: boolean | null;
  error?: string | null;
  worker_version?: string | null;
  frosty_assemblies_present?: boolean | null;
}

export interface DownloadProgress {
  asset_id: string;
  filename: string;
  bytes_downloaded: number;
  total_bytes: number;
  status: string;
}

export interface ProxyDllFailure {
  id: string;
  dll_path: string;
  reason: string;
  required: boolean;
}

export interface ProxyStatusReport {
  session_id: string;
  mode: string;
  ok: boolean;
  failures: ProxyDllFailure[];
}

export interface LaunchSessionOutcome {
  session_id: string;
  exit_code: number | null;
  duration_secs: number;
  qualified_for_lkg: boolean;
  proxy_status?: ProxyStatusReport | null;
}

export interface HealthCheckItem {
  id: string;
  label: string;
  status: CheckStatus;
  detail: string;
}

export interface DiagnosticsSnapshot {
  checks: HealthCheckItem[];
  portable_root: string;
  webview2_mode: string;
}

export interface PanicResetReport {
  removed_proxy_files: string[];
  removed_moddata: boolean;
  cleared_game_data_dir: boolean;
  summary: string;
}

export interface AppUpdateCheck {
  current_version: string;
  latest_version: string | null;
  update_available: boolean;
  zip_url: string | null;
  sha256sums_url: string | null;
  release_notes: string | null;
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "Size pending";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unitIdx = 0;
  while (value >= 1024 && unitIdx < units.length - 1) {
    value /= 1024;
    unitIdx += 1;
  }
  return `${value.toFixed(unitIdx === 0 ? 0 : 1)} ${units[unitIdx]}`;
}
