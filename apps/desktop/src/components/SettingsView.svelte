<script lang="ts">
  import {
    CheckCircle2,
    DownloadCloud,
    FolderOpen,
    Monitor,
    Moon,
    RefreshCw,
    RotateCcw,
    Sun
  } from "@lucide/svelte";
  import { handleRovingKeydown } from "../lib/a11y";
  import { LAWN_GREEN_ACCENT } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";
  import type { AccentPreference, ThemePreference } from "../lib/types";
  import ToggleSwitch from "./ToggleSwitch.svelte";

  const THEMES: { id: ThemePreference; label: string }[] = [
    { id: "system", label: "Follow Windows" },
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" }
  ];

  const ACCENTS: { id: AccentPreference; label: string }[] = [
    { id: "lawn_green", label: "Lawn Green" },
    { id: "system", label: "Windows System" }
  ];

  const OS_ACCENT_PRESETS = [
    { name: "Windows Blue", hex: "#0078d4", light: "#60cdff" },
    { name: "Teal", hex: "#008272", light: "#4cc2b0" },
    { name: "Amber", hex: "#9d5d00", light: "#f7b955" },
    { name: "Crimson", hex: "#c42b1c", light: "#ff99a4" }
  ];
</script>

{#if launcher.bootstrap && launcher.config}
  <div class="space-y-5">
    <!-- Game Installation & Portable Storage -->
    <section
      aria-label="Game installation and portable paths"
      class="surface-card rounded-[4px] p-5"
    >
      <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
        Installation &amp; Portable Storage
      </h2>
      <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
        Settings, presets, WebView2 cache, and mods stay inside this folder with nothing written to
        AppData.
      </p>

      <div class="mt-4 space-y-4">
        <div>
          <div class="flex items-center justify-between gap-2">
            <span class="text-[12px] font-medium text-[var(--fg-secondary)]">
              GW1 Install Folder
            </span>
            {#if launcher.bootstrap.discovery.exe_valid}
              <span
                class="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--status-nominal)]"
              >
                <CheckCircle2 size={12} />
                PVZ.Main_Win64_Retail.exe verified
              </span>
            {/if}
          </div>
          <div class="mt-1.5 flex flex-wrap items-center gap-2">
            <div
              class="mono flex-1 truncate rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3 py-1.5 text-[12px] text-[var(--fg-primary)]"
              title={launcher.config.gw1_install_dir ?? "Not selected"}
            >
              {launcher.config.gw1_install_dir ?? "Not selected"}
            </div>
            <button
              type="button"
              onclick={() => launcher.pickGameDirectory()}
              class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] transition-colors hover:bg-[var(--hover-subtle)]"
            >
              <FolderOpen size={14} />
              Browse Folder
            </button>
          </div>
          <p class="mt-1 text-[11px] text-[var(--fg-secondary)]">
            Detected via {launcher.bootstrap.discovery.source} (EA App / Origin).
          </p>
        </div>

        <div
          class="grid grid-cols-1 gap-3 border-t border-[var(--border-control)] pt-3.5 sm:grid-cols-2"
        >
          <div>
            <div class="text-[12px] font-medium text-[var(--fg-secondary)]">Portable Folder</div>
            <div class="mono mt-1 truncate text-[12px] text-[var(--fg-primary)]">
              {launcher.bootstrap.portable_root}
            </div>
          </div>
          <div>
            <div class="text-[12px] font-medium text-[var(--fg-secondary)]">
              WebView2 Data Folder
            </div>
            <div class="mono mt-1 truncate text-[12px] text-[var(--fg-primary)]">
              {launcher.bootstrap.portable_root}\data\webview
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- Appearance & Fluent 2 OS Accent -->
    <section aria-label="Appearance settings" class="surface-card rounded-[4px] p-5">
      <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Appearance</h2>
      <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
        Defaults to Lawn Green, or follows your Windows 11 Light/Dark theme and system accent color.
      </p>

      <div class="mt-4 flex flex-wrap items-start gap-x-8 gap-y-4">
        <div>
          <div class="text-[12px] font-medium text-[var(--fg-secondary)]">App Theme</div>
          <div
            role="radiogroup"
            aria-label="Theme preference"
            class="mt-1.5 inline-flex rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-0.5"
          >
            {#each THEMES as item, idx (item.id)}
              {@const selected = launcher.config.theme === item.id}
              <button
                type="button"
                role="radio"
                aria-checked={selected}
                tabindex={selected ? 0 : -1}
                onclick={() => launcher.setTheme(item.id)}
                onkeydown={(e) =>
                  handleRovingKeydown(e, idx, THEMES, (next) => launcher.setTheme(next.id))}
                class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[3px] px-3 py-1.5 text-[12px] font-medium transition-colors {selected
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

        <div>
          <div class="text-[12px] font-medium text-[var(--fg-secondary)]">Accent Color</div>
          <div
            role="radiogroup"
            aria-label="Accent color preference"
            class="mt-1.5 inline-flex rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-0.5"
          >
            {#each ACCENTS as item, idx (item.id)}
              {@const selected = (launcher.config.accent ?? "lawn_green") === item.id}
              {@const swatch =
                item.id === "lawn_green"
                  ? launcher.resolvedDark
                    ? LAWN_GREEN_ACCENT.lightHex
                    : LAWN_GREEN_ACCENT.hex
                  : launcher.resolvedDark
                    ? launcher.bootstrap.os_theme.accent_light_hex
                    : launcher.bootstrap.os_theme.accent_hex}
              <button
                type="button"
                role="radio"
                aria-checked={selected}
                tabindex={selected ? 0 : -1}
                onclick={() => launcher.setAccent(item.id)}
                onkeydown={(e) =>
                  handleRovingKeydown(e, idx, ACCENTS, (next) => launcher.setAccent(next.id))}
                class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[3px] px-3 py-1.5 text-[12px] font-medium transition-colors {selected
                  ? 'bg-[var(--accent)] font-semibold text-[var(--accent-fg)]'
                  : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
              >
                <span
                  class="h-2.5 w-2.5 rounded-full border {selected
                    ? 'border-[var(--accent-fg)]/60'
                    : 'border-black/25 dark:border-white/25'}"
                  style="background-color: {swatch}"
                ></span>
                {item.label}
              </button>
            {/each}
          </div>

          {#if !launcher.isDesktop && launcher.config.accent === "system"}
            <div class="mt-2.5 flex items-center gap-2">
              <span class="text-[11px] text-[var(--fg-secondary)]">Preview OS accent:</span>
              {#each OS_ACCENT_PRESETS as preset (preset.name)}
                {@const isSelected =
                  launcher.bootstrap.os_theme.accent_hex.toLowerCase() === preset.hex.toLowerCase()}
                <button
                  type="button"
                  onclick={() => launcher.setPreviewAccent(preset.hex, preset.light)}
                  aria-label="Simulate Windows accent {preset.name}"
                  aria-pressed={isSelected}
                  title={preset.name}
                  class="h-5 w-5 rounded-full border border-[var(--border-strong)] transition-transform hover:scale-105 {isSelected
                    ? 'ring-2 ring-[var(--accent)] ring-offset-2 ring-offset-[var(--bg-card)]'
                    : ''}"
                  style="background-color: {launcher.resolvedDark ? preset.light : preset.hex}"
                ></button>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    </section>

    <!-- Runtime & Service Preferences -->
    <section aria-label="Runtime and service settings" class="surface-card rounded-[4px] p-5">
      <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Runtime &amp; Service</h2>
      <div class="mt-3.5 divide-y divide-[var(--border-control)]">
        <div class="flex items-center justify-between gap-4 py-3 first:pt-0">
          <div>
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">
              Verify bundled mods and runtime tools on startup
            </div>
            <div class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
              Checks Core Pack mods, Frosty SDK, Map Loader, GardenGate, and Cypress checksums
              against <code class="mono text-[11px]">mods-manifest.json</code>.
            </div>
          </div>
          <ToggleSwitch
            checked={launcher.config.auto_fetch_core_assets}
            label="Toggle automatic core asset verification"
            ontoggle={() =>
              launcher.config &&
              launcher.updateConfig({
                auto_fetch_core_assets: !launcher.config.auto_fetch_core_assets
              })}
          />
        </div>

        <div class="flex items-center justify-between gap-4 py-3 last:pb-0">
          <div>
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">
              Auto-restart EA Background Service for Modded Official EA (Admin)
            </div>
            <div class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
              Off by default so launches stay 0-UAC. Applies only to Modded Official EA; Vanilla and
              private modes never prompt for admin rights.
            </div>
          </div>
          <ToggleSwitch
            checked={launcher.config.auto_restart_ea_service_uac}
            label="Toggle automatic admin EA Background Service restart for Modded Official EA"
            ontoggle={() =>
              launcher.config &&
              launcher.updateConfig({
                auto_restart_ea_service_uac: !launcher.config.auto_restart_ea_service_uac
              })}
          />
        </div>
      </div>
    </section>

    <!-- Portable Updates & Rollback -->
    <section aria-label="Application updates and rollback" class="surface-card rounded-[4px] p-5">
      <div class="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
            App Updates &amp; Rollback
          </h2>
          <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
            Version <span class="mono text-[var(--fg-primary)]">
              v{launcher.bootstrap.app_version}
            </span>
            · GPL-3.0 · Updates replace only app binaries and keep your
            <code class="mono">data/</code>,
            <code class="mono">profiles/</code>, and <code class="mono">mods/</code> folders intact.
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
            class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] transition-colors hover:bg-[var(--hover-subtle)] disabled:opacity-50"
          >
            <RefreshCw size={13} />
            {launcher.checkingUpdate ? "Checking..." : "Check for Updates"}
          </button>

          {#if launcher.updateCheck?.update_available}
            <button
              type="button"
              onclick={() => launcher.applyUpdate()}
              class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[var(--accent-fg)] hover:opacity-90"
            >
              <DownloadCloud size={13} />
              Install Update
            </button>
          {/if}

          <button
            type="button"
            disabled={!launcher.bootstrap.rollback_app_available}
            onclick={() => launcher.rollbackApp()}
            class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] transition-colors hover:bg-[var(--hover-subtle)] disabled:opacity-45"
          >
            <RotateCcw size={13} />
            Roll Back Version
          </button>
        </div>
      </div>
    </section>
  </div>
{/if}
