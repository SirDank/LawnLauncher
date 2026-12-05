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
 * Collects auto_on_setup assets that are not yet installed and already have
 * a staged SHA-256 hash (skipping `bundled`, `external_nexus`, and `pending_staging`).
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
    item.sha256 !== "pending_staging" &&
    item.sha256 !== "bundled";

  return [
    ...tools.filter(isReadyToFetch).map((t) => t.id),
    ...mods.filter(isReadyToFetch).map((m) => m.id)
  ];
}

export function isExternalHeavyMod(mod: ModRecord): boolean {
  return (
    mod.download_policy === "external_nexus" ||
    (mod.tier === "heavy" && !mod.installed && Boolean(mod.external_url))
  );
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
  const withoutExt = value
    .trim()
    .replace(/\.(fbmod|zip|rar|7z)$/i, "")
    .replace(/[-_\s]+v?\d+(?:[._-]\d+)*(?:[a-z])?(?:[-_\s]+\d{6,})?$/i, "");
  return withoutExt.toLowerCase().replace(/[^a-z0-9]/g, "");
}

/**
 * Matches a downloaded mod filename (such as a Nexus Mods archive or `.fbmod`)
 * to its curated card so imports update the existing card cleanly without duplicates.
 */
export function matchCuratedModByFilename(
  filename: string,
  mods: ModRecord[]
): ModRecord | null {
  const stemNorm = normalizeModToken(filename);
  const rawNorm = filename
    .trim()
    .replace(/\.(fbmod|zip|rar|7z)$/i, "")
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "");
  if (!stemNorm && !rawNorm) return null;

  const curated = mods.filter((m) => !m.local_import && m.tier !== "local");

  // Stage 1: Exact normalized match against source filename, id, or name
  for (const mod of curated) {
    const relName = mod.source_relpath.split("/").pop() ?? mod.source_relpath;
    const candidates = [
      normalizeModToken(relName),
      normalizeModToken(mod.id),
      normalizeModToken(mod.name)
    ].filter((c) => c.length >= 4);

    if (candidates.some((c) => c === stemNorm || c === rawNorm)) {
      return mod;
    }
  }

  // Stage 2: Substring match for Nexus versioned filenames (e.g. "Fresh-Bloom Remastered-13-1-0-4.zip")
  let best: { mod: ModRecord; score: number } | null = null;
  for (const mod of curated) {
    const relName = mod.source_relpath.split("/").pop() ?? mod.source_relpath;
    const candidates = [
      normalizeModToken(relName),
      normalizeModToken(mod.id),
      normalizeModToken(mod.name)
    ].filter((c) => c.length >= 5);

    for (const c of candidates) {
      if (rawNorm.includes(c) || (stemNorm.length >= 5 && c.includes(stemNorm))) {
        if (!best || c.length > best.score) {
          best = { mod, score: c.length };
        }
      }
    }
  }

  return best?.mod ?? null;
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
  if (sha256 === "bundled") return "Bundled";
  if (!sha256 || sha256 === "pending_staging") return "Pending release hash";
  if (sha256.length <= 14) return sha256;
  return `${sha256.slice(0, 8)}…${sha256.slice(-4)}`;
}
