// Unified typed IPC layer dispatching cleanly to Tauri v2 commands inside desktop builds
// or falling back to mockBackend strictly in browser preview mode.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { mockBackend } from "./mockBackend";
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
  OsThemePayload,
  PanicResetReport,
  ServerRole,
  UninstallModResult
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getBootstrapState(): Promise<BootstrapPayload> {
  if (isTauriRuntime()) {
    return invoke<BootstrapPayload>("get_bootstrap_state");
  }
  return mockBackend.getBootstrap();
}

export async function saveAppConfig(newConfig: AppConfig): Promise<AppConfig> {
  if (isTauriRuntime()) {
    return invoke<AppConfig>("save_app_config", { newConfig });
  }
  return mockBackend.saveConfig(newConfig);
}

export async function setModeAndProfile(
  mode: LaunchMode,
  profileId?: string | null
): Promise<AppConfig> {
  if (isTauriRuntime()) {
    return invoke<AppConfig>("set_mode_and_profile", {
      mode,
      profileId: profileId ?? null
    });
  }
  return mockBackend.setModeAndProfile(mode, profileId ?? null);
}

export async function createProfile(name: string, description = ""): Promise<ModProfile> {
  if (isTauriRuntime()) {
    return invoke<ModProfile>("create_profile", { name, description });
  }
  return mockBackend.createProfile(name, description);
}

export async function duplicateProfile(
  sourceProfileId: string,
  newName: string
): Promise<ModProfile> {
  if (isTauriRuntime()) {
    return invoke<ModProfile>("duplicate_profile", { sourceProfileId, newName });
  }
  return mockBackend.duplicateProfile(sourceProfileId, newName);
}

export async function renameProfile(
  profileId: string,
  newName: string,
  description?: string | null
): Promise<ModProfile> {
  if (isTauriRuntime()) {
    return invoke<ModProfile>("rename_profile", {
      profileId,
      newName,
      description: description ?? null
    });
  }
  return mockBackend.renameProfile(profileId, newName, description ?? null);
}

export async function deleteProfile(profileId: string): Promise<AppConfig> {
  if (isTauriRuntime()) {
    return invoke<AppConfig>("delete_profile", { profileId });
  }
  return mockBackend.deleteProfile(profileId);
}

export async function uninstallMod(modId: string): Promise<UninstallModResult> {
  if (isTauriRuntime()) {
    return invoke<UninstallModResult>("uninstall_mod", { modId });
  }
  return mockBackend.uninstallMod(modId);
}

export async function toggleProfileMod(
  profileId: string,
  modId: string,
  enabled: boolean
): Promise<ModProfile> {
  if (isTauriRuntime()) {
    return invoke<ModProfile>("toggle_profile_mod", { profileId, modId, enabled });
  }
  return mockBackend.toggleProfileMod(profileId, modId, enabled);
}

export async function reorderProfileMods(
  profileId: string,
  orderedModIds: string[]
): Promise<ModProfile> {
  if (isTauriRuntime()) {
    return invoke<ModProfile>("reorder_profile_mods", { profileId, orderedModIds });
  }
  return mockBackend.reorderProfileMods(profileId, orderedModIds);
}

export async function autoSortProfileMods(profileId: string): Promise<ModProfile> {
  if (isTauriRuntime()) {
    return invoke<ModProfile>("auto_sort_profile_mods", { profileId });
  }
  return mockBackend.autoSortProfileMods(profileId);
}

export async function resetProfileModsToDefaults(profileId: string): Promise<ModProfile> {
  if (isTauriRuntime()) {
    return invoke<ModProfile>("reset_profile_mods_to_defaults", { profileId });
  }
  return mockBackend.resetProfileModsToDefaults(profileId);
}

export async function pickAndImportLocalMod(browserFile?: File): Promise<ModRecord[]> {
  if (isTauriRuntime()) {
    const selected = await openDialog({
      multiple: false,
      title: "Import GW1 Mod (.fbmod, .zip, .rar, .7z)",
      filters: [{ name: "GW1 Mod Archives", extensions: ["fbmod", "zip", "rar", "7z"] }]
    });
    if (!selected || typeof selected !== "string") {
      return [];
    }
    return invoke<ModRecord[]>("import_local_mod_file", { filePath: selected });
  }
  if (!browserFile) return [];
  return mockBackend.importLocalFile(browserFile);
}

export async function importLocalModPath(filePath: string): Promise<ModRecord[]> {
  if (isTauriRuntime()) {
    return invoke<ModRecord[]>("import_local_mod_file", { filePath });
  }
  return [];
}

export async function scanDownloadsForMods(preferredModId?: string | null): Promise<ModRecord[]> {
  if (isTauriRuntime()) {
    return invoke<ModRecord[]>("scan_downloads_for_mods");
  }
  return mockBackend.scanDownloadsForMods(preferredModId);
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("open_external_url", { url });
  }
}

export async function pickGw1Folder(): Promise<string | null> {
  if (isTauriRuntime()) {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Select Plants vs. Zombies: Garden Warfare 1 Install Folder"
    });
    return typeof selected === "string" ? selected : null;
  }
  return "D:\\EA Games\\Plants vs Zombies Garden Warfare";
}

export async function refreshModManifest(): Promise<boolean> {
  if (isTauriRuntime()) {
    return invoke<boolean>("refresh_mod_manifest");
  }
  return mockBackend.refreshModManifest();
}

export async function downloadManifestAsset(
  assetId: string,
  onMockProgress?: (ev: DownloadProgress) => void
): Promise<void> {
  if (isTauriRuntime()) {
    return invoke<void>("download_manifest_asset", { assetId });
  }
  return mockBackend.downloadAsset(assetId, onMockProgress ?? (() => {}));
}

export async function evaluateLaunchGuardrails(
  mode: LaunchMode,
  profileId: string
): Promise<GuardrailFinding[]> {
  if (isTauriRuntime()) {
    return invoke<GuardrailFinding[]>("evaluate_launch_guardrails", { mode, profileId });
  }
  return mockBackend.evaluateGuardrails(mode, profileId);
}

export async function launchGw1(
  profileId: string,
  disableModIds: string[],
  onMockProgress?: (ev: FrostyProgressEvent) => void,
  roleOverride?: ServerRole | null
): Promise<LaunchSessionOutcome> {
  if (isTauriRuntime()) {
    return invoke<LaunchSessionOutcome>("launch_gw1", {
      profileId,
      disableModIds,
      roleOverride: roleOverride ?? null
    });
  }
  return mockBackend.launchGw1(
    profileId,
    disableModIds,
    onMockProgress ?? (() => {}),
    roleOverride ?? null
  );
}

export async function getCypressServerStatus(): Promise<ManagedServerStatus> {
  if (isTauriRuntime()) {
    return invoke<ManagedServerStatus>("get_cypress_server_status");
  }
  return mockBackend.getCypressServerStatus();
}

export async function startCypressServer(
  onMockProgress?: (ev: FrostyProgressEvent) => void
): Promise<ManagedServerStatus> {
  if (isTauriRuntime()) {
    return invoke<ManagedServerStatus>("start_cypress_server");
  }
  return mockBackend.startCypressServer(onMockProgress ?? (() => {}));
}

export async function stopCypressServer(): Promise<ManagedServerStatus> {
  if (isTauriRuntime()) {
    return invoke<ManagedServerStatus>("stop_cypress_server");
  }
  return mockBackend.stopCypressServer();
}

export async function getDiagnostics(): Promise<DiagnosticsSnapshot> {
  if (isTauriRuntime()) {
    return invoke<DiagnosticsSnapshot>("get_diagnostics");
  }
  return mockBackend.getDiagnostics();
}

export async function getLogTail(logName: string): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>("get_log_tail", { logName });
  }
  return mockBackend.getLogTail(logName);
}

export async function exportDiagnosticsArchive(): Promise<string | null> {
  if (isTauriRuntime()) {
    const target = await saveDialog({
      title: "Export LawnLauncher Diagnostics ZIP",
      defaultPath: "lawnlauncher-diagnostics.zip",
      filters: [{ name: "ZIP Archive", extensions: ["zip"] }]
    });
    if (!target) return null;
    return invoke<string>("export_diagnostics_archive", { outputPath: target });
  }
  const snap = mockBackend.getDiagnostics();
  const payload = JSON.stringify(
    {
      exported_at: new Date().toISOString(),
      diagnostics: snap,
      logs: {
        lawnlauncher: mockBackend.getLogTail("lawnlauncher.log"),
        frosty_worker: mockBackend.getLogTail("frosty-worker.log"),
        dinput8_proxy: mockBackend.getLogTail("dinput8-proxy.log"),
        gardengate: mockBackend.getLogTail("gardengate.log"),
        cypress_server: mockBackend.getLogTail("cypress-server.log")
      }
    },
    null,
    2
  );
  const blob = new Blob([payload], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = "lawnlauncher-diagnostics.json";
  a.click();
  URL.revokeObjectURL(url);
  return "lawnlauncher-diagnostics.json";
}

export async function rollbackLkgProfile(profileId: string): Promise<LkgSnapshot | null> {
  if (isTauriRuntime()) {
    return invoke<LkgSnapshot | null>("rollback_lkg_profile", { profileId });
  }
  return mockBackend.rollbackLkg(profileId);
}

export async function runPanicVanillaReset(): Promise<PanicResetReport> {
  if (isTauriRuntime()) {
    return invoke<PanicResetReport>("run_panic_vanilla_reset");
  }
  return mockBackend.panicVanillaReset();
}

export async function checkAppUpdate(): Promise<AppUpdateCheck> {
  if (isTauriRuntime()) {
    return invoke<AppUpdateCheck>("check_app_update");
  }
  return mockBackend.checkAppUpdate();
}

export async function applyAppUpdate(
  zipUrl?: string | null,
  sha256sumsUrl?: string | null
): Promise<string> {
  if (isTauriRuntime()) {
    if (!zipUrl || !sha256sumsUrl) {
      throw new Error("Release ZIP or SHA256SUMS.txt URL is missing from update metadata.");
    }
    return invoke<string>("apply_app_update", { zipUrl, sha256sumsUrl });
  }
  return mockBackend.applyMockAppUpdate();
}

export async function restartEaBackgroundServiceUac(): Promise<boolean> {
  if (isTauriRuntime()) {
    return invoke<boolean>("restart_ea_background_service_uac");
  }
  return mockBackend.restartEaBackgroundServiceUac();
}

export async function dismissLastSessionOutcome(): Promise<void> {
  if (isTauriRuntime()) {
    return invoke<void>("dismiss_last_session_outcome");
  }
  mockBackend.dismissLastSessionOutcome();
}

export async function subscribeTauriEvents(handlers: {
  onFrostyProgress: (ev: FrostyProgressEvent) => void;
  onAssetProgress: (ev: DownloadProgress) => void;
  onThemeChanged: (ev: OsThemePayload) => void;
  onLaunchFinished?: (ev: LaunchSessionOutcome) => void;
}): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlisteners = await Promise.all([
    listen<FrostyProgressEvent>("frosty://progress", (e) => handlers.onFrostyProgress(e.payload)),
    listen<DownloadProgress>("assets://progress", (e) => handlers.onAssetProgress(e.payload)),
    listen<OsThemePayload>("theme://changed", (e) => handlers.onThemeChanged(e.payload)),
    listen<LaunchSessionOutcome>("launch://finished", (e) => handlers.onLaunchFinished?.(e.payload))
  ]);
  return () => {
    for (const unlisten of unlisteners) {
      unlisten();
    }
  };
}

export async function subscribeDragDrop(handlers: {
  onHover: (hovering: boolean) => void;
  onDrop: (paths: string[]) => void;
}): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return getCurrentWebview().onDragDropEvent((event) => {
    const payload = event.payload;
    if (payload.type === "enter" || payload.type === "over") {
      handlers.onHover(true);
    } else if (payload.type === "drop") {
      handlers.onHover(false);
      if (payload.paths.length > 0) {
        handlers.onDrop(payload.paths);
      }
    } else {
      handlers.onHover(false);
    }
  });
}
