import test from "node:test";
import assert from "node:assert/strict";
import manifestData from "../../../../mods-manifest.json" with { type: "json" };
import curatedMatchVectors from "../../../../crates/gw1-assets/tests/golden/curated_match_vectors.json" with { type: "json" };
import { getNextRovingIndex } from "./a11y";
import { ConfigSaveQueue } from "./configQueue";
import { mockBackend } from "./mockBackend";
import { parseMarkdownBlocks } from "./markdown";
import {
  autoSortProfileEntries,
  collectAutoSetupAssetIds,
  computeModFilterCounts,
  countPendingModSyncs,
  defaultProfileIdForMode,
  filterAndSortMods,
  formatCategoryLabel,
  formatDuration,
  formatShortSha,
  formatWin32ExitCode,
  getExternalSourceLabel,
  isAccessViolationExitCode,
  isBuiltinProfileId,
  isExternalHeavyMod,
  LAWN_GREEN_ACCENT,
  matchCuratedModByFilename,
  reorderEnabledModIds,
  resolveAccentForeground,
  resolveConflictNames,
  resolveEffectiveAccent,
  resolveModToggleAction,
  shouldShowLkgRollbackBanner
} from "./rules";
import { formatBytes } from "./types";

test("formatBytes handles zero, bytes, KB, MB, and GB cleanly", () => {
  assert.equal(formatBytes(0), "Size pending");
  assert.equal(formatBytes(512), "512 B");
  assert.equal(formatBytes(43541), "42.5 KB");
  assert.equal(formatBytes(186272419), "177.6 MB");
  assert.equal(formatBytes(1073741824), "1.0 GB");
});

test("formatDuration and formatShortSha produce crisp tabular labels", () => {
  assert.equal(formatDuration(45), "45s");
  assert.equal(formatDuration(120), "2m");
  assert.equal(formatDuration(642), "10m 42s");
  assert.equal(formatShortSha("bundled"), "Bundled");
  assert.equal(formatShortSha("pending_staging"), "Pending release hash");
  assert.equal(
    formatShortSha("f6da334a9ddd0d30c9162c1b96688c179c3cd709e7495e76ae7ebf33d54b986f"),
    "f6da334a…986f"
  );
  assert.equal(formatCategoryLabel("qol"), "QoL");
  assert.equal(formatCategoryLabel("visuals"), "Visuals");
  assert.equal(formatCategoryLabel("audio"), "Audio");
});

test("filterAndSortMods puts enabled mods in load_order ahead of disabled mods", () => {
  const boot = mockBackend.getBootstrap();
  assert.deepEqual(
    boot.profiles.map((p) => p.id),
    ["official-safe", "private"]
  );
  const privateProfile = boot.profiles.find((p) => p.id === "private") ?? null;
  assert.ok(privateProfile);

  const enabledRows = filterAndSortMods(boot.mods, privateProfile, "enabled", "");
  assert.equal(enabledRows.length, 29);
  assert.equal(enabledRows[0].mod.id, "gw1-faster-loading");
  assert.equal(enabledRows[enabledRows.length - 1].mod.id, "did-my-mods-load");
  assert.equal(
    enabledRows.some((r) => r.mod.id === "gw2-abilities-in-gw1"),
    false
  );
  assert.equal(
    enabledRows.some((r) => r.mod.id === "pvz-gw1-graveyard-ops"),
    false
  );

  const bloomRows = filterAndSortMods(boot.mods, privateProfile, "core", "bloom");
  assert.equal(bloomRows.length, 1);
  assert.equal(bloomRows[0].mod.id, "fresh-bloom");
  assert.equal(bloomRows[0].mod.tier, "core");
  assert.equal(bloomRows[0].mod.installed, true);
  assert.equal(bloomRows[0].mod.fbmod_version, 5);
  assert.equal(isExternalHeavyMod(bloomRows[0].mod), false);
  assert.equal(getExternalSourceLabel(bloomRows[0].mod.external_url), "Nexus Mods");
});

test("matchCuratedModByFilename matches only exact canonical or legacy filenames", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(matchCuratedModByFilename("FreshBloom.zip", boot.mods)?.id, "fresh-bloom");
  assert.equal(
    matchCuratedModByFilename("GW1_fasterloadingtimes.fbmod", boot.mods)?.id,
    "gw1-faster-loading"
  );
  assert.equal(
    matchCuratedModByFilename("pvz-gw1-graveyard-ops-v1.1.fbmod", boot.mods)?.id,
    "pvz-gw1-graveyard-ops"
  );
  assert.equal(
    matchCuratedModByFilename("Fresh-Bloom Remastered-13-1-0-4-1710000000.zip", boot.mods),
    null
  );
  assert.equal(matchCuratedModByFilename("UnlockAll.fbmod", boot.mods), null);
  assert.equal(matchCuratedModByFilename("CompletelyCustomCommunityMod.fbmod", boot.mods), null);
});

test("shared Rust/TS golden vectors keep curated-mod filename matching in sync", () => {
  const curatedStubs = curatedMatchVectors.curated_mods.map((entry) => ({
    id: entry.id,
    name: entry.id,
    version: "1.0",
    tier: "core" as const,
    category: "utility",
    format: "fbmod",
    fbmod_version: 5,
    source_relpath: entry.source_relpath,
    size_bytes: 1024,
    sha256: "pending_staging",
    download_policy: "manual" as const,
    installed: false,
    update_available: false,
    local_import: false,
    opt_in_mutator: false,
    description: "",
    external_url: null,
    guardrails: {
      warn_in_modes: [],
      conflicts_with: [],
      requires_tools: [],
      warning_message: null,
      runtime_notes: []
    },
    touched_assets: []
  }));

  for (const testCase of curatedMatchVectors.cases) {
    const matched = matchCuratedModByFilename(testCase.filename, curatedStubs);
    assert.equal(
      matched?.id ?? null,
      testCase.expected_id,
      `golden mismatch for ${testCase.filename}`
    );
  }
});

test("evaluateGuardrails allows private modes cleanly and warns on Official EA risks or EBX/lighting conflicts", () => {
  // Default 2-preset setup produces zero warnings/critical findings in their own modes
  assert.deepEqual(mockBackend.evaluateGuardrails("offline_ai", "private"), []);
  assert.deepEqual(mockBackend.evaluateGuardrails("gardengate", "private"), []);
  assert.deepEqual(mockBackend.evaluateGuardrails("cypress", "private"), []);
  assert.deepEqual(mockBackend.evaluateGuardrails("official_ea", "official-safe"), []);

  // Launching the Private preset under Official EA flags PrivatePlay and Unlock All Achievements
  const officialFindings = mockBackend.evaluateGuardrails("official_ea", "private");
  assert.ok(
    officialFindings.some(
      (f) => f.severity === "critical" && f.affected_mod_ids.includes("gw1-privateplay-ai")
    )
  );
  assert.ok(
    officialFindings.some(
      (f) => f.severity === "critical" && f.affected_mod_ids.includes("unlock-all-achievements")
    )
  );

  // Enabling GW2 Abilities or Graveyard Ops alongside PrivatePlay triggers declared Server::update crash conflicts
  mockBackend.toggleProfileMod("private", "gw2-abilities-in-gw1", true);
  mockBackend.toggleProfileMod("private", "pvz-gw1-graveyard-ops", true);
  const ebxConflicts = mockBackend.evaluateGuardrails("offline_ai", "private");
  assert.ok(
    ebxConflicts.some(
      (f) =>
        f.code.startsWith("declared_conflict:") &&
        f.affected_mod_ids.includes("gw1-privateplay-ai") &&
        f.affected_mod_ids.includes("gw2-abilities-in-gw1")
    )
  );
  assert.ok(
    ebxConflicts.some(
      (f) =>
        f.code.startsWith("declared_conflict:") &&
        f.affected_mod_ids.includes("gw1-privateplay-ai") &&
        f.affected_mod_ids.includes("pvz-gw1-graveyard-ops")
    )
  );
  mockBackend.toggleProfileMod("private", "gw2-abilities-in-gw1", false);
  mockBackend.toggleProfileMod("private", "pvz-gw1-graveyard-ops", false);

  // Enabling Night Maps alongside Fresh-Bloom triggers a declared lighting conflict
  mockBackend.toggleProfileMod("private", "pvz-gw1-night-maps", true);
  const conflictFindings = mockBackend.evaluateGuardrails("cypress", "private");
  assert.ok(
    conflictFindings.some(
      (f) =>
        f.code.startsWith("declared_conflict:") &&
        f.affected_mod_ids.includes("fresh-bloom") &&
        f.affected_mod_ids.includes("pvz-gw1-night-maps")
    )
  );
  mockBackend.toggleProfileMod("private", "pvz-gw1-night-maps", false);
});

test("rollbackLkg restores enabled mod list for private profile", () => {
  mockBackend.toggleProfileMod("private", "ultrawide-hud-fix", true);
  const restored = mockBackend.rollbackLkg("private");
  assert.ok(restored);
  const bootAfter = mockBackend.getBootstrap();
  const privateProfile = bootAfter.profiles.find((p) => p.id === "private");
  assert.ok(privateProfile);
  const enabledIds = privateProfile.mods
    .filter((m) => m.enabled)
    .map((m) => m.mod_id)
    .sort();
  assert.equal(enabledIds.length, 29);
  assert.ok(enabledIds.includes("gw1-privateplay-ai"));
  assert.ok(enabledIds.includes("did-my-mods-load"));
});

test("resetProfileModsToDefaults restores canonical defaults and isolates the other preset", () => {
  // Mutate both Official and Private
  mockBackend.toggleProfileMod("official-safe", "ultrawide-hud-fix", true);
  mockBackend.toggleProfileMod("private", "debug-menu", true);
  mockBackend.toggleProfileMod("private", "gw1-faster-loading", false);

  // Reset Private -> Official keeps its custom edit
  const resetPrivate = mockBackend.resetProfileModsToDefaults("private");
  const resetPrivateIds = resetPrivate.mods.filter((m) => m.enabled).map((m) => m.mod_id);
  assert.equal(resetPrivateIds.length, 29);
  assert.ok(resetPrivateIds.includes("gw1-polish-patch"));
  assert.ok(!resetPrivateIds.includes("debug-menu"));
  const bootMid = mockBackend.getBootstrap();
  const officialMid = bootMid.profiles.find((p) => p.id === "official-safe");
  assert.ok(officialMid?.mods.some((m) => m.mod_id === "ultrawide-hud-fix" && m.enabled));

  // Reset Official -> restores exact 25 defaults
  const resetOfficial = mockBackend.resetProfileModsToDefaults("official-safe");
  const resetOfficialIds = resetOfficial.mods.filter((m) => m.enabled).map((m) => m.mod_id);
  assert.equal(resetOfficialIds.length, 25);
  assert.ok(resetOfficialIds.includes("global-matchmaking"));
  assert.ok(resetOfficialIds.includes("night-time-menu"));
  assert.ok(!resetOfficialIds.includes("ultrawide-hud-fix"));
});

test("offline presets stay on 8 safe Garden Ops maps while server presets cover all GW1 modes", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.offline_presets.length, 8);
  assert.equal(boot.server_presets.length, 18);
  assert.equal(boot.config.offline_ai.preset_id, "ops-garden-center");
  assert.equal(
    boot.config.offline_ai.level_path,
    "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet"
  );
  for (const preset of boot.offline_presets) {
    assert.ok(preset.level_path.startsWith("_pvz/Levels/"), preset.level_path);
    assert.ok(preset.layer_inclusion.includes("GameMode=Coop"), preset.layer_inclusion);
  }
  assert.ok(boot.server_presets.some((p) => p.layer_inclusion.includes("TeamDeathMatch0")));
  assert.equal(
    boot.server_presets.some((p) => p.layer_inclusion.includes("TeamDeathmatch0")),
    false
  );
  assert.ok(boot.server_presets.some((p) => p.layer_inclusion.includes("Domination0")));
  assert.ok(boot.server_presets.some((p) => p.layer_inclusion.includes("RushLarge0")));
  assert.equal(boot.config.gardengate.enable_map_loader, true);
  assert.equal(boot.config.cypress.enable_map_loader, true);
  assert.equal(boot.config.gardengate.max_players, 24);
  assert.equal(boot.config.cypress.max_players, 24);
  assert.equal(boot.config.mode_profiles.map.official_ea, "official-safe");
  assert.equal(boot.config.mode_profiles.map.offline_ai, "private");
  assert.equal(boot.config.mode_profiles.map.gardengate, "private");
  assert.equal(boot.config.mode_profiles.map.cypress, "private");
});

test("collectAutoSetupAssetIds skips manual default-off mods and downloads only missing/outdated auto_on_setup assets", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.config.auto_restart_ea_service_uac, false);
  assert.ok(boot.tools.some((t) => t.id === "frosty-gw1-sdk" && t.download_policy === "bundled"));
  assert.equal(boot.mods.find((m) => m.id === "pvz-gw1-graveyard-ops")?.download_policy, "manual");
  assert.equal(boot.mods.find((m) => m.id === "gw2-abilities-in-gw1")?.download_policy, "manual");
  assert.equal(
    boot.mods.find((m) => m.id === "gw2-abilities-in-gw1")?.source_relpath,
    "mods/core/gw2-abilities-in-gw1.fbmod"
  );
  assert.equal(
    boot.mods.find((m) => m.id === "pvz-gw1-graveyard-ops")?.source_relpath,
    "mods/core/pvz-gw1-graveyard-ops.fbmod"
  );

  // Up-to-date local Core Pack mods require zero downloads
  assert.deepEqual(collectAutoSetupAssetIds(boot.mods, boot.tools), []);
  assert.deepEqual(countPendingModSyncs(boot.mods), { missing: 0, outdated: 0, total: 0 });

  // Missing auto_on_setup & outdated auto_on_setup are selected; missing/outdated manual mods are skipped
  const mods = boot.mods.map((m) => {
    if (m.id === "gw1-faster-loading") return { ...m, installed: false, update_available: false };
    if (m.id === "fresh-bloom") return { ...m, installed: true, update_available: true };
    if (m.id === "pvz-gw1-graveyard-ops")
      return { ...m, installed: false, update_available: false };
    if (m.id === "debug-menu") return { ...m, installed: true, update_available: true };
    return m;
  });
  const tools = boot.tools.map((t) =>
    t.id === "gardengate-gw1" ? { ...t, installed: false, download_policy: "auto_on_setup" } : t
  );
  assert.deepEqual(collectAutoSetupAssetIds(mods, tools), [
    "gardengate-gw1",
    "gw1-faster-loading",
    "fresh-bloom"
  ]);
  assert.deepEqual(countPendingModSyncs(mods), { missing: 1, outdated: 1, total: 2 });
});

test("managed Cypress dedicated server starts and stops cleanly in mockBackend", async () => {
  assert.equal(mockBackend.getCypressServerStatus().running, false);
  const started = await mockBackend.startCypressServer(() => {});
  assert.equal(started.running, true);
  assert.ok(started.pid && started.pid > 0);
  assert.equal(started.port, 25201);

  const stopped = await mockBackend.stopCypressServer();
  assert.equal(stopped.running, false);
  assert.equal(stopped.pid, null);
});

test("shouldShowLkgRollbackBanner triggers on early or abnormal exit when LKG exists", () => {
  const boot = mockBackend.getBootstrap();
  const lkg = boot.latest_lkg;
  assert.ok(lkg);

  assert.equal(
    shouldShowLkgRollbackBanner(
      { session_id: "s1", exit_code: 0, duration_secs: 90, qualified_for_lkg: true },
      lkg
    ),
    false
  );
  assert.equal(
    shouldShowLkgRollbackBanner(
      { session_id: "s2", exit_code: -1073741819, duration_secs: 12, qualified_for_lkg: false },
      lkg
    ),
    true
  );
  assert.equal(
    shouldShowLkgRollbackBanner(
      { session_id: "s3", exit_code: 0, duration_secs: 20, qualified_for_lkg: false },
      null
    ),
    false
  );
});

test("autoSortProfileEntries orders layers cleanly and splits Official Safe vs Private defaults", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.mods.length, 87);
  assert.equal(
    boot.mods.some((m) => m.id === "gw2-abilities-in-gw1"),
    true
  );
  assert.equal(
    boot.mods.some((m) => m.id === "ops-expanded-nexus"),
    true
  );

  const official = boot.profiles.find((p) => p.id === "official-safe");
  assert.ok(official);
  assert.equal(official.mods.filter((m) => m.enabled).length, 25);

  const shuffled = [
    { mod_id: "did-my-mods-load", enabled: true, load_order: 0 },
    { mod_id: "higher-quality-soundtrack", enabled: true, load_order: 1 },
    { mod_id: "pro-hud", enabled: true, load_order: 2 },
    { mod_id: "ui-remastered", enabled: true, load_order: 3 },
    { mod_id: "fresh-bloom", enabled: true, load_order: 4 },
    { mod_id: "performance-lighting", enabled: true, load_order: 5 },
    { mod_id: "gw1-privateplay-ai", enabled: true, load_order: 6 },
    { mod_id: "gw1-text-polish-patch", enabled: true, load_order: 7 },
    { mod_id: "gw1-faster-loading", enabled: true, load_order: 8 }
  ];
  const sorted = autoSortProfileEntries(boot.mods, shuffled);
  assert.deepEqual(
    sorted.map((m) => m.mod_id),
    [
      "gw1-faster-loading",
      "gw1-text-polish-patch",
      "gw1-privateplay-ai",
      "performance-lighting",
      "fresh-bloom",
      "ui-remastered",
      "pro-hud",
      "higher-quality-soundtrack",
      "did-my-mods-load"
    ]
  );
});

test("computeModFilterCounts and resolveConflictNames summarize 87 curated mods", () => {
  const boot = mockBackend.getBootstrap();
  const official = boot.profiles.find((p) => p.id === "official-safe") ?? null;
  const counts = computeModFilterCounts(boot.mods, official);
  assert.equal(counts.all, 87);
  assert.equal(counts.core, 87);
  assert.equal(counts.heavy, 0);
  assert.equal(counts.enabled, 25);
  assert.deepEqual(
    resolveConflictNames(["performance-lighting", "pvz-gw1-night-maps"], boot.mods),
    ["Performance Lighting", "PvZ GW1 - Night Maps"]
  );
});

test("resolveEffectiveAccent defaults to Lawn Green and switches cleanly to Windows System accent", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.config.accent, "lawn_green");

  const osBlue = { dark: true, accent_hex: "#0078d4", accent_light_hex: "#60cdff" };
  assert.deepEqual(resolveEffectiveAccent("lawn_green", osBlue, false), {
    color: LAWN_GREEN_ACCENT.hex,
    foreground: "#ffffff"
  });
  assert.deepEqual(resolveEffectiveAccent("lawn_green", osBlue, true), {
    color: LAWN_GREEN_ACCENT.lightHex,
    foreground: "#0b0b0b"
  });
  assert.deepEqual(resolveEffectiveAccent("system", osBlue, false), {
    color: "#0078d4",
    foreground: "#ffffff"
  });
  assert.deepEqual(resolveEffectiveAccent("system", osBlue, true), {
    color: "#60cdff",
    foreground: "#0b0b0b"
  });
  assert.equal(resolveAccentForeground("#c42b1c"), "#ffffff");
  assert.equal(resolveAccentForeground("#ffb900"), "#0b0b0b");
});

test("getNextRovingIndex wraps cleanly for horizontal, vertical, Home, and End keys", () => {
  assert.equal(getNextRovingIndex(0, 4, "ArrowRight"), 1);
  assert.equal(getNextRovingIndex(3, 4, "ArrowRight"), 0);
  assert.equal(getNextRovingIndex(0, 4, "ArrowLeft"), 3);
  assert.equal(getNextRovingIndex(2, 4, "Home"), 0);
  assert.equal(getNextRovingIndex(1, 4, "End"), 3);
  assert.equal(getNextRovingIndex(0, 4, "ArrowDown", "horizontal"), null);
  assert.equal(getNextRovingIndex(0, 4, "ArrowDown", "vertical"), 1);
  assert.equal(getNextRovingIndex(0, 4, "ArrowUp", "vertical"), 3);
  assert.equal(getNextRovingIndex(0, 0, "ArrowRight"), null);
  assert.equal(getNextRovingIndex(1, 4, "Enter"), null);
});

test("reorderEnabledModIds moves enabled mods cleanly across interleaved disabled entries", () => {
  const entries = [
    { mod_id: "mod-a", enabled: true, load_order: 0 },
    { mod_id: "mod-disabled-1", enabled: false, load_order: 1 },
    { mod_id: "mod-b", enabled: true, load_order: 2 },
    { mod_id: "mod-disabled-2", enabled: false, load_order: 3 },
    { mod_id: "mod-c", enabled: true, load_order: 4 }
  ];

  // Moving mod-a down should swap it directly with mod-b (not get stuck behind mod-disabled-1)
  assert.deepEqual(reorderEnabledModIds(entries, "mod-a", 1), [
    "mod-b",
    "mod-a",
    "mod-c",
    "mod-disabled-1",
    "mod-disabled-2"
  ]);
  // Moving mod-c up should swap it directly with mod-b
  assert.deepEqual(reorderEnabledModIds(entries, "mod-c", -1), [
    "mod-a",
    "mod-c",
    "mod-b",
    "mod-disabled-1",
    "mod-disabled-2"
  ]);
  // Out-of-bounds and disabled entries return null
  assert.equal(reorderEnabledModIds(entries, "mod-a", -1), null);
  assert.equal(reorderEnabledModIds(entries, "mod-c", 1), null);
  assert.equal(reorderEnabledModIds(entries, "mod-disabled-1", 1), null);
});

test("ConfigSaveQueue debounces bursts, serializes in-flight saves, flushes immediately, and recovers from errors", async () => {
  const savedCalls: string[] = [];
  const appliedStates: { value: string; isLatest: boolean }[] = [];
  const errors: string[] = [];
  let releaseFirstSave: (() => void) | null = null;
  let failNext = false;

  const queue = new ConfigSaveQueue<string>({
    debounceMs: 25,
    save: async (val) => {
      savedCalls.push(val);
      if (val === "first") {
        await new Promise<void>((resolve) => {
          releaseFirstSave = resolve;
        });
      }
      if (failNext) {
        failNext = false;
        throw new Error("disk busy");
      }
      return val;
    },
    onSaved: (value, isLatest) => {
      appliedStates.push({ value, isLatest });
    },
    onError: (err) => {
      errors.push(String(err));
    }
  });

  // Burst of rapid edits collapses into one save ("first")
  queue.enqueue("draft-1");
  queue.enqueue("draft-2");
  queue.enqueue("first");

  // Wait for debounce to trigger the first save
  await new Promise((resolve) => setTimeout(resolve, 45));
  assert.deepEqual(savedCalls, ["first"]);

  // Enqueue two more updates while "first" is still in flight
  queue.enqueue("second");
  queue.enqueue("third");
  releaseFirstSave?.();

  // Flush waits for both the in-flight "first" and the coalesced "third"
  await queue.flush();
  assert.deepEqual(savedCalls, ["first", "third"]);
  assert.deepEqual(appliedStates, [
    { value: "first", isLatest: false },
    { value: "third", isLatest: true }
  ]);

  // Error on one save notifies onError without stalling subsequent flushes
  failNext = true;
  queue.enqueue("fails");
  await queue.flush();
  assert.equal(errors.length, 1);

  queue.enqueue("recovers");
  await queue.flush();
  assert.equal(savedCalls[savedCalls.length - 1], "recovers");
  assert.deepEqual(appliedStates[appliedStates.length - 1], {
    value: "recovers",
    isLatest: true
  });
  queue.dispose();
});

test("resolveModToggleAction gates uninstalled manual mutators before mutator confirmation", () => {
  assert.equal(
    resolveModToggleAction(
      { installed: false, download_policy: "manual", opt_in_mutator: true },
      true,
      false
    ),
    "needs_manual_download"
  );
  assert.equal(
    resolveModToggleAction(
      { installed: false, download_policy: "external_nexus", opt_in_mutator: true },
      true,
      false
    ),
    "needs_external"
  );
  assert.equal(
    resolveModToggleAction(
      { installed: false, download_policy: "bundled", opt_in_mutator: false },
      true,
      false
    ),
    "needs_bundled"
  );
  assert.equal(
    resolveModToggleAction(
      { installed: true, download_policy: "manual", opt_in_mutator: true },
      true,
      false
    ),
    "needs_mutator_confirm"
  );
  assert.equal(
    resolveModToggleAction(
      { installed: true, download_policy: "manual", opt_in_mutator: true },
      true,
      true
    ),
    "enable"
  );
  assert.equal(
    resolveModToggleAction(
      { installed: false, download_policy: "auto_on_setup", opt_in_mutator: true },
      true,
      false
    ),
    "needs_mutator_confirm"
  );
  assert.equal(
    resolveModToggleAction(
      { installed: false, download_policy: "auto_on_setup", opt_in_mutator: true },
      true,
      true
    ),
    "download_then_enable"
  );
  assert.equal(
    resolveModToggleAction(
      { installed: true, download_policy: "manual", opt_in_mutator: true },
      false,
      false
    ),
    "disable"
  );
});

test("mods-manifest.json maintains 87 curated mods, symmetric conflicts, and complete redistribution metadata", () => {
  assert.equal(manifestData.mods.length, 87);
  assert.equal(manifestData.tools.length, 5);
  const byId = new Map(manifestData.mods.map((m) => [m.id, m]));
  assert.equal(byId.size, manifestData.mods.length);

  for (const mod of manifestData.mods) {
    assert.match(mod.sha256, /^[0-9a-f]{64}$/i, `${mod.id} sha256`);
    assert.ok(mod.size_bytes > 0, `${mod.id} size_bytes > 0`);
    assert.ok(
      ["auto_on_setup", "manual"].includes(mod.download_policy),
      `${mod.id} policy ${mod.download_policy}`
    );
    assert.ok(mod.redistribution?.source, `${mod.id} missing redistribution.source`);
    assert.ok(
      mod.redistribution?.permission_status,
      `${mod.id} missing redistribution.permission_status`
    );

    for (const conflictId of mod.guardrails.conflicts_with ?? []) {
      const other = byId.get(conflictId);
      assert.ok(other, `${mod.id} references unknown conflict ${conflictId}`);
      assert.ok(
        (other.guardrails.conflicts_with ?? []).includes(mod.id),
        `conflict asymmetry between ${mod.id} and ${conflictId}`
      );
    }
  }
});

test("mockBackend reports v1.0.4 app version", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.app_version, "1.0.4");
});

test("formatWin32ExitCode and isAccessViolationExitCode decode NTSTATUS crash codes", () => {
  assert.equal(isAccessViolationExitCode(-1073741819), true);
  assert.equal(isAccessViolationExitCode(0xc0000005), true);
  assert.equal(isAccessViolationExitCode(0), false);
  const decoded = formatWin32ExitCode(-1073741819);
  assert.ok(decoded.includes("0xC0000005"));
  assert.ok(decoded.includes("Access Violation"));
  assert.equal(formatWin32ExitCode(0), "0");
});

test("isBuiltinProfileId and defaultProfileIdForMode protect built-in presets", () => {
  assert.equal(isBuiltinProfileId("official-safe"), true);
  assert.equal(isBuiltinProfileId("private"), true);
  assert.equal(isBuiltinProfileId("custom-night-ops"), false);
  assert.equal(defaultProfileIdForMode("official_ea"), "official-safe");
  assert.equal(defaultProfileIdForMode("offline_ai"), "private");
  assert.equal(defaultProfileIdForMode("gardengate"), "private");
  assert.equal(defaultProfileIdForMode("cypress"), "private");
});

test("mockBackend supports custom preset CRUD, mode assignment, and safe delete fallback", () => {
  assert.throws(() => mockBackend.renameProfile("official-safe", "Nope"));
  assert.throws(() => mockBackend.deleteProfile("private"));

  const created = mockBackend.createProfile("Night Ops", "Evening test preset");
  assert.equal(isBuiltinProfileId(created.id), false);
  assert.equal(created.name, "Night Ops");

  const dup = mockBackend.duplicateProfile("private", "Private Copy");
  assert.equal(dup.mods.filter((m) => m.enabled).length, 29);

  const renamed = mockBackend.renameProfile(created.id, "Night Ops v2", "Updated");
  assert.equal(renamed.name, "Night Ops v2");

  const bound = mockBackend.setModeAndProfile("gardengate", created.id);
  assert.equal(bound.mode_profiles.map.gardengate, created.id);

  const afterDelete = mockBackend.deleteProfile(created.id);
  assert.equal(afterDelete.mode_profiles.map.gardengate, "private");

  mockBackend.deleteProfile(dup.id);
  const boot = mockBackend.getBootstrap();
  assert.deepEqual(
    boot.profiles.map((p) => p.id),
    ["official-safe", "private"]
  );
});

test("mockBackend.uninstallMod deletes local rows and only uninstalls curated files", async () => {
  const localFile = new File(["FROSTY"], "UnlockAll.fbmod");
  const [imported] = await mockBackend.importLocalFile(localFile);
  assert.equal(imported.local_import, true);
  mockBackend.toggleProfileMod("private", imported.id, true);

  const localResult = mockBackend.uninstallMod(imported.id);
  assert.equal(localResult.deleted_row, true);
  const afterLocal = mockBackend.getBootstrap();
  assert.equal(
    afterLocal.mods.some((m) => m.id === imported.id),
    false
  );
  assert.equal(
    afterLocal.profiles.some((p) => p.mods.some((e) => e.mod_id === imported.id)),
    false
  );

  const curatedResult = mockBackend.uninstallMod("gw1-faster-loading");
  assert.equal(curatedResult.deleted_row, false);
  const afterCurated = mockBackend.getBootstrap();
  const curated = afterCurated.mods.find((m) => m.id === "gw1-faster-loading");
  assert.ok(curated);
  assert.equal(curated.installed, false);
  assert.equal(curated.update_available, false);
  assert.equal(
    afterCurated.profiles.some((p) =>
      p.mods.some((e) => e.mod_id === "gw1-faster-loading" && e.enabled)
    ),
    false
  );

  // Restore curated state so subsequent inspections stay clean
  await mockBackend.downloadAsset("gw1-faster-loading", () => {});
  mockBackend.resetProfileModsToDefaults("private");
  mockBackend.resetProfileModsToDefaults("official-safe");
});

test("mockBackend exposes gardengate.log and defaults direct_proxy_mode to false", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.config.gardengate.direct_proxy_mode, false);
  assert.equal(boot.config.cypress.direct_proxy_mode, false);
  const diag = mockBackend.getDiagnostics();
  assert.ok(
    diag.checks.some((c) => c.id === "vcpp_x64" && c.detail.includes("vcruntime140_1.dll"))
  );
  const log = mockBackend.getLogTail("gardengate.log");
  assert.equal(typeof log, "string");
});

test("parseMarkdownBlocks parses release headings, lists, inline code, links, and dividers safely", () => {
  const md = [
    "### Release Highlights",
    "",
    "- **Fix**: Keep `GardenGate_GW1.dll` updated.",
    "- See [Releases](https://github.com/SirDank/LawnLauncher/releases) and ignore [bad](javascript:alert(1)).",
    "",
    "---",
    "",
    "Verify downloads against `SHA256SUMS.txt`."
  ].join("\n");

  const blocks = parseMarkdownBlocks(md);
  assert.deepEqual(
    blocks.map((b) => b.type),
    ["heading", "list", "hr", "paragraph"]
  );
  assert.equal(blocks[0].type, "heading");
  if (blocks[0].type === "heading") {
    assert.equal(blocks[0].level, 3);
    assert.deepEqual(blocks[0].runs, [{ type: "text", text: "Release Highlights" }]);
  }
  assert.equal(blocks[1].type, "list");
  if (blocks[1].type === "list") {
    assert.equal(blocks[1].ordered, false);
    assert.equal(blocks[1].items.length, 2);
    assert.deepEqual(blocks[1].items[0], [
      { type: "strong", text: "Fix" },
      { type: "text", text: ": Keep " },
      { type: "code", text: "GardenGate_GW1.dll" },
      { type: "text", text: " updated." }
    ]);
    assert.equal(
      blocks[1].items[1].some(
        (r) => r.type === "link" && r.href === "https://github.com/SirDank/LawnLauncher/releases"
      ),
      true
    );
    assert.equal(
      blocks[1].items[1].some((r) => r.type === "link" && r.href.startsWith("javascript:")),
      false
    );
  }
});
