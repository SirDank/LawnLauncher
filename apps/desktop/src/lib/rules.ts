import type {
  AccentPreference,
  LaunchSessionOutcome,
  LkgSnapshot,
  ModProfile,
  ModRecord,
  OsThemePayload,
  ProfileModEntry,
  ToolStatusRecord
} from "./types";

export const LAWN_GREEN_ACCENT = {
  hex: "#107c10",
  lightHex: "#6ccb5f"
} as const;

export const BUILTIN_PROFILE_IDS = ["official-safe", "private"] as const;

export function isBuiltinProfileId(profileId: string): boolean {
  return (BUILTIN_PROFILE_IDS as readonly string[]).includes(profileId);
}

export function defaultProfileIdForMode(mode: string): string {
  return mode === "official_ea" ? "official-safe" : "private";
}

export const LEGACY_CORE_MOD_RENAMES: Record<string, string> = {
  "gw2-abilities-in-gw1-v3.fbmod": "gw2-abilities-in-gw1.fbmod",
  "pvz-gw1-graveyard-ops-v1.1.fbmod": "pvz-gw1-graveyard-ops.fbmod"
};

export type ModFilterTab = "all" | "core" | "heavy" | "local" | "enabled";

export interface FilteredModRow {
  mod: ModRecord;
  enabled: boolean;
  loadOrder: number;
  enabledIndex: number;
  totalEnabled: number;
}

const MOD_SUB_RANK: Record<string, number> = {
  "gw1-faster-loading": 0,
  "global-matchmaking": 1,
  "gw1-text-polish-patch": 2,
  "gw1-privateplay-ai": 0,
  "performance-lighting": 1,
  "pvz-gw1-night-maps": 2,
  "fresh-bloom": 3,
  "ui-remastered": 4
};

/**
 * Computes recommended Frosty compile load-order priority (lower loads earlier; later wins):
 * QoL/Network (0) -> Gamemode/Gameplay (1) -> Local Imports (2) -> Visuals/UI/Audio (3) ->
 * Opt-in Mutators/Utility (4) -> Diagnostics Last (5).
 */
export function getModLoadRank(mod: ModRecord): [number, number] {
  const cat = mod.category.toLowerCase();
  let layer = 0;
  if (cat === "diagnostic" || mod.id === "did-my-mods-load") {
    layer = 5;
  } else if (mod.opt_in_mutator || cat === "utility") {
    layer = 4;
  } else if (cat === "visuals" || cat === "audio") {
    layer = 3;
  } else if (mod.local_import || mod.tier === "local" || cat === "local") {
    layer = 2;
  } else if (cat === "gamemode" || cat === "gameplay") {
    layer = 1;
  }
  const subRank = MOD_SUB_RANK[mod.id] ?? (cat === "audio" ? 11 : 10);
  return [layer, subRank];
}

export function autoSortProfileEntries(
  mods: ModRecord[],
  entries: ProfileModEntry[]
): ProfileModEntry[] {
  const modMap = new Map(mods.map((m) => [m.id, m]));
  return [...entries]
    .sort((a, b) => {
      if (a.enabled !== b.enabled) return a.enabled ? -1 : 1;
      const ma = modMap.get(a.mod_id);
      const mb = modMap.get(b.mod_id);
      const [la, sa] = ma ? getModLoadRank(ma) : [6, 99];
      const [lb, sb] = mb ? getModLoadRank(mb) : [6, 99];
      if (la !== lb) return la - lb;
      if (sa !== sb) return sa - sb;
      return (ma?.name ?? a.mod_id).localeCompare(mb?.name ?? b.mod_id);
    })
    .map((entry, idx) => ({ ...entry, load_order: idx }));
}

/**
 * Moves an enabled mod one slot earlier (`-1`) or later (`+1`) strictly among
 * enabled mods, returning the full ordered mod ID list (enabled mods followed
 * by disabled mods) or `null` when the move is out of bounds.
 */
export function reorderEnabledModIds(
  entries: ProfileModEntry[],
  modId: string,
  direction: -1 | 1
): string[] | null {
  const sorted = [...entries].sort((a, b) => a.load_order - b.load_order);
  const enabled = sorted.filter((e) => e.enabled).map((e) => e.mod_id);
  const disabled = sorted.filter((e) => !e.enabled).map((e) => e.mod_id);

  const idx = enabled.indexOf(modId);
  if (idx < 0) return null;
  const target = idx + direction;
  if (target < 0 || target >= enabled.length) return null;

  [enabled[idx], enabled[target]] = [enabled[target], enabled[idx]];
  return [...enabled, ...disabled];
}

export function filterAndSortMods(
  mods: ModRecord[],
  profile: ModProfile | null,
  filter: ModFilterTab,
  query: string
): FilteredModRow[] {
  const entryMap = new Map(profile?.mods.map((e) => [e.mod_id, e]) ?? []);
  const enabledOrdered = (profile?.mods ?? [])
    .filter((e) => e.enabled)
    .sort((a, b) => a.load_order - b.load_order)
    .map((e) => e.mod_id);

  const enabledPosMap = new Map(enabledOrdered.map((id, i) => [id, i]));
  const q = query.trim().toLowerCase();

  const rows: FilteredModRow[] = mods
    .map((mod) => {
      const entry = entryMap.get(mod.id);
      const enabled = Boolean(entry?.enabled);
      return {
        mod,
        enabled,
        loadOrder: entry?.load_order ?? 9999,
        enabledIndex: enabledPosMap.get(mod.id) ?? -1,
        totalEnabled: enabledOrdered.length
      };
    })
    .filter((row) => {
      if (filter === "core" && row.mod.tier !== "core") return false;
      if (filter === "heavy" && row.mod.tier !== "heavy") return false;
      if (filter === "local" && !row.mod.local_import && row.mod.tier !== "local") return false;
      if (filter === "enabled" && !row.enabled) return false;
      if (q) {
        const hay =
          `${row.mod.name} ${row.mod.category} ${row.mod.description} ${row.mod.version} ${row.mod.id}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

  return rows.sort((a, b) => {
    if (a.enabled !== b.enabled) return a.enabled ? -1 : 1;
    if (a.enabled && b.enabled) return a.loadOrder - b.loadOrder;
    if (a.mod.installed !== b.mod.installed) return a.mod.installed ? -1 : 1;
    if (a.mod.opt_in_mutator !== b.mod.opt_in_mutator) {
      return a.mod.opt_in_mutator ? 1 : -1;
    }
    const [la, sa] = getModLoadRank(a.mod);
    const [lb, sb] = getModLoadRank(b.mod);
    if (la !== lb) return la - lb;
    if (sa !== sb) return sa - sb;
    return a.mod.name.localeCompare(b.mod.name);
  });
}

const SHA256_HEX_RE = /^[0-9a-fA-F]{64}$/;

/**
 * Collects auto_on_setup assets that are either missing locally or outdated (SHA-256 mismatch)
 * and have a valid 64-char SHA-256 hash in the manifest.
 */
export function collectAutoSetupAssetIds(mods: ModRecord[], tools: ToolStatusRecord[]): string[] {
  const toolNeedsFetch = (item: ToolStatusRecord) =>
    item.download_policy === "auto_on_setup" &&
    !item.installed &&
    SHA256_HEX_RE.test(item.sha256.trim());

  const modNeedsFetch = (item: ModRecord) =>
    item.download_policy === "auto_on_setup" &&
    (!item.installed || Boolean(item.update_available)) &&
    SHA256_HEX_RE.test(item.sha256.trim());

  return [
    ...tools.filter(toolNeedsFetch).map((t) => t.id),
    ...mods.filter(modNeedsFetch).map((m) => m.id)
  ];
}

export function countPendingModSyncs(mods: ModRecord[]): {
  missing: number;
  outdated: number;
  total: number;
} {
  let missing = 0;
  let outdated = 0;
  for (const m of mods) {
    if (m.download_policy !== "auto_on_setup") continue;
    if (!SHA256_HEX_RE.test(m.sha256.trim())) continue;
    if (!m.installed) missing += 1;
    else if (m.update_available) outdated += 1;
  }
  return { missing, outdated, total: missing + outdated };
}

export function isExternalHeavyMod(mod: ModRecord): boolean {
  return (
    mod.download_policy === "external_nexus" ||
    (mod.tier === "heavy" && !mod.installed && Boolean(mod.external_url))
  );
}

export type ModToggleAction =
  | "disable"
  | "needs_external"
  | "needs_bundled"
  | "needs_manual_download"
  | "needs_mutator_confirm"
  | "download_then_enable"
  | "enable";

/**
 * Determines the exact next action when toggling a mod in a profile.
 * Checks missing external/bundled/manual installation gates BEFORE opening
 * the opt-in mutator dialog so uninstalled manual mutators prompt Download first.
 */
export function resolveModToggleAction(
  mod: Pick<ModRecord, "installed" | "download_policy" | "opt_in_mutator">,
  enabled: boolean,
  confirmedMutator = false
): ModToggleAction {
  if (!enabled) return "disable";

  if (!mod.installed) {
    if (mod.download_policy === "external_nexus") return "needs_external";
    if (mod.download_policy === "bundled") return "needs_bundled";
    if (mod.download_policy === "manual") return "needs_manual_download";
  }

  if (mod.opt_in_mutator && !confirmedMutator) {
    return "needs_mutator_confirm";
  }

  if (
    !mod.installed &&
    (mod.download_policy === "auto_on_setup" || mod.download_policy === "on_enable")
  ) {
    return "download_then_enable";
  }

  return "enable";
}

export function getExternalSourceLabel(url: string | null | undefined): string {
  if (!url) return "Download Page";
  const lower = url.toLowerCase();
  if (lower.includes("nexusmods.com")) return "Nexus Mods";
  if (lower.includes("gamebanana.com")) return "GameBanana";
  if (lower.includes("github.com")) return "GitHub";
  return "Download Page";
}

export function normalizeModToken(value: string): string {
  const withoutExt = value.trim().replace(/\.(fbmod|zip|rar|7z)$/i, "");
  return withoutExt.toLowerCase().replace(/[^a-z0-9]/g, "");
}

/**
 * Matches a local mod filename strictly against a curated card's exact normalized canonical
 * filename stem (including known legacy v1.0.0/v1.0.1 filenames). Never performs loose
 * substring or title matching so similarly named custom mods import separately.
 */
export function matchCuratedModByFilename(filename: string, mods: ModRecord[]): ModRecord | null {
  const stemNorm = normalizeModToken(filename);
  if (!stemNorm) return null;

  const curated = mods.filter((m) => !m.local_import && m.tier !== "local");

  for (const mod of curated) {
    const relName = mod.source_relpath.split("/").pop() ?? mod.source_relpath;
    if (normalizeModToken(relName) === stemNorm) {
      return mod;
    }
    for (const [legacyName, staticName] of Object.entries(LEGACY_CORE_MOD_RENAMES)) {
      if (
        staticName.toLowerCase() === relName.toLowerCase() &&
        normalizeModToken(legacyName) === stemNorm
      ) {
        return mod;
      }
    }
  }

  return null;
}

/**
 * Shows the automatic LKG Crash Rollback banner when a session exited abnormally or under 45s
 * (`!qualified_for_lkg`) and a Last-Known-Good snapshot exists for the active profile.
 */
export function shouldShowLkgRollbackBanner(
  outcome: LaunchSessionOutcome | null,
  latestLkg: LkgSnapshot | null
): boolean {
  if (!outcome || !latestLkg) return false;
  return !outcome.qualified_for_lkg && (outcome.exit_code !== 0 || outcome.duration_secs < 45);
}

export function formatCategoryLabel(category: string): string {
  switch (category.toLowerCase()) {
    case "qol":
      return "QoL";
    case "gamemode":
      return "Gamemode";
    case "gameplay":
      return "Gameplay";
    case "visuals":
      return "Visuals";
    case "audio":
      return "Audio";
    case "diagnostic":
      return "Diagnostic";
    case "utility":
      return "Utility";
    case "local":
      return "Local";
    default:
      return category;
  }
}

export function formatDuration(seconds: number): string {
  if (seconds < 60) return `${seconds}s`;
  const mins = Math.floor(seconds / 60);
  const rem = seconds % 60;
  return rem === 0 ? `${mins}m` : `${mins}m ${rem}s`;
}

const WIN32_EXIT_LABELS: Record<number, string> = {
  0xc0000005: "Access Violation",
  0xc000007b: "Invalid Image Format",
  0xc0000135: "DLL Not Found",
  0xc0000142: "DLL Init Failed",
  0xc0000409: "Stack Buffer Overrun",
  0x80000003: "Breakpoint",
  0xc00000fd: "Stack Overflow"
};

export function isAccessViolationExitCode(code: number | null | undefined): boolean {
  if (code === null || code === undefined) return false;
  return code >>> 0 === 0xc0000005;
}

export function formatWin32ExitCode(code: number | null | undefined): string {
  if (code === null || code === undefined) return "";
  if (code >= 0 && code < 256) return `${code}`;
  const unsigned = code >>> 0;
  const hex = `0x${unsigned.toString(16).toUpperCase().padStart(8, "0")}`;
  const label = WIN32_EXIT_LABELS[unsigned];
  return label ? `${code} (${hex} · ${label})` : `${code} (${hex})`;
}

export function formatShortSha(sha256: string): string {
  if (sha256 === "bundled") return "Bundled";
  if (!sha256 || sha256 === "pending_staging") return "Pending release hash";
  if (sha256.length <= 14) return sha256;
  return `${sha256.slice(0, 8)}…${sha256.slice(-4)}`;
}

export function computeModFilterCounts(
  mods: ModRecord[],
  profile: ModProfile | null
): Record<ModFilterTab, number> {
  const enabledIds = new Set((profile?.mods ?? []).filter((e) => e.enabled).map((e) => e.mod_id));
  let enabled = 0;
  let core = 0;
  let heavy = 0;
  let local = 0;
  for (const m of mods) {
    if (enabledIds.has(m.id)) enabled += 1;
    if (m.tier === "core") core += 1;
    if (m.tier === "heavy") heavy += 1;
    if (m.local_import || m.tier === "local") local += 1;
  }
  return { all: mods.length, enabled, core, heavy, local };
}

export function resolveConflictNames(ids: string[], mods: ModRecord[]): string[] {
  if (ids.length === 0) return [];
  const nameMap = new Map(mods.map((m) => [m.id, m.name]));
  return ids.map((id) => nameMap.get(id) ?? id);
}

export function resolveAccentForeground(hex: string): "#ffffff" | "#0b0b0b" {
  const clean = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return "#ffffff";
  const toLinear = (channel: number) => {
    const s = channel / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  const r = toLinear(parseInt(clean.slice(0, 2), 16));
  const g = toLinear(parseInt(clean.slice(2, 4), 16));
  const b = toLinear(parseInt(clean.slice(4, 6), 16));
  const luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return luminance > 0.36 ? "#0b0b0b" : "#ffffff";
}

export function resolveEffectiveAccent(
  preference: AccentPreference,
  osTheme: OsThemePayload,
  dark: boolean
): { color: string; foreground: string } {
  const color =
    preference === "system"
      ? dark
        ? osTheme.accent_light_hex
        : osTheme.accent_hex
      : dark
        ? LAWN_GREEN_ACCENT.lightHex
        : LAWN_GREEN_ACCENT.hex;
  return {
    color,
    foreground: resolveAccentForeground(color)
  };
}
