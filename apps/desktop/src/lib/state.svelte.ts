import {
  applyAppUpdate,
  autoSortProfileMods as autoSortProfileModsIpc,
  checkAppUpdate,
  createProfile as createProfileIpc,
  deleteProfile as deleteProfileIpc,
  dismissLastSessionOutcome,
  downloadManifestAsset,
  duplicateProfile as duplicateProfileIpc,
  evaluateLaunchGuardrails,
  exportDiagnosticsArchive,
  getBootstrapState,
  getCypressServerStatus,
  getDiagnostics,
  getLogTail,
  importLocalModPath,
  isTauriRuntime,
  launchGw1,
  openExternalUrl,
  pickAndImportLocalMod,
  pickGw1Folder,
  refreshModManifest,
  renameProfile as renameProfileIpc,
  reorderProfileMods,
  resetProfileModsToDefaults as resetProfileModsToDefaultsIpc,
  restartEaBackgroundServiceUac,
  rollbackLkgProfile,
  runPanicVanillaReset,
  saveAppConfig,
  scanDownloadsForMods,
  setModeAndProfile,
  startCypressServer as startCypressServerIpc,
  stopCypressServer as stopCypressServerIpc,
  toggleProfileMod,
  uninstallMod as uninstallModIpc
} from "./ipc";
import { ConfigSaveQueue } from "./configQueue";
import {
  collectAutoSetupAssetIds,
  countPendingModSyncs,
  defaultProfileIdForMode,
  formatWin32ExitCode,
  getExternalSourceLabel,
  reorderEnabledModIds,
  resolveEffectiveAccent,
  resolveModToggleAction,
  shouldShowLkgRollbackBanner
} from "./rules";
import {
  formatBytes,
  type AccentPreference,
  type AppConfig,
  type AppUpdateCheck,
  type BootstrapPayload,
  type DiagnosticsSnapshot,
  type DownloadProgress,
  type FrostyProgressEvent,
  type GuardrailFinding,
  type LaunchMode,
  type LaunchSessionOutcome,
  type LkgSnapshot,
  type LogFileName,
  type ManagedServerStatus,
  type ModProfile,
  type ModRecord,
  type NavTab,
  type OsThemePayload,
  type ServerRole,
  type ThemePreference
} from "./types";

export interface ToastNotice {
  id: number;
  kind: "info" | "success" | "warning" | "error";
  message: string;
}

class LauncherStore {
  loading = $state(true);
  activeTab = $state<NavTab>("play");
  bootstrap = $state<BootstrapPayload | null>(null);
  diagnostics = $state<DiagnosticsSnapshot | null>(null);
  selectedLog = $state<LogFileName>("lawnlauncher.log");
  logContent = $state("");

  // Active operations & dialogs
  frostyProgress = $state<FrostyProgressEvent | null>(null);
  launching = $state(false);
  startingCypressServer = $state(false);
  stoppingCypressServer = $state(false);
  scanningDownloads = $state(false);
  syncingMods = $state(false);
  resettingDefaults = $state(false);
  lastOpenedExternalModId = $state<string | null>(null);
  editingProfileId = $state<string>("private");
  lastSessionOutcome = $state<LaunchSessionOutcome | null>(null);
  activeDownloads = $state<Record<string, DownloadProgress>>({});
  pendingGuardrails = $state<GuardrailFinding[] | null>(null);
  pendingLaunchRole = $state<ServerRole | null>(null);
  pendingMutatorConfirm = $state<ModRecord | null>(null);
  pendingUninstallMod = $state<ModRecord | null>(null);
  pendingPresetModal = $state<{
    mode: "create" | "duplicate" | "rename" | "delete";
    profile?: ModProfile;
  } | null>(null);
  uninstallingMod = $state(false);
  savingPreset = $state(false);
  updateCheck = $state<AppUpdateCheck | null>(null);
  checkingUpdate = $state(false);
  updatingApp = $state(false);
  updateBannerDismissed = $state(false);

  // Rolling mod-assets Core Pack download / SHA-256 update banner
  coreFetchBanner = $state<{
    visible: boolean;
    running: boolean;
    completedCount: number;
    totalCount: number;
    currentFile: string;
    currentBytes: number;
    currentTotalBytes: number;
    error: string | null;
  }>({
    visible: false,
    running: false,
    completedCount: 0,
    totalCount: 0,
    currentFile: "",
    currentBytes: 0,
    currentTotalBytes: 0,
    error: null
  });

  toast = $state<ToastNotice | null>(null);
  private toastCounter = 0;
  private lastLaunchRole: ServerRole | null = null;
  private lastRefreshedSessionId: string | null = null;
  private postLaunchRefreshPromise: Promise<void> | null = null;
  private readonly configQueue = new ConfigSaveQueue<AppConfig>({
    save: (next) => saveAppConfig(next),
    debounceMs: 220,
    onSaved: (saved, isLatest) => {
      if (isLatest && this.bootstrap) {
        this.bootstrap = { ...this.bootstrap, config: saved };
        this.applyThemeTokens();
      }
    },
    onError: (err) => {
      this.notify("error", `Failed to save settings: ${String(err)}`);
    }
  });

  isDesktop = $derived(isTauriRuntime());

  config = $derived<AppConfig | null>(this.bootstrap?.config ?? null);

  activeMode = $derived<LaunchMode>(this.bootstrap?.config.active_mode ?? "offline_ai");

  activeProfileId = $derived<string>(
    (() => {
      if (!this.bootstrap) return "private";
      const mode = this.bootstrap.config.active_mode;
      const bound = this.bootstrap.config.mode_profiles.map[mode];
      if (bound && this.bootstrap.profiles.some((p) => p.id === bound)) {
        return bound;
      }
      const fallback = defaultProfileIdForMode(mode);
      return this.bootstrap.profiles.some((p) => p.id === fallback)
        ? fallback
        : (this.bootstrap.profiles[0]?.id ?? "private");
    })()
  );

  activeProfile = $derived<ModProfile | null>(
    this.bootstrap?.profiles.find((p) => p.id === this.activeProfileId) ??
      this.bootstrap?.profiles[0] ??
      null
  );

  editingProfile = $derived<ModProfile | null>(
    this.bootstrap?.profiles.find((p) => p.id === this.editingProfileId) ?? this.activeProfile
  );

  resolvedDark = $derived<boolean>(
    !this.bootstrap
      ? true
      : this.bootstrap.config.theme === "system"
        ? this.bootstrap.os_theme.dark
        : this.bootstrap.config.theme === "dark"
  );

  enabledModsInActiveProfile = $derived<ModRecord[]>(
    (() => {
      if (!this.bootstrap || !this.activeProfile) return [];
      const enabledIds = new Set(
        this.activeProfile.mods.filter((e) => e.enabled).map((e) => e.mod_id)
      );
      const orderMap = new Map(this.activeProfile.mods.map((e) => [e.mod_id, e.load_order]));
      return this.bootstrap.mods
        .filter((m) => enabledIds.has(m.id))
        .sort((a, b) => (orderMap.get(a.id) ?? 999) - (orderMap.get(b.id) ?? 999));
    })()
  );

  aiBotsEnabled = $derived<boolean>(
    Boolean(this.activeProfile?.mods.some((m) => m.mod_id === "gw1-privateplay-ai" && m.enabled))
  );

  cypressServer = $derived<ManagedServerStatus>(
    this.bootstrap?.cypress_server ?? {
      running: false,
      pid: null,
      port: this.bootstrap?.config.cypress.port ?? 25201,
      level_label: "",
      started_at: null
    }
  );

  showLkgRollbackBanner = $derived<boolean>(
    shouldShowLkgRollbackBanner(this.lastSessionOutcome, this.bootstrap?.latest_lkg ?? null)
  );

  proxyWarningMessage = $derived<string | null>(
    (() => {
      const ps = this.lastSessionOutcome?.proxy_status;
      if (!ps || ps.ok || !ps.failures.length) return null;
      return ps.failures.map((f) => `${f.id} (${f.reason})`).join(", ");
    })()
  );

  pendingModSyncs = $derived(
    this.bootstrap
      ? countPendingModSyncs(this.bootstrap.mods)
      : { missing: 0, outdated: 0, total: 0 }
  );

  updateBlockedReason = $derived<string | null>(
    (() => {
      if (!this.updateCheck?.update_available) return null;
      if (this.updatingApp) return "Update is already in progress.";
      if (this.launching || this.startingCypressServer || this.cypressServer.running) {
        return "Stop any active GW1 launch or Cypress server before applying an update.";
      }
      if (!this.updateCheck.zip_url || !this.updateCheck.sha256sums_url) {
        return "Portable ZIP and SHA256SUMS.txt are not attached to this release yet.";
      }
      return null;
    })()
  );

  canApplyUpdate = $derived<boolean>(
    Boolean(this.updateCheck?.update_available) && this.updateBlockedReason === null
  );

  async init() {
    this.loading = true;
    try {
      this.bootstrap = await getBootstrapState();
      this.editingProfileId = this.activeProfileId;
      this.applyThemeTokens();
      this.diagnostics = await getDiagnostics();
      this.logContent = await getLogTail(this.selectedLog);

      if (this.bootstrap.last_session_outcome) {
        this.lastSessionOutcome = this.bootstrap.last_session_outcome;
      }
      if (this.bootstrap.last_launch_error) {
        this.notify("error", `Last launch failed: ${this.bootstrap.last_launch_error}`);
      } else if (this.proxyWarningMessage) {
        this.notify(
          "warning",
          `Proxy DLL reported required module failure(s): ${this.proxyWarningMessage}`
        );
      }

      if (this.bootstrap.boot_recovery.recovered) {
        this.notify("warning", this.bootstrap.boot_recovery.summary);
      }

      if (this.bootstrap.config.auto_fetch_core_assets) {
        void this.syncCoreModsOnStartup();
      }
      if (this.isDesktop) {
        void this.checkAppUpdateOnStartup();
      }
    } catch (err) {
      this.notify("error", `Failed to initialize LawnLauncher: ${String(err)}`);
    } finally {
      this.loading = false;
    }
  }

  handleAssetProgress(ev: DownloadProgress) {
    if (ev.status === "verified") {
      const next = { ...this.activeDownloads };
      delete next[ev.asset_id];
      this.activeDownloads = next;
    } else {
      this.activeDownloads = { ...this.activeDownloads, [ev.asset_id]: ev };
    }
    if (this.coreFetchBanner.running) {
      this.coreFetchBanner = {
        ...this.coreFetchBanner,
        currentFile: ev.filename,
        currentBytes: ev.bytes_downloaded,
        currentTotalBytes: ev.total_bytes
      };
    }
  }

  private async syncCoreModsOnStartup() {
    if (!this.bootstrap || this.syncingMods) return;
    // Best-effort refresh of rolling mods-manifest.json from mod-assets (silent if offline)
    try {
      await refreshModManifest();
      this.bootstrap = await getBootstrapState();
    } catch {
      // Offline or release not published yet — continue with local manifest
    }
    if (!this.bootstrap) return;
    const pendingIds = collectAutoSetupAssetIds(this.bootstrap.mods, this.bootstrap.tools);
    if (pendingIds.length > 0) {
      await this.runCoreAssetBackgroundFetch(pendingIds);
    }
  }

  async syncCoreMods() {
    if (!this.bootstrap || this.syncingMods || this.coreFetchBanner.running) return;
    this.syncingMods = true;
    let manifestWarning: string | null = null;
    try {
      try {
        await refreshModManifest();
      } catch (err) {
        manifestWarning = `Could not reach mod-assets manifest (${String(err)}). Checking local files.`;
      }
      this.bootstrap = await getBootstrapState();
      const pendingIds = collectAutoSetupAssetIds(this.bootstrap.mods, this.bootstrap.tools);
      if (pendingIds.length === 0) {
        this.logContent = await getLogTail(this.selectedLog);
        if (manifestWarning) {
          this.notify("warning", manifestWarning);
        } else {
          this.notify(
            "success",
            "All curated auto-sync mods are up to date (SHA-256 verified against mod-assets)."
          );
        }
        return;
      }
      await this.runCoreAssetBackgroundFetch(pendingIds);
    } finally {
      this.syncingMods = false;
    }
  }

  async downloadOrUpdateMod(mod: ModRecord): Promise<boolean> {
    if (!this.bootstrap) return false;
    const wasInstalled = mod.installed;
    try {
      await downloadManifestAsset(mod.id, (prog) => {
        this.handleAssetProgress(prog);
      });
      this.bootstrap = await getBootstrapState();
      this.logContent = await getLogTail(this.selectedLog);
      const nextDownloads = { ...this.activeDownloads };
      delete nextDownloads[mod.id];
      this.activeDownloads = nextDownloads;
      this.notify(
        "success",
        wasInstalled
          ? `Updated and SHA-256 verified ${mod.name}.`
          : `Downloaded and SHA-256 verified ${mod.name}.`
      );
      return true;
    } catch (err) {
      const nextDownloads = { ...this.activeDownloads };
      delete nextDownloads[mod.id];
      this.activeDownloads = nextDownloads;
      this.notify("error", `Download failed for ${mod.name}: ${String(err)}`);
      return false;
    }
  }

  applyThemeTokens(overrideOsTheme?: OsThemePayload) {
    if (!this.bootstrap) return;
    if (overrideOsTheme) {
      this.bootstrap = { ...this.bootstrap, os_theme: overrideOsTheme };
    }
    const dark = this.resolvedDark;
    const root = document.documentElement;
    root.dataset.theme = dark ? "dark" : "light";
    root.dataset.tauri = this.isDesktop ? "true" : "false";
    root.classList.toggle("dark", dark);
    root.style.setProperty("--os-accent", this.bootstrap.os_theme.accent_hex);
    root.style.setProperty("--os-accent-light", this.bootstrap.os_theme.accent_light_hex);
    const effective = resolveEffectiveAccent(
      this.bootstrap.config.accent ?? "lawn_green",
      this.bootstrap.os_theme,
      dark
    );
    root.style.setProperty("--accent", effective.color);
    root.style.setProperty("--accent-fg", effective.foreground);
  }

  async setTheme(theme: ThemePreference) {
    if (!this.bootstrap) return;
    const merged: AppConfig = { ...this.bootstrap.config, theme };
    this.bootstrap = { ...this.bootstrap, config: merged };
    this.applyThemeTokens();
    this.configQueue.enqueue(merged);
    await this.configQueue.flush();
  }

  async setAccent(accent: AccentPreference) {
    if (!this.bootstrap) return;
    const merged: AppConfig = { ...this.bootstrap.config, accent };
    this.bootstrap = { ...this.bootstrap, config: merged };
    this.applyThemeTokens();
    this.configQueue.enqueue(merged);
    await this.configQueue.flush();
  }

  setPreviewAccent(accentHex: string, accentLightHex: string) {
    if (!this.bootstrap) return;
    this.applyThemeTokens({
      ...this.bootstrap.os_theme,
      accent_hex: accentHex,
      accent_light_hex: accentLightHex
    });
  }

  async selectMode(mode: LaunchMode) {
    if (!this.bootstrap) return;
    try {
      await this.configQueue.flush();
      await setModeAndProfile(mode);
      this.bootstrap = await getBootstrapState();
      this.editingProfileId = this.activeProfileId;
    } catch (err) {
      this.notify("error", `Failed to switch mode: ${String(err)}`);
    }
  }

  async bindPresetToActiveMode(profileId: string) {
    if (!this.bootstrap) return;
    try {
      await this.configQueue.flush();
      await setModeAndProfile(this.activeMode, profileId);
      this.bootstrap = await getBootstrapState();
      this.editingProfileId = this.activeProfileId;
      const chosen = this.bootstrap.profiles.find((p) => p.id === profileId);
      this.notify(
        "info",
        `Assigned preset "${chosen?.name ?? profileId}" to ${this.formatMode(this.activeMode)}.`
      );
    } catch (err) {
      this.notify("error", `Failed to switch mode preset: ${String(err)}`);
    }
  }

  openCreatePreset() {
    this.pendingPresetModal = { mode: "create" };
  }

  openDuplicatePreset(profile: ModProfile) {
    this.pendingPresetModal = { mode: "duplicate", profile };
  }

  openRenamePreset(profile: ModProfile) {
    this.pendingPresetModal = { mode: "rename", profile };
  }

  openDeletePreset(profile: ModProfile) {
    this.pendingPresetModal = { mode: "delete", profile };
  }

  closePresetModal() {
    if (this.savingPreset) return;
    this.pendingPresetModal = null;
  }

  async createPreset(name: string, description = ""): Promise<boolean> {
    if (this.savingPreset) return false;
    this.savingPreset = true;
    try {
      const created = await createProfileIpc(name, description);
      this.bootstrap = await getBootstrapState();
      this.editingProfileId = created.id;
      this.pendingPresetModal = null;
      this.notify("success", `Created preset "${created.name}".`);
      return true;
    } catch (err) {
      this.notify("error", `Failed to create preset: ${String(err)}`);
      return false;
    } finally {
      this.savingPreset = false;
    }
  }

  async duplicatePreset(sourceId: string, newName: string): Promise<boolean> {
    if (this.savingPreset) return false;
    this.savingPreset = true;
    try {
      const created = await duplicateProfileIpc(sourceId, newName);
      this.bootstrap = await getBootstrapState();
      this.editingProfileId = created.id;
      this.pendingPresetModal = null;
      this.notify("success", `Duplicated preset into "${created.name}".`);
      return true;
    } catch (err) {
      this.notify("error", `Failed to duplicate preset: ${String(err)}`);
      return false;
    } finally {
      this.savingPreset = false;
    }
  }

  async renamePreset(profileId: string, newName: string, description?: string): Promise<boolean> {
    if (this.savingPreset) return false;
    this.savingPreset = true;
    try {
      const updated = await renameProfileIpc(profileId, newName, description);
      this.replaceProfile(updated);
      this.pendingPresetModal = null;
      this.notify("success", `Updated preset "${updated.name}".`);
      return true;
    } catch (err) {
      this.notify("error", `Failed to rename preset: ${String(err)}`);
      return false;
    } finally {
      this.savingPreset = false;
    }
  }

  async deletePreset(profileId: string): Promise<boolean> {
    if (this.savingPreset) return false;
    this.savingPreset = true;
    try {
      await deleteProfileIpc(profileId);
      this.bootstrap = await getBootstrapState();
      this.editingProfileId = this.activeProfileId;
      this.pendingPresetModal = null;
      this.notify("info", "Deleted custom preset and updated any linked modes.");
      return true;
    } catch (err) {
      this.notify("error", `Failed to delete preset: ${String(err)}`);
      return false;
    } finally {
      this.savingPreset = false;
    }
  }

  requestUninstallMod(mod: ModRecord) {
    this.pendingUninstallMod = mod;
  }

  cancelUninstallMod() {
    if (this.uninstallingMod) return;
    this.pendingUninstallMod = null;
  }

  async confirmUninstallMod() {
    const target = this.pendingUninstallMod;
    if (!target || this.uninstallingMod) return;
    this.uninstallingMod = true;
    try {
      const result = await uninstallModIpc(target.id);
      this.bootstrap = await getBootstrapState();
      this.logContent = await getLogTail(this.selectedLog);
      this.pendingUninstallMod = null;
      this.notify(
        "info",
        result.deleted_row
          ? `Removed local mod "${target.name}" and deleted its file.`
          : `Uninstalled "${target.name}" and disabled it across all presets.`
      );
    } catch (err) {
      this.notify("error", `Failed to uninstall ${target.name}: ${String(err)}`);
    } finally {
      this.uninstallingMod = false;
    }
  }

  selectEditingProfile(profileId: string) {
    this.editingProfileId = profileId;
  }

  openModsForActiveMode() {
    this.editingProfileId = this.activeProfileId;
    this.activeTab = "mods";
  }

  updateConfig(patch: Partial<AppConfig>) {
    if (!this.bootstrap) return;
    const merged: AppConfig = { ...this.bootstrap.config, ...patch };
    this.bootstrap = { ...this.bootstrap, config: merged };
    this.configQueue.enqueue(merged);
  }

  async flushPendingConfigSaves() {
    await this.configQueue.flush();
  }

  async toggleMod(mod: ModRecord, enabled: boolean, confirmedMutator = false) {
    const targetProfile = this.editingProfile;
    if (!this.bootstrap || !targetProfile) return;

    const action = resolveModToggleAction(mod, enabled, confirmedMutator);
    if (action === "needs_external") {
      const source = getExternalSourceLabel(mod.external_url);
      this.notify(
        "info",
        `${mod.name} (${formatBytes(mod.size_bytes)}) must be fetched externally. Get it on ${source}, then click Scan Downloads or drop the archive here.`
      );
      return;
    }

    if (action === "needs_bundled") {
      const source = getExternalSourceLabel(mod.external_url);
      this.notify(
        "warning",
        `${mod.name} is not present in mods/core/ yet. Get it on ${source} and drop it here or click Import Mod.`
      );
      return;
    }

    if (action === "needs_manual_download") {
      this.notify("info", `${mod.name} must be downloaded manually first. Click Download.`);
      return;
    }

    if (action === "needs_mutator_confirm") {
      this.pendingMutatorConfirm = mod;
      return;
    }

    if (action === "download_then_enable") {
      const ok = await this.downloadOrUpdateMod(mod);
      if (!ok) return;
    }

    try {
      const updatedProfile = await toggleProfileMod(targetProfile.id, mod.id, enabled);
      this.replaceProfile(updatedProfile);
    } catch (err) {
      this.notify("error", `Failed to update ${mod.name}: ${String(err)}`);
    }
  }

  async openExternalModPage(mod: ModRecord) {
    if (!mod.external_url) return;
    this.lastOpenedExternalModId = mod.id;
    const source = getExternalSourceLabel(mod.external_url);
    try {
      if (this.isDesktop) {
        await openExternalUrl(mod.external_url);
      }
      this.notify(
        "info",
        `Opened ${source} for ${mod.name}. Once downloaded, click Scan Downloads or drop the file here.`
      );
    } catch (err) {
      this.notify("error", `Could not open ${source}: ${String(err)}`);
    }
  }

  async openExternalLink(url: string, label: string) {
    try {
      if (this.isDesktop) {
        await openExternalUrl(url);
      } else {
        window.open(url, "_blank", "noopener,noreferrer");
      }
    } catch (err) {
      this.notify("error", `Could not open ${label}: ${String(err)}`);
    }
  }

  async scanDownloads() {
    if (this.scanningDownloads) return;
    this.scanningDownloads = true;
    try {
      const matched = await scanDownloadsForMods(this.lastOpenedExternalModId);
      this.bootstrap = await getBootstrapState();
      this.logContent = await getLogTail(this.selectedLog);
      if (matched.length === 0) {
        this.notify(
          "info",
          "No new curated GW1 mod archives found in Downloads. You can also drag & drop files directly onto this list."
        );
        return;
      }
      this.lastOpenedExternalModId = null;
      this.notify(
        "success",
        `Matched & installed ${matched.map((m) => m.name).join(", ")} directly into curated mod card(s).`
      );
    } catch (err) {
      this.notify("error", `Downloads scan failed: ${String(err)}`);
    } finally {
      this.scanningDownloads = false;
    }
  }

  async moveModOrder(modId: string, direction: -1 | 1) {
    const targetProfile = this.editingProfile;
    if (!targetProfile) return;
    const ordered = reorderEnabledModIds(targetProfile.mods, modId, direction);
    if (!ordered) return;
    try {
      const updated = await reorderProfileMods(targetProfile.id, ordered);
      this.replaceProfile(updated);
    } catch (err) {
      this.notify("error", `Failed to reorder mods: ${String(err)}`);
    }
  }

  async autoSortMods() {
    const targetProfile = this.editingProfile;
    if (!targetProfile) return;
    try {
      const updated = await autoSortProfileModsIpc(targetProfile.id);
      this.replaceProfile(updated);
      this.notify("info", `Auto-sorted load order for "${updated.name}" by layer priority.`);
    } catch (err) {
      this.notify("error", `Failed to auto-sort mods: ${String(err)}`);
    }
  }

  async resetEditingProfileToDefaults() {
    const targetProfile = this.editingProfile;
    if (!targetProfile || this.resettingDefaults) return;
    this.resettingDefaults = true;
    try {
      const updated = await resetProfileModsToDefaultsIpc(targetProfile.id);
      this.replaceProfile(updated);
      const count = updated.mods.filter((m) => m.enabled).length;
      this.notify("success", `Reset "${updated.name}" to default mods (${count} enabled).`);
    } catch (err) {
      this.notify("error", `Failed to reset preset: ${String(err)}`);
    } finally {
      this.resettingDefaults = false;
    }
  }

  async importLocalMod(file?: File) {
    try {
      const imported = await pickAndImportLocalMod(file);
      await this.finalizeImportedMods(imported);
    } catch (err) {
      this.notify("error", String(err));
    }
  }

  async importLocalModPaths(paths: string[]) {
    if (paths.length === 0) return;
    const allImported: ModRecord[] = [];
    const errors: string[] = [];
    for (const filePath of paths) {
      try {
        const imported = await importLocalModPath(filePath);
        allImported.push(...imported);
      } catch (err) {
        errors.push(String(err));
      }
    }
    if (allImported.length > 0) {
      await this.finalizeImportedMods(allImported);
    }
    if (errors.length > 0) {
      this.notify("error", errors[0]);
    }
  }

  private async finalizeImportedMods(imported: ModRecord[]) {
    if (imported.length === 0) return;
    this.bootstrap = await getBootstrapState();
    this.logContent = await getLogTail(this.selectedLog);

    const targetProfile = this.editingProfile ?? this.activeProfile;
    if (targetProfile) {
      for (const m of imported) {
        if (!m.opt_in_mutator) {
          const updated = await toggleProfileMod(targetProfile.id, m.id, true);
          this.replaceProfile(updated);
        }
      }
    }

    const curated = imported.filter((m) => !m.local_import);
    const local = imported.filter((m) => m.local_import);
    if (curated.length > 0 && local.length === 0) {
      this.notify(
        "success",
        `Matched & installed ${curated.map((m) => m.name).join(", ")} into curated card(s).`
      );
    } else if (curated.length > 0 && local.length > 0) {
      this.notify(
        "success",
        `Matched ${curated.length} curated mod(s) and imported ${local.length} local mod(s).`
      );
    } else {
      this.notify("success", `Imported ${local.map((m) => m.name).join(", ")} into mods/local/.`);
    }
  }

  async toggleAiBots(enabled: boolean) {
    if (!this.bootstrap || !this.activeProfile) return;
    const mod = this.bootstrap.mods.find((m) => m.id === "gw1-privateplay-ai");
    if (!mod) return;
    if (enabled && !mod.installed) {
      if (mod.download_policy === "auto_on_setup") {
        const ok = await this.downloadOrUpdateMod(mod);
        if (!ok) return;
      } else {
        this.notify(
          "warning",
          "PrivatePlayGW1.fbmod is not installed in mods/core/. Click Sync Mods in the Mods tab to download it."
        );
        return;
      }
    }
    try {
      const updated = await toggleProfileMod(this.activeProfile.id, mod.id, enabled);
      this.replaceProfile(updated);
      this.notify(
        "info",
        enabled
          ? "AI Bots enabled (Max · 24v24 via PrivatePlayGW1)."
          : "AI Bots disabled for this preset."
      );
    } catch (err) {
      this.notify("error", `Failed to toggle AI Bots: ${String(err)}`);
    }
  }

  async refreshCypressServerStatus() {
    if (!this.bootstrap) return;
    try {
      const status = await getCypressServerStatus();
      this.bootstrap = { ...this.bootstrap, cypress_server: status };
    } catch (err) {
      this.notify("error", `Failed to refresh Cypress server status: ${String(err)}`);
    }
  }

  async startCypressServer(): Promise<boolean> {
    if (!this.bootstrap || this.startingCypressServer) return false;
    this.startingCypressServer = true;
    this.frostyProgress = {
      event: "progress",
      stage: "prepare",
      percent: 10,
      message: "Starting managed Cypress Dedicated Server..."
    };
    try {
      await this.configQueue.flush();
      const status = await startCypressServerIpc((ev) => {
        this.frostyProgress = ev;
      });
      this.bootstrap = { ...this.bootstrap, cypress_server: status };
      this.diagnostics = await getDiagnostics();
      this.logContent = await getLogTail(this.selectedLog);
      this.notify(
        "success",
        `Cypress Dedicated Server running (PID ${status.pid ?? "active"} · UDP ${status.port}).`
      );
      return true;
    } catch (err) {
      this.notify("error", `Failed to start Cypress Server: ${String(err)}`);
      return false;
    } finally {
      this.startingCypressServer = false;
      setTimeout(() => {
        if (!this.launching && !this.startingCypressServer) this.frostyProgress = null;
      }, 1800);
    }
  }

  async stopCypressServer() {
    if (!this.bootstrap || this.stoppingCypressServer) return;
    this.stoppingCypressServer = true;
    try {
      const status = await stopCypressServerIpc();
      this.bootstrap = { ...this.bootstrap, cypress_server: status };
      this.diagnostics = await getDiagnostics();
      this.logContent = await getLogTail(this.selectedLog);
      this.notify("info", "Stopped managed Cypress Dedicated Server.");
    } catch (err) {
      this.notify("error", `Failed to stop Cypress Server: ${String(err)}`);
    } finally {
      this.stoppingCypressServer = false;
    }
  }

  async startAndJoinCypress() {
    if (!this.bootstrap) return;
    if (!this.bootstrap.config.cypress.player_name.trim()) {
      this.notify("warning", "Enter a Player Name before joining Cypress.");
      return;
    }
    const started = this.cypressServer.running ? true : await this.startCypressServer();
    if (!started) return;
    await this.requestLaunch("local");
  }

  async hostAndPlayGardenGate() {
    await this.requestLaunch("host");
  }

  async retryGardenGateDirect() {
    if (!this.bootstrap || this.launching) return;
    this.updateConfig({
      active_mode: "gardengate",
      gardengate: {
        ...this.bootstrap.config.gardengate,
        direct_proxy_mode: true
      }
    });
    await this.configQueue.flush();
    await this.dismissSessionBanner();
    this.notify("info", "Enabled Direct GardenGate compatibility mode. Relaunching...");
    const retryRole =
      this.lastLaunchRole ?? (this.bootstrap.config.gardengate.role === "host" ? "host" : null);
    await this.requestLaunch(retryRole);
  }

  async requestLaunch(roleOverride?: ServerRole | null) {
    if (!this.bootstrap || !this.activeProfile || this.launching) return;

    await this.configQueue.flush();
    if (!this.bootstrap || !this.activeProfile) return;

    const effectiveRole: ServerRole | null =
      roleOverride ??
      (this.activeMode === "gardengate"
        ? this.bootstrap.config.gardengate.role === "host"
          ? "local"
          : this.bootstrap.config.gardengate.role
        : this.activeMode === "cypress"
          ? this.bootstrap.config.cypress.role === "host"
            ? "local"
            : this.bootstrap.config.cypress.role
          : null);

    if (
      (this.activeMode === "gardengate" || this.activeMode === "cypress") &&
      effectiveRole !== "host"
    ) {
      const srv =
        this.activeMode === "cypress"
          ? this.bootstrap.config.cypress
          : this.bootstrap.config.gardengate;
      if (!srv.player_name.trim()) {
        this.notify(
          "warning",
          `Enter a Player Name before joining ${this.formatMode(this.activeMode)}.`
        );
        return;
      }
      if (effectiveRole === "direct_ip" && !srv.target_ip.trim()) {
        this.notify("warning", "Enter a Server IP Address for Direct IP join.");
        return;
      }
    }

    const skipModGuardrails =
      this.activeMode === "official_ea" && !this.bootstrap.config.official_ea_modded;
    if (!skipModGuardrails) {
      try {
        const findings = await evaluateLaunchGuardrails(this.activeMode, this.activeProfile.id);
        const actionable = findings.filter(
          (f) => f.severity === "warning" || f.severity === "critical"
        );
        if (actionable.length > 0) {
          this.pendingGuardrails = findings;
          this.pendingLaunchRole = effectiveRole;
          return;
        }
      } catch (err) {
        this.notify("error", `Pre-launch compatibility check failed: ${String(err)}`);
        return;
      }
    }
    await this.executeLaunch([], effectiveRole);
  }

  async confirmLaunchResolveAuto() {
    if (!this.pendingGuardrails) return;
    const toDisable = Array.from(
      new Set(this.pendingGuardrails.flatMap((f) => f.suggested_disable_ids))
    );
    const role = this.pendingLaunchRole;
    this.pendingGuardrails = null;
    this.pendingLaunchRole = null;
    await this.executeLaunch(toDisable, role);
  }

  async confirmLaunchAnyway() {
    const role = this.pendingLaunchRole;
    this.pendingGuardrails = null;
    this.pendingLaunchRole = null;
    await this.executeLaunch([], role);
  }

  cancelGuardrailModal() {
    this.pendingGuardrails = null;
    this.pendingLaunchRole = null;
  }

  private async executeLaunch(disableModIds: string[], roleOverride: ServerRole | null = null) {
    if (!this.bootstrap || !this.activeProfile) return;
    this.lastLaunchRole = roleOverride;
    this.launching = true;
    this.frostyProgress = {
      event: "progress",
      stage: "prepare",
      percent: 5,
      message: "Preparing launch environment and verifying assets..."
    };

    try {
      const outcome = await launchGw1(
        this.activeProfile.id,
        disableModIds,
        (ev) => {
          this.frostyProgress = ev;
        },
        roleOverride
      );
      this.lastSessionOutcome = outcome;
      await this.refreshAfterLaunchOutcome(outcome);

      const abnormalExit =
        outcome.exit_code !== null && outcome.exit_code !== 0 && !outcome.qualified_for_lkg;
      this.notify(
        outcome.proxy_status && !outcome.proxy_status.ok
          ? "warning"
          : abnormalExit
            ? "warning"
            : "success",
        outcome.proxy_status && !outcome.proxy_status.ok
          ? `GW1 exited, but proxy reported DLL failure(s): ${outcome.proxy_status.failures.map((f) => f.id).join(", ")}`
          : abnormalExit
            ? `GW1 exited early (${outcome.duration_secs}s, code ${formatWin32ExitCode(outcome.exit_code)}).`
            : outcome.qualified_for_lkg
              ? `GW1 exited cleanly (${outcome.duration_secs}s). Recorded Last-Known-Good profile snapshot.`
              : `GW1 launch sequence completed (${this.formatMode(this.activeMode)}).`
      );
    } catch (err) {
      this.notify("error", `Launch failed: ${String(err)}`);
    } finally {
      this.launching = false;
      setTimeout(() => {
        if (!this.launching && !this.startingCypressServer) this.frostyProgress = null;
      }, 2400);
    }
  }

  private async refreshAfterLaunchOutcome(outcome: LaunchSessionOutcome) {
    if (this.lastRefreshedSessionId === outcome.session_id) {
      return;
    }
    if (this.postLaunchRefreshPromise) {
      await this.postLaunchRefreshPromise;
      if (this.lastRefreshedSessionId === outcome.session_id) {
        return;
      }
    }
    this.lastRefreshedSessionId = outcome.session_id;
    const refresh = (async () => {
      const [bootstrap, diagnostics, logContent] = await Promise.all([
        getBootstrapState(),
        getDiagnostics(),
        getLogTail(this.selectedLog)
      ]);
      this.bootstrap = bootstrap;
      this.diagnostics = diagnostics;
      this.logContent = logContent;
    })();
    this.postLaunchRefreshPromise = refresh;
    try {
      await refresh;
    } finally {
      if (this.postLaunchRefreshPromise === refresh) {
        this.postLaunchRefreshPromise = null;
      }
    }
  }

  async handleLaunchFinishedEvent(outcome: LaunchSessionOutcome) {
    this.lastSessionOutcome = outcome;
    try {
      await this.refreshAfterLaunchOutcome(outcome);
    } catch (err) {
      this.notify("error", `Failed to refresh session state: ${String(err)}`);
    }
  }

  async dismissSessionBanner() {
    this.lastSessionOutcome = null;
    try {
      await dismissLastSessionOutcome();
      if (this.bootstrap) {
        this.bootstrap = {
          ...this.bootstrap,
          last_session_outcome: null,
          last_launch_error: null
        };
      }
    } catch (err) {
      this.notify("error", `Failed to dismiss session banner: ${String(err)}`);
    }
  }

  async restartEaServiceUac() {
    try {
      const ok = await restartEaBackgroundServiceUac();
      this.logContent = await getLogTail(this.selectedLog);
      this.notify(
        ok ? "success" : "warning",
        ok
          ? "Restarted EABackgroundService via on-demand UAC. Launch Official EA Modded now."
          : "EABackgroundService restart was canceled or unavailable on this platform."
      );
    } catch (err) {
      this.notify("error", `EABackgroundService restart failed: ${String(err)}`);
    }
  }

  async verifyAndFetchTools() {
    if (!this.bootstrap) return;
    const readyTools = this.bootstrap.tools.filter(
      (t) =>
        !t.installed &&
        t.download_policy !== "bundled" &&
        t.sha256 &&
        t.sha256 !== "pending_staging" &&
        t.sha256 !== "bundled"
    );
    if (readyTools.length === 0) {
      const missingBundled = this.bootstrap.tools.filter((t) => !t.installed);
      this.notify(
        missingBundled.length > 0 ? "warning" : "info",
        missingBundled.length > 0
          ? `${missingBundled.length} bundled tool(s) missing from portable tools/: ${missingBundled.map((t) => t.name).join(", ")}.`
          : "All bundled Frosty SDK assemblies and tool DLLs are verified in portable tools/."
      );
      return;
    }
    await this.runCoreAssetBackgroundFetch(readyTools.map((t) => t.id));
  }

  async runCoreAssetBackgroundFetch(assetIds: string[]) {
    if (assetIds.length === 0) return;
    this.coreFetchBanner = {
      visible: true,
      running: true,
      completedCount: 0,
      totalCount: assetIds.length,
      currentFile: "",
      currentBytes: 0,
      currentTotalBytes: 0,
      error: null
    };
    let done = 0;
    const errors: string[] = [];
    for (const id of assetIds) {
      try {
        await downloadManifestAsset(id, (p) => {
          this.handleAssetProgress(p);
        });
        done += 1;
        this.coreFetchBanner = {
          ...this.coreFetchBanner,
          completedCount: done,
          currentBytes: 0,
          currentTotalBytes: 0
        };
      } catch (err) {
        errors.push(`${id}: ${String(err)}`);
      }
    }
    this.bootstrap = await getBootstrapState();
    this.logContent = await getLogTail(this.selectedLog);
    if (errors.length > 0) {
      this.coreFetchBanner = {
        ...this.coreFetchBanner,
        running: false,
        error: `${errors.length} mod(s) failed (${errors[0]})`
      };
      return;
    }
    this.coreFetchBanner = { ...this.coreFetchBanner, running: false, visible: false };
    this.notify(
      "success",
      `Synced ${done} curated mod${done === 1 ? "" : "s"} from mod-assets (SHA-256 verified).`
    );
  }

  async refreshDiagnostics() {
    try {
      const [diagnostics, logContent] = await Promise.all([
        getDiagnostics(),
        getLogTail(this.selectedLog)
      ]);
      this.diagnostics = diagnostics;
      this.logContent = logContent;
      this.notify("info", "Health checks refreshed.");
    } catch (err) {
      this.notify("error", `Failed to refresh diagnostics: ${String(err)}`);
    }
  }

  async switchLog(logName: LogFileName) {
    this.selectedLog = logName;
    try {
      this.logContent = await getLogTail(logName);
    } catch (err) {
      this.notify("error", `Failed to read ${logName}: ${String(err)}`);
    }
  }

  async openCypressServerLogs() {
    this.activeTab = "diagnostics";
    await this.switchLog("cypress-server.log");
  }

  async exportDiagnostics() {
    try {
      const path = await exportDiagnosticsArchive();
      if (path) {
        this.notify("success", `Exported redacted diagnostics to ${path}.`);
      }
    } catch (err) {
      this.notify("error", `Export failed: ${String(err)}`);
    }
  }

  async rollbackLkg() {
    if (!this.activeProfile) return;
    try {
      const restored: LkgSnapshot | null = await rollbackLkgProfile(this.activeProfile.id);
      if (!restored) {
        this.notify("warning", "No Last-Known-Good snapshot exists for this profile yet.");
        return;
      }
      const profileName = this.activeProfile.name;
      this.bootstrap = await getBootstrapState();
      this.notify(
        "success",
        `Restored "${profileName}" to LKG snapshot (${restored.enabled_mod_ids.length} mod(s)).`
      );
    } catch (err) {
      this.notify("error", `LKG rollback failed: ${String(err)}`);
    }
  }

  async panicReset() {
    try {
      const report = await runPanicVanillaReset();
      const [diagnostics, logContent] = await Promise.all([
        getDiagnostics(),
        getLogTail(this.selectedLog)
      ]);
      this.diagnostics = diagnostics;
      this.logContent = logContent;
      this.notify("success", report.summary);
    } catch (err) {
      this.notify("error", `Panic Vanilla Reset failed: ${String(err)}`);
    }
  }

  async pickGameDirectory() {
    try {
      const picked = await pickGw1Folder();
      if (!picked || !this.bootstrap) return;
      this.updateConfig({ gw1_install_dir: picked });
      await this.configQueue.flush();
      this.diagnostics = await getDiagnostics();
      this.notify("success", `Updated GW1 install path to ${picked}.`);
    } catch (err) {
      this.notify("error", `Failed to update GW1 install path: ${String(err)}`);
    }
  }

  async checkAppUpdateOnStartup() {
    try {
      const check = await checkAppUpdate();
      this.updateCheck = check;
      if (check.update_available) {
        this.notify("info", `LawnLauncher ${check.latest_version ?? "update"} is available.`);
      }
    } catch {
      // Background update checks stay silent when offline or rate-limited.
    }
  }

  async runUpdateCheck() {
    this.checkingUpdate = true;
    try {
      this.updateCheck = await checkAppUpdate();
      if (this.updateCheck.update_available) {
        this.updateBannerDismissed = false;
        this.notify("info", `App update ${this.updateCheck.latest_version} available.`);
      } else {
        this.notify("success", "LawnLauncher is up to date.");
      }
    } catch (err) {
      this.notify("error", `Update check failed: ${String(err)}`);
    } finally {
      this.checkingUpdate = false;
    }
  }

  async applyUpdate() {
    if (this.updatingApp) return;
    if (this.updateBlockedReason) {
      this.notify("warning", this.updateBlockedReason);
      return;
    }
    this.updatingApp = true;
    try {
      await this.configQueue.flush();
      const nextVer = await applyAppUpdate(
        this.updateCheck?.zip_url,
        this.updateCheck?.sha256sums_url
      );
      this.bootstrap = await getBootstrapState();
      this.updateCheck = await checkAppUpdate();
      this.notify(
        "success",
        `Updated app binaries to ${nextVer} (data/, profiles/, and mods/ preserved).`
      );
    } catch (err) {
      this.notify("error", `Update failed: ${String(err)}`);
    } finally {
      this.updatingApp = false;
    }
  }

  formatMode(mode: LaunchMode): string {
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

  notify(kind: ToastNotice["kind"], message: string) {
    const id = ++this.toastCounter;
    this.toast = { id, kind, message };
    setTimeout(() => {
      if (this.toast?.id === id) {
        this.toast = null;
      }
    }, 4800);
  }

  private replaceProfile(updated: ModProfile) {
    if (!this.bootstrap) return;
    this.bootstrap = {
      ...this.bootstrap,
      profiles: this.bootstrap.profiles.map((p) => (p.id === updated.id ? updated : p))
    };
  }
}

export const launcher = new LauncherStore();
