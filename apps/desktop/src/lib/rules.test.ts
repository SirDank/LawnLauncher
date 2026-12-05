import test from "node:test";
import assert from "node:assert/strict";
import { mockBackend } from "./mockBackend";
import {
  collectAutoSetupAssetIds,
  filterAndSortMods,
  formatCategoryLabel,
  formatDuration,
  formatShortSha,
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
});

test("evaluateGuardrails flags MP-Lock critical risk on Official EA and conflicts cleanly", () => {
  // GardenGate Co-op has gw2-abilities-in-gw1 enabled; testing it against official_ea triggers critical finding
  const findings = mockBackend.evaluateGuardrails("official_ea", "gardengate-coop");
  assert.ok(findings.some((f) => f.severity === "critical" && f.affected_mod_ids.includes("gw2-abilities-in-gw1")));

  // Enable Fresh-Bloom alongside Night Maps in cypress-host to verify lighting conflict detection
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
  // Restore clean cypress-host state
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

test("collectAutoSetupAssetIds includes staged tools and mods while skipping pending_staging", () => {
  const boot = mockBackend.getBootstrap();
  assert.equal(boot.config.auto_restart_ea_service_uac, false);
  assert.ok(boot.tools.some((t) => t.id === "frosty-gw1-sdk" && t.asset_filename === "frosty-gw1-sdk.zip"));

  const mods = boot.mods.map((m) =>
    m.id === "gw1-faster-loading" ? { ...m, installed: false } : m
  );
  const tools = boot.tools.map((t) =>
    t.id === "frosty-gw1-sdk" ? { ...t, installed: false, sha256: "a".repeat(64) } : t
  );
  const ids = collectAutoSetupAssetIds(mods, tools);
  assert.deepEqual(ids, ["frosty-gw1-sdk", "gw1-faster-loading"]);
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
