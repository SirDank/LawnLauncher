import test from "node:test";
import assert from "node:assert/strict";
import { mockBackend } from "./mockBackend";
import {
  autoSortProfileEntries,
  collectAutoSetupAssetIds,
  filterAndSortMods,
  formatCategoryLabel,
  formatDuration,
  formatShortSha,
  getExternalSourceLabel,
  isExternalHeavyMod,
  matchCuratedModByFilename,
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
});

test("filterAndSortMods puts enabled mods in load_order ahead of disabled mods", () => {
  const boot = mockBackend.getBootstrap();
  const offlineProfile = boot.profiles.find((p) => p.id === "offline-ai") ?? null;
  assert.ok(offlineProfile);

  const enabledRows = filterAndSortMods(boot.mods, offlineProfile, "enabled", "");
  assert.equal(enabledRows.length, 3);
  assert.equal(enabledRows[0].mod.id, "gw1-faster-loading");
  assert.equal(enabledRows[1].mod.id, "gw1-privateplay-ai");
  assert.equal(enabledRows[2].mod.id, "did-my-mods-load");

  const heavyRows = filterAndSortMods(boot.mods, offlineProfile, "heavy", "bloom");
  assert.equal(heavyRows.length, 1);
  assert.equal(heavyRows[0].mod.id, "fresh-bloom");
  assert.equal(heavyRows[0].mod.fbmod_version, 5);
  assert.equal(isExternalHeavyMod(heavyRows[0].mod), true);
  assert.equal(getExternalSourceLabel(heavyRows[0].mod.external_url), "Nexus Mods");
});

test("matchCuratedModByFilename matches Nexus and GameBanana archives into curated cards", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(
    matchCuratedModByFilename("Fresh-Bloom Remastered-13-1-0-4-1710000000.zip", boot.mods)?.id,
    "fresh-bloom"
  );
  assert.equal(
    matchCuratedModByFilename("UI Remastered v1.0F.fbmod", boot.mods)?.id,
    "ui-remastered"
  );
  assert.equal(
    matchCuratedModByFilename("pvz-gw1-graveyard-ops-v1.1.7z", boot.mods)?.id,
    "pvz-gw1-graveyard-ops"
  );
  assert.equal(matchCuratedModByFilename("CompletelyCustomCommunityMod.fbmod", boot.mods), null);
});

test("evaluateGuardrails flags MP-Lock critical risk on Official EA and conflicts cleanly", () => {
  const findings = mockBackend.evaluateGuardrails("official_ea", "gardengate-coop");
  assert.ok(findings.some((f) => f.severity === "critical" && f.affected_mod_ids.includes("gw2-abilities-in-gw1")));

  mockBackend.toggleProfileMod("cypress-host", "fresh-bloom", true);
  const conflictFindings = mockBackend.evaluateGuardrails("cypress", "cypress-host");
  assert.ok(
    conflictFindings.some(
      (f) =>
        f.code.startsWith("declared_conflict:") &&
        f.affected_mod_ids.includes("fresh-bloom") &&
        f.affected_mod_ids.includes("pvz-gw1-night-maps")
    )
  );
  mockBackend.toggleProfileMod("cypress-host", "fresh-bloom", false);
});

test("rollbackLkg restores enabled mod list for offline-ai profile", () => {
  mockBackend.toggleProfileMod("offline-ai", "ultrawide-hud-fix", true);
  const restored = mockBackend.rollbackLkg("offline-ai");
  assert.ok(restored);
  const bootAfter = mockBackend.getBootstrap();
  const offline = bootAfter.profiles.find((p) => p.id === "offline-ai");
  assert.ok(offline);
  const enabledIds = offline.mods.filter((m) => m.enabled).map((m) => m.mod_id).sort();
  assert.deepEqual(enabledIds, ["gw1-faster-loading", "gw1-privateplay-ai"]);
});

test("offline presets use verified GW1 _pvz/Levels paths and GameMode inclusion layers", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.offline_presets.length, 12);
  assert.equal(boot.config.offline_ai.preset_id, "ops-garden-center");
  assert.equal(
    boot.config.offline_ai.level_path,
    "_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet"
  );
  for (const preset of boot.offline_presets) {
    assert.ok(preset.level_path.startsWith("_pvz/Levels/"), preset.level_path);
    assert.ok(preset.layer_inclusion.includes("GameMode="), preset.layer_inclusion);
  }
});

test("collectAutoSetupAssetIds skips bundled and external_nexus entries while including staged auto_on_setup assets", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.config.auto_restart_ea_service_uac, false);
  assert.ok(boot.tools.some((t) => t.id === "frosty-gw1-sdk" && t.download_policy === "bundled"));

  // Default bundled + external_nexus setup requires zero remote auto-setup fetches
  assert.deepEqual(collectAutoSetupAssetIds(boot.mods, boot.tools), []);

  // Synthetic auto_on_setup entries with real SHA-256 hashes are still selected
  const mods = boot.mods.map((m) =>
    m.id === "gw1-faster-loading"
      ? { ...m, installed: false, download_policy: "auto_on_setup" }
      : m
  );
  const tools = boot.tools.map((t) =>
    t.id === "gardengate-gw1"
      ? { ...t, installed: false, download_policy: "auto_on_setup" }
      : t
  );
  assert.deepEqual(collectAutoSetupAssetIds(mods, tools), ["gardengate-gw1", "gw1-faster-loading"]);
});

test("scanDownloadsForMods matches heavy curated card in place without creating duplicates", async () => {
  const before = mockBackend.getBootstrap();
  const initialCount = before.mods.length;
  const matched = await mockBackend.scanDownloadsForMods("fresh-bloom");
  assert.equal(matched.length, 1);
  assert.equal(matched[0].id, "fresh-bloom");
  assert.equal(matched[0].installed, true);

  const after = mockBackend.getBootstrap();
  assert.equal(after.mods.length, initialCount);
  assert.equal(after.mods.find((m) => m.id === "fresh-bloom")?.installed, true);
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

test("autoSortProfileEntries orders layers QoL -> Gameplay -> Visuals -> Diagnostics and drops gw1-scuffed-ai", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.mods.some((m) => m.id === "gw1-scuffed-ai"), false);

  const official = boot.profiles.find((p) => p.id === "official-safe");
  assert.ok(official);
  assert.deepEqual(
    official.mods.filter((m) => m.enabled).map((m) => m.mod_id),
    ["gw1-faster-loading", "global-matchmaking", "did-my-mods-load"]
  );

  const shuffled = [
    { mod_id: "did-my-mods-load", enabled: true, load_order: 0 },
    { mod_id: "fresh-bloom", enabled: true, load_order: 1 },
    { mod_id: "gw1-privateplay-ai", enabled: true, load_order: 2 },
    { mod_id: "gw1-faster-loading", enabled: true, load_order: 3 }
  ];
  const sorted = autoSortProfileEntries(boot.mods, shuffled);
  assert.deepEqual(
    sorted.map((m) => m.mod_id),
    ["gw1-faster-loading", "gw1-privateplay-ai", "fresh-bloom", "did-my-mods-load"]
  );
});
