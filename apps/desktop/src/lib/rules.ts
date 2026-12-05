import type {
  LaunchSessionOutcome,
  LkgSnapshot,
  ModProfile,
  ModRecord,
  ToolStatusRecord
} from "./types";

export type ModFilterTab = "all" | "core" | "heavy" | "local" | "enabled";

export interface FilteredModRow {
  mod: ModRecord;
  enabled: boolean;
  loadOrder: number;
  enabledIndex: number;
  totalEnabled: number;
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
    return a.mod.name.localeCompare(b.mod.name);
  });
}

/**
 * Collects auto_on_setup Core mods and tools that are not yet installed and already have
 * a staged SHA-256 hash (quietly skipping `pending_staging` entries without false errors).
 */
export function collectAutoSetupAssetIds(
  mods: ModRecord[],
  tools: ToolStatusRecord[]
): string[] {
  const isReadyToFetch = (item: {
    download_policy: string;
    installed: boolean;
    sha256: string;
  }) =>
    item.download_policy === "auto_on_setup" &&
    !item.installed &&
    Boolean(item.sha256) &&
    item.sha256 !== "pending_staging";

  return [...tools.filter(isReadyToFetch).map((t) => t.id), ...mods.filter(isReadyToFetch).map((m) => m.id)];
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

export function formatShortSha(sha256: string): string {
  if (!sha256 || sha256 === "pending_staging") return "Pending release hash";
  if (sha256.length <= 14) return sha256;
  return `${sha256.slice(0, 8)}…${sha256.slice(-4)}`;
}
