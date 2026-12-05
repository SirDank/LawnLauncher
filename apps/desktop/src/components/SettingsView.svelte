<script lang="ts">
  import {
    DownloadCloud,
    FolderOpen,
    Monitor,
    Moon,
    RefreshCw,
    RotateCcw,
    Sun
  } from "lucide-svelte";
  import { launcher } from "../lib/state.svelte";
  import type { ThemePreference } from "../lib/types";

  const THEMES: { id: ThemePreference; label: string }[] = [
    { id: "system", label: "Follow Windows" },
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" }
  ];

  const ACCENT_PRESETS = [
    { name: "Windows Blue", hex: "#0078d4", light: "#60cdff" },
    { name: "Lawn Green", hex: "#107c10", light: "#6ccb5f" },
    { name: "Teal", hex: "#008272", light: "#4cc2b0" },
    { name: "Amber", hex: "#9d5d00", light: "#f7b955" }
  ];
</script>

{#if launcher.bootstrap && launcher.config}
  <div class="space-y-5">
    <!-- Game Installation & Portable Storage -->
    <section
      aria-label="Game installation and portable paths"
      class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-5"
    >
      <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
        Installation & Portable Storage
      </h2>
      <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
        Strictly portable layout — all settings, SQLite state, WebView2 cache, and mods stay inside the
        LawnLauncher folder with zero %APPDATA% writes.
      </p>

      <div class="mt-4 space-y-4">
        <div>
          <div class="text-[12px] font-medium text-[var(--fg-secondary)]">
            GW1 Install Folder (PVZ.Main_Win64_Retail.exe)
          </div>
          <div class="mt-1.5 flex flex-wrap items-center gap-2">
            <div
              class="mono flex-1 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3 py-1.5 text-[12px] text-[var(--fg-primary)]"
            >
              {launcher.config.gw1_install_dir ?? "Not selected"}
            </div>
            <button
              type="button"
              onclick={() => launcher.pickGameDirectory()}
              class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
            >
              <FolderOpen size={14} />
              Browse Folder
            </button>
          </div>
          <p class="mt-1 text-[11px] text-[var(--fg-secondary)]">
            Detected via {launcher.bootstrap.discovery.source} (EA App / Origin).
          </p>
        </div>

        <div class="grid grid-cols-1 gap-3 border-t border-[var(--border-control)] pt-3.5 sm:grid-cols-2">
          <div>
            <div class="text-[12px] font-medium text-[var(--fg-secondary)]">Portable App Root</div>
            <div class="mono mt-1 text-[12px] text-[var(--fg-primary)]">
              {launcher.bootstrap.portable_root}
            </div>
          </div>
          <div>
            <div class="text-[12px] font-medium text-[var(--fg-secondary)]">WebView2 Data Directory</div>
            <div class="mono mt-1 text-[12px] text-[var(--fg-primary)]">
              {launcher.bootstrap.portable_root}\data\webview
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- Appearance & Fluent 2 OS Accent -->
    <section
      aria-label="Appearance settings"
      class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-5"
    >
      <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Appearance</h2>
      <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
        Matches Windows 11 Light/Dark theme and live DWM accent color using Segoe UI Variable.
      </p>

      <div class="mt-4 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div class="text-[12px] font-medium text-[var(--fg-secondary)]">App Theme</div>
          <div
            role="radiogroup"
            aria-label="Theme preference"
            class="mt-1.5 inline-flex rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-0.5"
          >
            {#each THEMES as item (item.id)}
              <button
                type="button"
                role="radio"
                aria-checked={launcher.config.theme === item.id}
                onclick={() => launcher.setTheme(item.id)}
                class="inline-flex items-center gap-1.5 rounded-[3px] px-3 py-1.5 text-[12px] font-medium {launcher.config
                  .theme === item.id
                  ? 'bg-[var(--accent)] font-semibold text-[var(--accent-fg)]'
                  : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
              >
                {#if item.id === "system"}
                  <Monitor size={13} />
                {:else if item.id === "light"}
                  <Sun size={13} />
                {:else}
                  <Moon size={13} />
                {/if}
                {item.label}
              </button>
            {/each}
          </div>
        </div>

        {#if !launcher.isDesktop}
          <div>
            <div class="text-[12px] font-medium text-[var(--fg-secondary)]">
              Preview Windows Accent Sync
            </div>
            <div class="mt-1.5 flex items-center gap-2">
              {#each ACCENT_PRESETS as preset (preset.name)}
                <button
                  type="button"
                  onclick={() => launcher.setPreviewAccent(preset.hex, preset.light)}
                  aria-label="Accent {preset.name}"
                  title={preset.name}
                  class="h-6 w-6 rounded-full border border-[var(--border-control)] transition-transform hover:scale-105"
                  style="background-color: {launcher.resolvedDark ? preset.light : preset.hex}"
                ></button>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </section>

    <!-- Runtime & Memory Preferences -->
    <section
      aria-label="Runtime and memory settings"
      class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-5"
    >
      <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Runtime & Memory</h2>
      <div class="mt-3.5 divide-y divide-[var(--border-control)]">
        <div class="flex items-center justify-between gap-4 py-3 first:pt-0">
          <div>
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">
              Destroy WebView2 to Tray on Game Launch (&lt; 10 MB RAM)
            </div>
            <div class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
              Closes the WebView2 UI process while GW1 runs and recreates it cleanly from the tray when
              the game exits.
            </div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={launcher.config.tray_memory_drop}
            aria-label="Toggle tray memory drop on launch"
            onclick={() =>
              launcher.config &&
              launcher.updateConfig({ tray_memory_drop: !launcher.config.tray_memory_drop })}
            class="relative inline-flex h-[20px] w-[38px] shrink-0 cursor-pointer items-center rounded-full border transition-colors {launcher.config
              .tray_memory_drop
              ? 'border-[var(--accent)] bg-[var(--accent)]'
              : 'border-[var(--border-control)] bg-[var(--bg-panel)]'}"
          >
            <span
              class="inline-block h-[14px] w-[14px] rounded-full transition-transform {launcher.config
                .tray_memory_drop
                ? 'translate-x-[20px] bg-[var(--accent-fg)]'
                : 'translate-x-[2px] bg-[var(--fg-secondary)]'}"
            ></span>
          </button>
        </div>

        <div class="flex items-center justify-between gap-4 py-3">
          <div>
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">
              Auto-verify Core Pack and third-party DLL tools
            </div>
            <div class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
              Checks Core Pack mods and Frosty SDK / Map Loader / GardenGate / Cypress SHA-256 digests against
              <code class="mono text-[11px]">mods-manifest.json</code> on launch.
            </div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={launcher.config.auto_fetch_core_assets}
            aria-label="Toggle automatic core asset verification"
            onclick={() =>
              launcher.config &&
              launcher.updateConfig({
                auto_fetch_core_assets: !launcher.config.auto_fetch_core_assets
              })}
            class="relative inline-flex h-[20px] w-[38px] shrink-0 cursor-pointer items-center rounded-full border transition-colors {launcher.config
              .auto_fetch_core_assets
              ? 'border-[var(--accent)] bg-[var(--accent)]'
              : 'border-[var(--border-control)] bg-[var(--bg-panel)]'}"
          >
            <span
              class="inline-block h-[14px] w-[14px] rounded-full transition-transform {launcher.config
                .auto_fetch_core_assets
                ? 'translate-x-[20px] bg-[var(--accent-fg)]'
                : 'translate-x-[2px] bg-[var(--fg-secondary)]'}"
            ></span>
          </button>
        </div>

        <div class="flex items-center justify-between gap-4 py-3 last:pb-0">
          <div>
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">
              Auto-restart EABackgroundService on Official EA Modded launch (Admin UAC)
            </div>
            <div class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
              Off by default (0-UAC). Only affects Official EA Modded; Stock Vanilla and all Private/Offline
              modes never elevate.
            </div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={launcher.config.auto_restart_ea_service_uac}
            aria-label="Toggle automatic UAC EABackgroundService restart for Official EA Modded"
            onclick={() =>
              launcher.config &&
              launcher.updateConfig({
                auto_restart_ea_service_uac: !launcher.config.auto_restart_ea_service_uac
              })}
            class="relative inline-flex h-[20px] w-[38px] shrink-0 cursor-pointer items-center rounded-full border transition-colors {launcher.config
              .auto_restart_ea_service_uac
              ? 'border-[var(--accent)] bg-[var(--accent)]'
              : 'border-[var(--border-control)] bg-[var(--bg-panel)]'}"
          >
            <span
              class="inline-block h-[14px] w-[14px] rounded-full transition-transform {launcher.config
                .auto_restart_ea_service_uac
                ? 'translate-x-[20px] bg-[var(--accent-fg)]'
                : 'translate-x-[2px] bg-[var(--fg-secondary)]'}"
            ></span>
          </button>
        </div>
      </div>
    </section>

    <!-- Pure-Rust Atomic Self-Updater -->
    <section
      aria-label="Application updates and rollback"
      class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-5"
    >
      <div class="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
            App Updates & Rollback
          </h2>
          <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
            Version <span class="mono text-[var(--fg-primary)]">v{launcher.bootstrap.app_version}</span>
            · GPL-3.0 · Pure-Rust atomic swapper preserves <code class="mono">data/</code>,
            <code class="mono">profiles/</code>, and <code class="mono">mods/</code>.
          </p>
          {#if launcher.updateCheck?.update_available}
            <p class="mt-2 text-[12px] text-[var(--accent)]">
              Update available: {launcher.updateCheck.latest_version} —
              {launcher.updateCheck.release_notes}
            </p>
          {/if}
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={launcher.checkingUpdate}
            onclick={() => launcher.runUpdateCheck()}
            class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)] disabled:opacity-50"
          >
            <RefreshCw size={13} />
            {launcher.checkingUpdate ? "Checking..." : "Check for Updates"}
          </button>

          {#if launcher.updateCheck?.update_available}
            <button
              type="button"
              onclick={() => launcher.applyUpdate()}
              class="inline-flex items-center gap-1.5 rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[var(--accent-fg)] hover:opacity-90"
            >
              <DownloadCloud size={13} />
              Stage &amp; Apply Update
            </button>
          {/if}

          <button
            type="button"
            disabled={!launcher.bootstrap.rollback_app_available}
            onclick={() => launcher.rollbackApp()}
            class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)] disabled:opacity-45"
          >
            <RotateCcw size={13} />
            Roll Back App Version (*.bak)
          </button>
        </div>
      </div>
    </section>
  </div>
{/if}
