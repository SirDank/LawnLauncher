<script lang="ts">
  import {
    Check,
    CheckCircle2,
    Copy,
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

  let copiedPathKey = $state<string | null>(null);

  const THEMES: { id: ThemePreference; label: string }[] = [
    { id: "system", label: "Windows" },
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

  async function copyPath(key: string, value: string, label: string) {
    try {
      await navigator.clipboard.writeText(value);
      copiedPathKey = key;
      launcher.notify("info", `Copied ${label} path.`);
      setTimeout(() => {
        if (copiedPathKey === key) copiedPathKey = null;
      }, 1800);
    } catch {
      launcher.notify("warning", "Clipboard access unavailable in this browser context.");
    }
  }
</script>

{#if launcher.bootstrap && launcher.config}
  <div class="space-y-6">
    <!-- Section 1: Game & Portable Storage -->
    <section aria-label="Game installation and portable paths" class="space-y-2.5">
      <h2 class="text-[13px] font-semibold text-[var(--fg-primary)]">
        Installation &amp; Portable Storage
      </h2>

      <div class="surface-card divide-y divide-[var(--border-control)]">
        <div class="px-5 py-4">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">GW1 Install Folder</div>
            {#if launcher.bootstrap.discovery.exe_valid}
              <span
                class="inline-flex items-center gap-1.5 text-[12px] font-medium text-[var(--status-nominal)]"
              >
                <CheckCircle2 size={13} />
                PVZ.Main_Win64_Retail.exe verified
              </span>
            {/if}
          </div>

          <div class="mt-2 flex flex-wrap items-center gap-2">
            <div
              class="mono min-w-0 flex-1 truncate rounded-[6px] border border-[var(--border-control)] bg-[var(--bg-field)] px-3 py-1.5 text-[12px] text-[var(--fg-primary)]"
              title={launcher.config.gw1_install_dir ?? "Not selected"}
            >
              {launcher.config.gw1_install_dir ?? "Not selected"}
            </div>
            <button
              type="button"
              onclick={() => launcher.pickGameDirectory()}
              class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
            >
              <FolderOpen size={13} />
              Browse Folder
            </button>
          </div>
          <p class="mt-1.5 text-[11px] text-[var(--fg-tertiary)]">
            Detected via {launcher.bootstrap.discovery.source} (EA App / Origin).
          </p>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-4 px-5 py-3.5">
          <div class="min-w-0 flex-1">
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">Portable Root</div>
            <div class="mono mt-0.5 truncate text-[12px] text-[var(--fg-secondary)]">
              {launcher.bootstrap.portable_root}
            </div>
          </div>
          <button
            type="button"
            onclick={() =>
              launcher.bootstrap &&
              copyPath("portable", launcher.bootstrap.portable_root, "Portable Root")}
            aria-label="Copy Portable Root path"
            class="fluent-btn px-2.5 py-1 text-[12px] font-medium"
          >
            {#if copiedPathKey === "portable"}
              <Check size={12} class="text-[var(--status-nominal)]" />
              Copied
            {:else}
              <Copy size={12} />
              Copy
            {/if}
          </button>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-4 px-5 py-3.5">
          <div class="min-w-0 flex-1">
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">WebView2 Data Folder</div>
            <div class="mono mt-0.5 truncate text-[12px] text-[var(--fg-secondary)]">
              {launcher.bootstrap.portable_root}\data\webview
            </div>
          </div>
          <button
            type="button"
            onclick={() =>
              launcher.bootstrap &&
              copyPath(
                "webview",
                `${launcher.bootstrap.portable_root}\\data\\webview`,
                "WebView2 Data"
              )}
            aria-label="Copy WebView2 Data Folder path"
            class="fluent-btn px-2.5 py-1 text-[12px] font-medium"
          >
            {#if copiedPathKey === "webview"}
              <Check size={12} class="text-[var(--status-nominal)]" />
              Copied
            {:else}
              <Copy size={12} />
              Copy
            {/if}
          </button>
        </div>
      </div>
    </section>

    <!-- Section 2: Appearance -->
    <section aria-label="Appearance settings" class="space-y-2.5">
      <h2 class="text-[13px] font-semibold text-[var(--fg-primary)]">Appearance</h2>

      <div class="surface-card divide-y divide-[var(--border-control)]">
        <div class="flex flex-wrap items-center justify-between gap-4 px-5 py-3.5">
          <div class="min-w-0 flex-1">
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">App Theme</div>
            <div class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
              Match your Windows 11 Light/Dark preference or lock one theme.
            </div>
          </div>

          <div
            role="radiogroup"
            aria-label="Theme preference"
            class="inline-flex shrink-0 rounded-[6px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-0.5"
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
                class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] px-3 py-1.5 text-[12px] font-medium transition-[background-color,color,box-shadow] duration-150 {selected
                  ? 'bg-[var(--bg-card)] font-semibold text-[var(--fg-primary)] shadow-[var(--shadow-control)]'
                  : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
              >
                {#if item.id === "system"}
                  <Monitor size={13} class={selected ? "text-[var(--accent)]" : ""} />
                {:else if item.id === "light"}
                  <Sun size={13} class={selected ? "text-[var(--accent)]" : ""} />
                {:else}
                  <Moon size={13} class={selected ? "text-[var(--accent)]" : ""} />
                {/if}
                {item.label}
              </button>
            {/each}
          </div>
        </div>

        <div class="px-5 py-3.5">
          <div class="flex flex-wrap items-center justify-between gap-4">
            <div class="min-w-0 flex-1">
              <div class="text-[13px] font-medium text-[var(--fg-primary)]">Accent Color</div>
              <div class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
                Use Lawn Green or sync live with your Windows system accent color.
              </div>
            </div>

            <div
              role="radiogroup"
              aria-label="Accent color preference"
              class="inline-flex shrink-0 rounded-[6px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-0.5"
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
                  class="inline-flex items-center gap-2 whitespace-nowrap rounded-[4px] px-3 py-1.5 text-[12px] font-medium transition-[background-color,color,box-shadow] duration-150 {selected
                    ? 'bg-[var(--bg-card)] font-semibold text-[var(--fg-primary)] shadow-[var(--shadow-control)]'
                    : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
                >
                  <span
                    class="h-2.5 w-2.5 rounded-full border border-black/20 dark:border-white/25"
                    style="background-color: {swatch}"
                  ></span>
                  {item.label}
                </button>
              {/each}
            </div>
          </div>

          {#if !launcher.isDesktop && launcher.config.accent === "system"}
            <div class="mt-3 flex items-center justify-end gap-2">
              <span class="text-[11px] text-[var(--fg-tertiary)]">Preview Windows accent:</span>
              {#each OS_ACCENT_PRESETS as preset (preset.name)}
                {@const isSelected =
                  launcher.bootstrap.os_theme.accent_hex.toLowerCase() === preset.hex.toLowerCase()}
                <button
                  type="button"
                  onclick={() => launcher.setPreviewAccent(preset.hex, preset.light)}
                  aria-label="Simulate Windows accent {preset.name}"
                  aria-pressed={isSelected}
                  title={preset.name}
                  class="h-5 w-5 rounded-full border border-[var(--border-strong)] transition-transform duration-150 hover:scale-110 {isSelected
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

    <!-- Section 3: Runtime & Service -->
    <section aria-label="Runtime and service settings" class="space-y-2.5">
      <h2 class="text-[13px] font-semibold text-[var(--fg-primary)]">Runtime &amp; Service</h2>

      <div class="surface-card divide-y divide-[var(--border-control)]">
        <div class="flex items-center justify-between gap-4 px-5 py-3.5">
          <div class="min-w-0 flex-1">
            <div class="text-[13px] font-medium text-[var(--fg-primary)]">
              Auto-download &amp; update Core Pack mods on startup
            </div>
            <div class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
              Checks the rolling <code class="mono text-[11px]">mod-assets</code> release against
              <code class="mono text-[11px]">mods-manifest.json</code> and downloads only missing or SHA-256
              outdated mods.
            </div>
          </div>
          <ToggleSwitch
            checked={launcher.config.auto_fetch_core_assets}
            label="Toggle automatic Core Pack mod sync on startup"
            ontoggle={() =>
              launcher.config &&
              launcher.updateConfig({
                auto_fetch_core_assets: !launcher.config.auto_fetch_core_assets
              })}
          />
        </div>

        <div class="flex items-center justify-between gap-4 px-5 py-3.5">
          <div class="min-w-0 flex-1">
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

    <!-- Section 4: Updates & About -->
    <section aria-label="Application updates and rollback" class="space-y-2.5">
      <h2 class="text-[13px] font-semibold text-[var(--fg-primary)]">Updates &amp; About</h2>

      <div class="surface-card px-5 py-4">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-baseline gap-2">
              <span class="text-[13px] font-semibold text-[var(--fg-primary)]">LawnLauncher</span>
              <span class="mono text-[12px] text-[var(--fg-secondary)]">
                v{launcher.bootstrap.app_version}
              </span>
              <span class="text-[12px] text-[var(--fg-tertiary)]">· GPL-3.0</span>
            </div>
            <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
              Updates swap only app binaries and keep <code class="mono text-[11px]">data/</code>,
              <code class="mono text-[11px]">profiles/</code>, and
              <code class="mono text-[11px]">mods/</code> intact.
            </p>
            {#if launcher.updateCheck?.update_available}
              <p class="mt-2 text-[12px] font-medium text-[var(--accent)]">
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
              class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
            >
              <RefreshCw size={13} />
              {launcher.checkingUpdate ? "Checking…" : "Check for Updates"}
            </button>

            {#if launcher.updateCheck?.update_available}
              <button
                type="button"
                onclick={() => launcher.applyUpdate()}
                class="fluent-btn-primary px-3 py-1.5 text-[12px]"
              >
                <DownloadCloud size={13} />
                Install Update
              </button>
            {/if}

            <button
              type="button"
              disabled={!launcher.bootstrap.rollback_app_available}
              onclick={() => launcher.rollbackApp()}
              class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
            >
              <RotateCcw size={13} />
              Roll Back
            </button>
          </div>
        </div>
      </div>
    </section>
  </div>
{/if}
