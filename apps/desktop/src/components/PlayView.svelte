<script lang="ts">
  import {
    AlertTriangle,
    Bot,
    CheckCircle2,
    ChevronDown,
    ChevronRight,
    Globe,
    History,
    Info,
    Network,
    Play,
    Radio,
    RotateCcw,
    Server,
    ShieldAlert,
    ShieldCheck,
    SlidersHorizontal,
    Square,
    Terminal,
    X
  } from "@lucide/svelte";
  import { formatDuration } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";
  import { formatBytes, type LaunchMode } from "../lib/types";
  import ToggleSwitch from "./ToggleSwitch.svelte";

  let showAdvancedMapArgs = $state(false);

  const MODES: {
    id: LaunchMode;
    label: string;
    subtitle: string;
  }[] = [
    {
      id: "official_ea",
      label: "Official EA",
      subtitle: "Stock EA App or RAII modded · 0-UAC first"
    },
    {
      id: "offline_ai",
      label: "Offline AI",
      subtitle: "Garden Ops entry + INSERT Map Loader · 0-UAC"
    },
    {
      id: "gardengate",
      label: "GardenGate",
      subtitle: "Listen Host or Join Client · 0-UAC"
    },
    {
      id: "cypress",
      label: "Cypress",
      subtitle: "Dedicated Server & Client · 0-UAC"
    }
  ];

  const JOIN_TARGETS: { id: "local" | "direct_ip"; label: string }[] = [
    { id: "local", label: "Local" },
    { id: "direct_ip", label: "Direct IP" }
  ];

  const activeServerConfig = $derived(
    launcher.activeMode === "cypress"
      ? (launcher.config?.cypress ?? null)
      : (launcher.config?.gardengate ?? null)
  );

  const activeJoinTarget = $derived<"local" | "direct_ip">(
    activeServerConfig?.role === "direct_ip" ? "direct_ip" : "local"
  );

  const selectedPreset = $derived(
    launcher.bootstrap?.offline_presets.find(
      (p) => p.id === launcher.config?.offline_ai.preset_id
    ) ??
      launcher.bootstrap?.offline_presets[0] ??
      null
  );

  const totalEnabledBytes = $derived(
    launcher.enabledModsInActiveProfile.reduce((sum, m) => sum + (m.size_bytes || 0), 0)
  );

  const isStockOfficial = $derived(
    launcher.activeMode === "official_ea" && !launcher.config?.official_ea_modded
  );

  const primaryCtaLabel = $derived(
    launcher.launching
      ? "Preparing Launch..."
      : launcher.activeMode === "official_ea"
        ? "Launch Official EA"
        : launcher.activeMode === "offline_ai"
          ? "Launch Offline AI"
          : launcher.activeMode === "gardengate"
            ? "Join GardenGate Server"
            : "Join Cypress Server"
  );

  function handleOfflinePresetChange(e: Event) {
    const id = (e.currentTarget as HTMLSelectElement).value;
    const preset = launcher.bootstrap?.offline_presets.find((p) => p.id === id);
    if (!preset || !launcher.config) return;
    launcher.updateConfig({
      offline_ai: {
        ...launcher.config.offline_ai,
        preset_id: preset.id,
        level_path: preset.level_path,
        layer_inclusion: preset.layer_inclusion
      }
    });
  }

  function handleServerPresetChange(mode: "gardengate" | "cypress", e: Event) {
    const id = (e.currentTarget as HTMLSelectElement).value;
    const preset = launcher.bootstrap?.server_presets.find((p) => p.id === id);
    if (!preset || !launcher.config) return;
    if (mode === "cypress") {
      launcher.updateConfig({
        cypress: {
          ...launcher.config.cypress,
          server_preset_id: preset.id,
          server_level_path: preset.level_path,
          server_layer_inclusion: preset.layer_inclusion
        }
      });
    } else {
      launcher.updateConfig({
        gardengate: {
          ...launcher.config.gardengate,
          server_preset_id: preset.id,
          server_level_path: preset.level_path,
          server_layer_inclusion: preset.layer_inclusion
        }
      });
    }
  }

  function updateServerField<K extends keyof NonNullable<typeof activeServerConfig>>(
    mode: "gardengate" | "cypress",
    key: K,
    value: NonNullable<typeof activeServerConfig>[K]
  ) {
    if (!launcher.config) return;
    if (mode === "cypress") {
      launcher.updateConfig({
        cypress: { ...launcher.config.cypress, [key]: value }
      });
    } else {
      launcher.updateConfig({
        gardengate: { ...launcher.config.gardengate, [key]: value }
      });
    }
  }
</script>

{#if launcher.bootstrap && launcher.config}
  <div class="space-y-5">
    {#if launcher.showLkgRollbackBanner && launcher.lastSessionOutcome && launcher.bootstrap.latest_lkg}
      <section
        aria-label="Last-Known-Good crash rollback suggestion"
        class="rounded-[4px] border border-[var(--status-warning)] bg-[var(--bg-card)] px-4 py-3.5"
      >
        <div class="flex flex-wrap items-start justify-between gap-3">
          <div class="flex items-start gap-2.5 text-[13px]">
            <AlertTriangle size={16} class="mt-0.5 shrink-0 text-[var(--status-warning)]" />
            <div>
              <div class="font-semibold text-[var(--fg-primary)]">
                GW1 exited early ({formatDuration(launcher.lastSessionOutcome.duration_secs)}
                {launcher.lastSessionOutcome.exit_code !== null
                  ? `, code ${launcher.lastSessionOutcome.exit_code}`
                  : ""})
              </div>
              <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
                A verified Last-Known-Good snapshot is ready for this preset ({launcher.bootstrap
                  .latest_lkg.enabled_mod_ids.length} mod(s) from a
                {formatDuration(launcher.bootstrap.latest_lkg.session_duration_secs)} clean session).
              </p>
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onclick={async () => {
                await launcher.rollbackLkg();
                await launcher.dismissSessionBanner();
              }}
              class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[var(--accent-fg)] hover:opacity-90"
            >
              <History size={13} />
              Restore Last-Known-Good
            </button>
            <button
              type="button"
              onclick={async () => {
                await launcher.panicReset();
                await launcher.dismissSessionBanner();
              }}
              class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--status-critical)] px-3 py-1.5 text-[12px] font-medium text-[var(--status-critical)] hover:bg-[var(--hover-subtle)]"
            >
              <RotateCcw size={13} />
              Vanilla Reset
            </button>
            <button
              type="button"
              aria-label="Dismiss rollback suggestion"
              onclick={() => launcher.dismissSessionBanner()}
              class="rounded-[4px] p-1 text-[var(--fg-secondary)] hover:bg-[var(--hover-subtle)]"
            >
              <X size={14} />
            </button>
          </div>
        </div>
      </section>
    {/if}

    {#if launcher.proxyWarningMessage}
      <section
        aria-label="Proxy DLL load warning"
        class="flex flex-wrap items-center justify-between gap-3 rounded-[4px] border border-[var(--status-warning)] bg-[var(--bg-card)] px-4 py-3 text-[13px]"
      >
        <div class="flex items-start gap-2.5">
          <AlertTriangle size={16} class="mt-0.5 shrink-0 text-[var(--status-warning)]" />
          <div>
            <span class="font-semibold text-[var(--fg-primary)]">Runtime plugin warning</span>
            <span class="ml-1.5 text-[var(--fg-secondary)]">
              A required module failed to load in your last session: {launcher.proxyWarningMessage}.
              Check Diagnostics &rarr; <code class="mono text-[12px]">dinput8-proxy.log</code>.
            </span>
          </div>
        </div>
        <button
          type="button"
          onclick={() => (launcher.activeTab = "diagnostics")}
          class="whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-2.5 py-1 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
        >
          Open Diagnostics
        </button>
      </section>
    {/if}

    <!-- 4-Mode Segmented Launcher Bar -->
    <section aria-label="Launch mode selection">
      <div
        role="tablist"
        aria-label="Launch modes"
        class="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4"
      >
        {#each MODES as mode (mode.id)}
          {@const selected = launcher.activeMode === mode.id}
          <button
            type="button"
            role="tab"
            aria-selected={selected}
            onclick={() => launcher.selectMode(mode.id)}
            class="relative flex items-center rounded-[4px] border px-3 py-2 text-left transition-colors {selected
              ? 'border-[var(--accent)] bg-[var(--bg-accent-subtle)]'
              : 'border-[var(--border-control)] bg-[var(--bg-panel)] hover:border-[var(--border-strong)] hover:bg-[var(--hover-subtle)]'}"
          >
            {#if selected}
              <span
                aria-hidden="true"
                class="absolute left-3 right-3 top-0 h-[2px] rounded-b-full bg-[var(--accent)]"
              ></span>
            {/if}
            <div class="flex w-full items-center justify-between gap-2">
              <span
                class="flex items-center gap-2 text-[13px] font-semibold text-[var(--fg-primary)]"
              >
                {#if mode.id === "official_ea"}
                  <Globe
                    size={15}
                    class={selected ? "text-[var(--accent)]" : "text-[var(--fg-secondary)]"}
                  />
                {:else if mode.id === "offline_ai"}
                  <Bot
                    size={15}
                    class={selected ? "text-[var(--accent)]" : "text-[var(--fg-secondary)]"}
                  />
                {:else if mode.id === "gardengate"}
                  <Network
                    size={15}
                    class={selected ? "text-[var(--accent)]" : "text-[var(--fg-secondary)]"}
                  />
                {:else}
                  <Radio
                    size={15}
                    class={selected ? "text-[var(--accent)]" : "text-[var(--fg-secondary)]"}
                  />
                {/if}
                {mode.label}
              </span>
              {#if mode.id === "cypress" && launcher.cypressServer.running}
                <span
                  class="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--status-nominal)]"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-[var(--status-nominal)]"></span>
                  Live
                </span>
              {/if}
            </div>
          </button>
        {/each}
      </div>
    </section>

    <!-- Primary Workbench Grid -->
    <div class="grid grid-cols-1 gap-5 lg:grid-cols-12">
      <!-- Left: Contextual Mode Settings + Profile Binding -->
      <section
        class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-5 lg:col-span-8"
      >
        <!-- Mode-Locked Preset Summary Bar -->
        <div
          class="flex flex-wrap items-center justify-between gap-4 border-b border-[var(--border-control)] pb-4"
        >
          <div class="min-w-[220px] flex-1">
            <div class="text-[12px] font-medium text-[var(--fg-secondary)]">
              Mod Preset ({launcher.formatMode(launcher.activeMode)})
            </div>
            <div class="mt-0.5 flex flex-wrap items-baseline gap-2">
              <span class="text-[14px] font-semibold text-[var(--fg-primary)]">
                {launcher.activeProfile?.name ?? "Default"}
              </span>
              <span class="tabular text-[12px] text-[var(--fg-secondary)]">
                · {launcher.enabledModsInActiveProfile.length} enabled
              </span>
            </div>
          </div>
          <button
            type="button"
            onclick={() => launcher.openModsForActiveMode()}
            class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[13px] font-medium text-[var(--fg-primary)] transition-colors hover:bg-[var(--hover-subtle)]"
          >
            <SlidersHorizontal size={14} />
            Configure Mods
          </button>
        </div>

        <!-- Contextual Controls per Launch Mode -->
        <div class="pt-4">
          {#if launcher.activeMode === "official_ea"}
            <div class="space-y-4">
              <div>
                <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
                  Official EA App Launch
                </h2>
                <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
                  Private server plugins and proxy DLLs are automatically removed before launching
                  through the EA App.
                </p>
              </div>

              <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <button
                  type="button"
                  onclick={() => launcher.updateConfig({ official_ea_modded: false })}
                  class="rounded-[4px] border px-3.5 py-3 text-left transition-colors {!launcher
                    .config.official_ea_modded
                    ? 'border-[var(--accent)] bg-[var(--bg-accent-subtle)]'
                    : 'border-[var(--border-control)] bg-[var(--bg-panel)] hover:bg-[var(--hover-subtle)]'}"
                >
                  <div
                    class="flex items-center justify-between text-[13px] font-semibold text-[var(--fg-primary)]"
                  >
                    <span>Stock Vanilla</span>
                    {#if !launcher.config.official_ea_modded}
                      <CheckCircle2 size={14} class="text-[var(--status-nominal)]" />
                    {/if}
                  </div>
                  <p class="mt-1 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
                    Launches clean with no mods or custom data paths active. Safest for stock online
                    matchmaking.
                  </p>
                </button>

                <button
                  type="button"
                  onclick={() => launcher.updateConfig({ official_ea_modded: true })}
                  class="rounded-[4px] border px-3.5 py-3 text-left transition-colors {launcher
                    .config.official_ea_modded
                    ? 'border-[var(--accent)] bg-[var(--bg-accent-subtle)]'
                    : 'border-[var(--border-control)] bg-[var(--bg-panel)] hover:bg-[var(--hover-subtle)]'}"
                >
                  <div
                    class="flex items-center justify-between text-[13px] font-semibold text-[var(--fg-primary)]"
                  >
                    <span>Modded Official</span>
                    {#if launcher.config.official_ea_modded}
                      <CheckCircle2 size={14} class="text-[var(--accent)]" />
                    {/if}
                  </div>
                  <p class="mt-1 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
                    Applies your safe visual/QoL preset through the EA App and restores your normal
                    environment automatically when you exit.
                  </p>
                </button>
              </div>

              {#if launcher.config.official_ea_modded}
                <div
                  class="flex flex-wrap items-center justify-between gap-3 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3.5 py-2.5"
                >
                  <div class="min-w-0 flex-1 text-[12px] text-[var(--fg-secondary)]">
                    <span class="font-medium text-[var(--fg-primary)]">
                      Mods not showing up via EA App?
                    </span>
                    Restart the EA Background Service once with administrator permission to clear its
                    cached launch path.
                  </div>
                  <button
                    type="button"
                    onclick={() => launcher.restartEaServiceUac()}
                    class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
                  >
                    <ShieldAlert size={13} class="text-[var(--status-warning)]" />
                    Restart EA Service (Admin)
                  </button>
                </div>
              {/if}
            </div>
          {:else if launcher.activeMode === "offline_ai"}
            <div class="space-y-4">
              <div>
                <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
                  Offline AI &amp; Map Loader
                </h2>
                <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
                  Boots directly into a safe Garden Ops map with PvZ GW Map Loader armed. No EA App
                  or administrator privileges required.
                </p>
              </div>

              <!-- High-Visibility Garden Ops & INSERT Map Loader Callout -->
              <div
                class="rounded-[4px] border border-[var(--border-accent-subtle)] bg-[var(--bg-accent-subtle)] px-4 py-3 text-[12px] leading-relaxed"
              >
                <div class="flex items-start gap-2.5">
                  <Info size={15} class="mt-0.5 shrink-0 text-[var(--accent)]" />
                  <div class="space-y-1 text-[var(--fg-secondary)]">
                    <div class="text-[13px] font-semibold text-[var(--fg-primary)]">
                      How to start AI bot matches in Offline AI
                    </div>
                    <p>
                      Cold launch opens <strong class="text-[var(--fg-primary)]">Garden Ops</strong>
                      first so GW1 initializes reliably (vanilla Garden Ops has no friendly AI teammates).
                    </p>
                    <p>
                      Once spawned into Garden Ops, press
                      <kbd
                        class="mono mx-0.5 rounded-[3px] border border-[var(--border-strong)] bg-[var(--bg-card)] px-1.5 py-0.5 text-[11px] font-semibold text-[var(--fg-primary)]"
                      >
                        INSERT
                      </kbd>
                      to open <strong class="text-[var(--fg-primary)]">PvZ GW Map Loader</strong>
                      and switch to
                      <strong class="text-[var(--fg-primary)]">Team Vanquish</strong>,
                      <strong class="text-[var(--fg-primary)]">Suburbination</strong>, or
                      <strong class="text-[var(--fg-primary)]">Gardens &amp; Graveyards</strong>
                      with full AI bots.
                    </p>
                  </div>
                </div>
              </div>

              <div>
                <label
                  for="offline-preset-select"
                  class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                >
                  Initial Garden Ops Entry Map
                </label>
                <select
                  id="offline-preset-select"
                  value={launcher.config.offline_ai.preset_id}
                  onchange={handleOfflinePresetChange}
                  class="mt-1.5 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3 py-2 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                >
                  {#each launcher.bootstrap.offline_presets as preset (preset.id)}
                    <option value={preset.id}>{preset.label}</option>
                  {/each}
                </select>
                {#if selectedPreset}
                  <p class="mt-1 text-[11px] text-[var(--fg-secondary)]">{selectedPreset.notes}</p>
                {/if}
              </div>

              <!-- Explicit AI Bots Control Card -->
              <div
                class="flex items-start justify-between gap-4 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3.5 py-3"
              >
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-2">
                    <Bot size={14} class="text-[var(--accent)]" />
                    <span class="text-[13px] font-semibold text-[var(--fg-primary)]">AI Bots</span>
                    <span class="mono text-[11px] text-[var(--fg-secondary)]">
                      {launcher.aiBotsEnabled
                        ? "ON · Max 24v24 (PrivatePlayGW1)"
                        : "OFF · Stock solo"}
                    </span>
                  </div>
                  <p class="mt-1 text-[12px] leading-snug text-[var(--fg-secondary)]">
                    Bot count is fixed at 24v24 max by <code class="mono text-[11px]">
                      PrivatePlayGW1
                    </code>
                    and activates in Team Vanquish, Suburbination, and Gardens &amp; Graveyards after
                    switching via <kbd class="mono text-[11px]">INSERT</kbd>.
                  </p>
                </div>
                <ToggleSwitch
                  checked={launcher.aiBotsEnabled}
                  label="Toggle AI Bots (PrivatePlayGW1)"
                  className="mt-0.5"
                  ontoggle={() => launcher.toggleAiBots(!launcher.aiBotsEnabled)}
                />
              </div>

              <!-- Collapsible Advanced Map Arguments -->
              <div class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)]">
                <button
                  type="button"
                  aria-expanded={showAdvancedMapArgs}
                  onclick={() => (showAdvancedMapArgs = !showAdvancedMapArgs)}
                  class="flex w-full items-center justify-between px-3.5 py-2 text-[12px] font-medium text-[var(--fg-secondary)] transition-colors hover:text-[var(--fg-primary)]"
                >
                  <span class="flex items-center gap-1.5">
                    {#if showAdvancedMapArgs}
                      <ChevronDown size={14} />
                    {:else}
                      <ChevronRight size={14} />
                    {/if}
                    Advanced map arguments
                  </span>
                  <span class="mono text-[11px] text-[var(--fg-secondary)]">
                    {launcher.config.offline_ai.layer_inclusion}
                  </span>
                </button>

                {#if showAdvancedMapArgs}
                  <div class="space-y-3 border-t border-[var(--border-control)] px-3.5 py-3">
                    <div>
                      <label
                        for="offline-level-path"
                        class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                      >
                        Level Path
                      </label>
                      <input
                        id="offline-level-path"
                        type="text"
                        value={launcher.config.offline_ai.level_path}
                        oninput={(e) =>
                          launcher.config &&
                          launcher.updateConfig({
                            offline_ai: {
                              ...launcher.config.offline_ai,
                              level_path: e.currentTarget.value
                            }
                          })}
                        class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[12px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                      />
                    </div>
                    <div>
                      <label
                        for="offline-layer-inclusion"
                        class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                      >
                        Inclusion Layer
                      </label>
                      <input
                        id="offline-layer-inclusion"
                        type="text"
                        value={launcher.config.offline_ai.layer_inclusion}
                        oninput={(e) =>
                          launcher.config &&
                          launcher.updateConfig({
                            offline_ai: {
                              ...launcher.config.offline_ai,
                              layer_inclusion: e.currentTarget.value
                            }
                          })}
                        class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[12px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                      />
                    </div>
                  </div>
                {/if}
              </div>

              <label
                class="flex cursor-pointer items-center gap-2.5 pt-0.5 text-[13px] text-[var(--fg-primary)]"
              >
                <input
                  type="checkbox"
                  checked={launcher.config.offline_ai.enable_cinematic_tools}
                  onchange={(e) =>
                    launcher.config &&
                    launcher.updateConfig({
                      offline_ai: {
                        ...launcher.config.offline_ai,
                        enable_cinematic_tools: e.currentTarget.checked
                      }
                    })}
                  class="h-4 w-4 accent-[var(--accent)]"
                />
                <span>
                  Enable GW1 Cinematic Tools
                  <span class="ml-1 text-[12px] text-[var(--fg-secondary)]">
                    (free-cam &amp; HUD toggle)
                  </span>
                </span>
              </label>
            </div>
          {:else if launcher.activeMode === "gardengate"}
            {@const gg = launcher.config.gardengate}
            <div class="space-y-4">
              <div>
                <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
                  GardenGate Private Server
                </h2>
                <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
                  Host an in-client Listen Server or join a local, LAN, or remote GardenGate server.
                  Only <code class="mono text-[12px]">GardenGate_GW1.dll</code> is loaded.
                </p>
              </div>

              <!-- (1) GardenGate Listen Host -->
              <div
                class="space-y-3 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-4"
              >
                <div class="flex flex-wrap items-start justify-between gap-3">
                  <div class="min-w-0 flex-1">
                    <div
                      class="flex items-center gap-2 text-[13px] font-semibold text-[var(--fg-primary)]"
                    >
                      <Server size={14} class="text-[var(--accent)]" />
                      Listen Host — Host &amp; Play
                    </div>
                    <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
                      Runs an in-client Listen Server (one GW1 instance per PC). Share your IP &amp;
                      UDP port so friends can join via Direct IP.
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={launcher.launching}
                    onclick={() => launcher.hostAndPlayGardenGate()}
                    class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[var(--accent-fg)] hover:opacity-90 disabled:opacity-50"
                  >
                    <Play size={13} />
                    Host &amp; Play (GardenGate)
                  </button>
                </div>

                <div class="grid grid-cols-1 gap-3 sm:grid-cols-12">
                  <div class="sm:col-span-5">
                    <label
                      for="gg-host-preset"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Host Map &amp; Mode Preset
                    </label>
                    <select
                      id="gg-host-preset"
                      value={gg.server_preset_id}
                      onchange={(e) => handleServerPresetChange("gardengate", e)}
                      class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                    >
                      {#each launcher.bootstrap.server_presets as preset (preset.id)}
                        <option value={preset.id}>{preset.label}</option>
                      {/each}
                    </select>
                  </div>

                  <div class="sm:col-span-2">
                    <label
                      for="gg-host-port"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      UDP Port
                    </label>
                    <input
                      id="gg-host-port"
                      type="number"
                      min="1"
                      max="65535"
                      value={gg.port}
                      oninput={(e) =>
                        updateServerField(
                          "gardengate",
                          "port",
                          Number.parseInt(e.currentTarget.value, 10) || 25200
                        )}
                      class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                    />
                  </div>

                  <div class="sm:col-span-2">
                    <label
                      for="gg-host-max-players"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Max Players
                    </label>
                    <input
                      id="gg-host-max-players"
                      type="number"
                      min="2"
                      max="24"
                      value={gg.max_players ?? 24}
                      oninput={(e) => {
                        const parsed = Number.parseInt(e.currentTarget.value, 10);
                        const clamped = Number.isNaN(parsed)
                          ? 24
                          : Math.min(24, Math.max(2, parsed));
                        updateServerField("gardengate", "max_players", clamped);
                      }}
                      title="Passes -Network.MaxClientCount (2-24 human slots); AI bot counts are fixed inside PrivatePlayGW1.fbmod"
                      class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                    />
                  </div>

                  <div class="sm:col-span-3">
                    <label
                      for="gg-host-password"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Password (optional)
                    </label>
                    <input
                      id="gg-host-password"
                      type="password"
                      value={gg.server_password}
                      oninput={(e) =>
                        updateServerField("gardengate", "server_password", e.currentTarget.value)}
                      placeholder="Leave blank if open"
                      class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                    />
                  </div>
                </div>
                <p class="text-[11px] text-[var(--fg-secondary)]">
                  Max Players sets human client slots (<code class="mono">
                    -Network.MaxClientCount
                  </code>, 2–24). AI bot counts are baked into
                  <code class="mono">PrivatePlayGW1.fbmod</code>.
                </p>
              </div>

              <!-- (2) GardenGate Join Server Client -->
              <div
                class="space-y-3 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-4"
              >
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div class="text-[13px] font-semibold text-[var(--fg-primary)]">
                      Join GardenGate Server
                    </div>
                    <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
                      Connect to a local Docker/dedicated server or a friend&apos;s Direct IP.
                    </p>
                  </div>

                  <div
                    role="radiogroup"
                    aria-label="GardenGate join target"
                    class="inline-flex rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-0.5"
                  >
                    {#each JOIN_TARGETS as target (target.id)}
                      {@const active = activeJoinTarget === target.id}
                      <button
                        type="button"
                        role="radio"
                        aria-checked={active}
                        onclick={() => updateServerField("gardengate", "role", target.id)}
                        class="whitespace-nowrap rounded-[3px] px-3 py-1 text-[12px] font-medium transition-colors {active
                          ? 'bg-[var(--accent)] font-semibold text-[var(--accent-fg)]'
                          : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
                      >
                        {target.label}
                      </button>
                    {/each}
                  </div>
                </div>

                <div class="grid grid-cols-1 gap-3 sm:grid-cols-12">
                  <div class="sm:col-span-5">
                    <label
                      for="gg-client-ip"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Server IP Address
                    </label>
                    <input
                      id="gg-client-ip"
                      type="text"
                      disabled={activeJoinTarget === "local"}
                      value={activeJoinTarget === "local" ? "127.0.0.1" : gg.target_ip}
                      oninput={(e) =>
                        updateServerField("gardengate", "target_ip", e.currentTarget.value)}
                      placeholder="192.168.1.50"
                      class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
                    />
                  </div>

                  <div class="sm:col-span-3">
                    <label
                      for="gg-client-port"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Port
                    </label>
                    <input
                      id="gg-client-port"
                      type="number"
                      min="1"
                      max="65535"
                      disabled={activeJoinTarget === "local"}
                      value={gg.port}
                      oninput={(e) =>
                        updateServerField(
                          "gardengate",
                          "port",
                          Number.parseInt(e.currentTarget.value, 10) || 25200
                        )}
                      class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
                    />
                  </div>

                  <div class="sm:col-span-4">
                    <label
                      for="gg-player-name"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Player Name
                    </label>
                    <input
                      id="gg-player-name"
                      type="text"
                      value={gg.player_name}
                      oninput={(e) =>
                        updateServerField("gardengate", "player_name", e.currentTarget.value)}
                      placeholder="LawnPlayer"
                      class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                    />
                    {#if !gg.player_name.trim()}
                      <p class="mt-1 text-[11px] text-[var(--status-warning)]">
                        Player Name is required to join.
                      </p>
                    {/if}
                  </div>
                </div>

                <!-- AI Bots & Overlay Toggles -->
                <div
                  class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-control)] pt-3"
                >
                  <div class="flex flex-wrap gap-5 text-[13px] text-[var(--fg-primary)]">
                    <label class="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={gg.enable_map_loader}
                        onchange={(e) =>
                          updateServerField(
                            "gardengate",
                            "enable_map_loader",
                            e.currentTarget.checked
                          )}
                        class="h-4 w-4 accent-[var(--accent)]"
                      />
                      <span>Enable Map Loader (<kbd class="mono text-[11px]">INSERT</kbd>)</span>
                    </label>
                    <label class="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={gg.enable_cinematic_tools}
                        onchange={(e) =>
                          updateServerField(
                            "gardengate",
                            "enable_cinematic_tools",
                            e.currentTarget.checked
                          )}
                        class="h-4 w-4 accent-[var(--accent)]"
                      />
                      <span>Enable Cinematic Tools</span>
                    </label>
                  </div>

                  <div class="flex items-center gap-2.5 text-[12px]">
                    <span class="text-[var(--fg-secondary)]">
                      AI Bots ({launcher.aiBotsEnabled ? "Max · 24v24" : "Off"})
                    </span>
                    <ToggleSwitch
                      checked={launcher.aiBotsEnabled}
                      label="Toggle AI Bots for GardenGate"
                      ontoggle={() => launcher.toggleAiBots(!launcher.aiBotsEnabled)}
                    />
                  </div>
                </div>
              </div>
            </div>
          {:else if launcher.activeMode === "cypress"}
            {@const cy = launcher.config.cypress}
            <div class="space-y-4">
              <div>
                <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
                  Cypress Dedicated Server &amp; Client
                </h2>
                <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
                  Run a managed background Cypress Dedicated Server on this PC and join it locally,
                  or connect directly to a remote Cypress server.
                </p>
              </div>

              <div
                class="flex items-start gap-2.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3.5 py-2.5 text-[12px] text-[var(--fg-secondary)]"
              >
                <Info size={14} class="mt-0.5 shrink-0 text-[var(--accent)]" />
                <div class="leading-snug">
                  <span class="font-medium text-[var(--fg-primary)]">
                    Upstream Cypress GW1 hosting note:
                  </span>
                  Upstream <code class="mono text-[11px]">Cypress_GW1.dll</code> currently has an
                  incomplete GW1 server hook (<code class="mono text-[11px]">
                    fb_EnginePeer_init
                  </code>
                  / <code class="mono text-[11px]">fb_Server_start</code>) that can cause
                  <code class="mono text-[11px]">Disconnect: No Reply</code> on self-hosted servers.
                  For working local GW1 hosting today, use
                  <button
                    type="button"
                    onclick={() => launcher.selectMode("gardengate")}
                    class="font-medium text-[var(--accent)] underline-offset-2 hover:underline"
                  >
                    GardenGate Listen Host
                  </button>, or inspect
                  <button
                    type="button"
                    onclick={() => launcher.openCypressServerLogs()}
                    class="mono font-medium text-[var(--accent)] underline-offset-2 hover:underline"
                  >
                    cypress-server.log
                  </button>.
                </div>
              </div>

              <!-- (1) Managed Cypress Dedicated Server -->
              <div
                class="space-y-3 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-4"
              >
                <div class="flex flex-wrap items-start justify-between gap-3">
                  <div class="min-w-0 flex-1">
                    <div
                      class="flex flex-wrap items-center gap-2 text-[13px] font-semibold text-[var(--fg-primary)]"
                    >
                      <Server size={14} class="text-[var(--accent)]" />
                      <span>Managed Cypress Dedicated Server</span>
                      {#if launcher.cypressServer.running}
                        <span
                          class="mono inline-flex items-center gap-1.5 text-[11px] font-medium text-[var(--status-nominal)]"
                        >
                          <span class="h-1.5 w-1.5 rounded-full bg-[var(--status-nominal)]"></span>
                          Running · PID {launcher.cypressServer.pid ?? "—"} · UDP
                          {launcher.cypressServer.port}
                        </span>
                      {:else}
                        <span class="mono text-[11px] font-normal text-[var(--fg-secondary)]">
                          Stopped
                        </span>
                      {/if}
                    </div>
                    <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
                      {#if launcher.cypressServer.running}
                        Active map: {launcher.cypressServer.level_label || cy.server_level_path}
                      {:else}
                        Starts a headless-capable <code class="mono text-[11px]">-server</code>
                        instance you can join from this PC or LAN.
                      {/if}
                    </p>
                  </div>

                  {#if launcher.cypressServer.running}
                    <button
                      type="button"
                      disabled={launcher.stoppingCypressServer}
                      onclick={() => launcher.stopCypressServer()}
                      class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--status-critical)] bg-[var(--bg-card)] px-3 py-1.5 text-[12px] font-semibold text-[var(--status-critical)] hover:bg-[var(--hover-subtle)] disabled:opacity-50"
                    >
                      <Square size={12} />
                      {launcher.stoppingCypressServer ? "Stopping..." : "Stop Cypress Server"}
                    </button>
                  {:else}
                    <button
                      type="button"
                      disabled={launcher.startingCypressServer || launcher.launching}
                      onclick={() => launcher.startCypressServer()}
                      class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[var(--accent-fg)] hover:opacity-90 disabled:opacity-50"
                    >
                      <Play size={13} />
                      {launcher.startingCypressServer ? "Starting..." : "Start Cypress Server"}
                    </button>
                  {/if}
                </div>

                <div class="grid grid-cols-1 gap-3 sm:grid-cols-12">
                  <div class="sm:col-span-5">
                    <label
                      for="cy-server-preset"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Server Map &amp; Mode Preset
                    </label>
                    <select
                      id="cy-server-preset"
                      disabled={launcher.cypressServer.running}
                      value={cy.server_preset_id}
                      onchange={(e) => handleServerPresetChange("cypress", e)}
                      class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
                    >
                      {#each launcher.bootstrap.server_presets as preset (preset.id)}
                        <option value={preset.id}>{preset.label}</option>
                      {/each}
                    </select>
                  </div>

                  <div class="sm:col-span-2">
                    <label
                      for="cy-server-port"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Server Port
                    </label>
                    <input
                      id="cy-server-port"
                      type="number"
                      min="1"
                      max="65535"
                      disabled={launcher.cypressServer.running}
                      value={cy.port}
                      oninput={(e) =>
                        updateServerField(
                          "cypress",
                          "port",
                          Number.parseInt(e.currentTarget.value, 10) || 25201
                        )}
                      class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
                    />
                  </div>

                  <div class="sm:col-span-2">
                    <label
                      for="cy-server-max-players"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Max Players
                    </label>
                    <input
                      id="cy-server-max-players"
                      type="number"
                      min="2"
                      max="24"
                      disabled={launcher.cypressServer.running}
                      value={cy.max_players ?? 24}
                      oninput={(e) => {
                        const parsed = Number.parseInt(e.currentTarget.value, 10);
                        const clamped = Number.isNaN(parsed)
                          ? 24
                          : Math.min(24, Math.max(2, parsed));
                        updateServerField("cypress", "max_players", clamped);
                      }}
                      title="Passes -Network.MaxClientCount (2-24 human slots); AI bot counts are fixed inside PrivatePlayGW1.fbmod"
                      class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
                    />
                  </div>

                  <div class="sm:col-span-3">
                    <label
                      for="cy-server-password"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Password (optional)
                    </label>
                    <input
                      id="cy-server-password"
                      type="password"
                      disabled={launcher.cypressServer.running}
                      value={cy.server_password}
                      oninput={(e) =>
                        updateServerField("cypress", "server_password", e.currentTarget.value)}
                      placeholder="Leave blank if open"
                      class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
                    />
                  </div>
                </div>

                <div class="flex flex-wrap items-center justify-between gap-2">
                  <label
                    class="flex cursor-pointer items-center gap-2 text-[12px] text-[var(--fg-secondary)]"
                  >
                    <input
                      type="checkbox"
                      disabled={launcher.cypressServer.running}
                      checked={cy.server_console}
                      onchange={(e) =>
                        updateServerField("cypress", "server_console", e.currentTarget.checked)}
                      class="h-3.5 w-3.5 accent-[var(--accent)]"
                    />
                    <Terminal size={13} />
                    <span>
                      Show Frostbite server console window (<code class="mono text-[11px]">
                        -console
                      </code>)
                    </span>
                  </label>
                  <span class="text-[11px] text-[var(--fg-secondary)]">
                    Output logged to <code class="mono">data\logs\cypress-server.log</code>
                  </span>
                </div>
              </div>

              <!-- (2) Join Cypress Server Client -->
              <div
                class="space-y-3 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-4"
              >
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div class="text-[13px] font-semibold text-[var(--fg-primary)]">
                      Join Cypress Server Client
                    </div>
                    <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
                      Connect to your local Cypress server or enter a remote host IP.
                    </p>
                  </div>

                  <div
                    role="radiogroup"
                    aria-label="Cypress join target"
                    class="inline-flex rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-0.5"
                  >
                    {#each JOIN_TARGETS as target (target.id)}
                      {@const active = activeJoinTarget === target.id}
                      <button
                        type="button"
                        role="radio"
                        aria-checked={active}
                        onclick={() => updateServerField("cypress", "role", target.id)}
                        class="whitespace-nowrap rounded-[3px] px-3 py-1 text-[12px] font-medium transition-colors {active
                          ? 'bg-[var(--accent)] font-semibold text-[var(--accent-fg)]'
                          : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
                      >
                        {target.label}
                      </button>
                    {/each}
                  </div>
                </div>

                {#if activeJoinTarget === "local" && !launcher.cypressServer.running}
                  <div
                    class="flex flex-wrap items-center justify-between gap-3 rounded-[4px] border border-[var(--status-warning)] bg-[var(--bg-card)] px-3.5 py-2.5 text-[12px]"
                  >
                    <div class="flex items-center gap-2 text-[var(--fg-secondary)]">
                      <AlertTriangle size={14} class="shrink-0 text-[var(--status-warning)]" />
                      <span>
                        Local Cypress server is currently stopped. Start it first or launch both in
                        one step.
                      </span>
                    </div>
                    <button
                      type="button"
                      disabled={launcher.startingCypressServer || launcher.launching}
                      onclick={() => launcher.startAndJoinCypress()}
                      class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-3 py-1 text-[12px] font-semibold text-[var(--accent-fg)] hover:opacity-90 disabled:opacity-50"
                    >
                      <Play size={12} />
                      Start Server &amp; Join
                    </button>
                  </div>
                {/if}

                <div class="grid grid-cols-1 gap-3 sm:grid-cols-12">
                  <div class="sm:col-span-5">
                    <label
                      for="cy-client-ip"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Server IP Address
                    </label>
                    <input
                      id="cy-client-ip"
                      type="text"
                      disabled={activeJoinTarget === "local"}
                      value={activeJoinTarget === "local" ? "127.0.0.1" : cy.target_ip}
                      oninput={(e) =>
                        updateServerField("cypress", "target_ip", e.currentTarget.value)}
                      placeholder="192.168.1.50"
                      class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
                    />
                  </div>

                  <div class="sm:col-span-3">
                    <label
                      for="cy-client-port"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Port
                    </label>
                    <input
                      id="cy-client-port"
                      type="number"
                      min="1"
                      max="65535"
                      disabled={activeJoinTarget === "local"}
                      value={activeJoinTarget === "local" && launcher.cypressServer.running
                        ? launcher.cypressServer.port
                        : cy.port}
                      oninput={(e) =>
                        updateServerField(
                          "cypress",
                          "port",
                          Number.parseInt(e.currentTarget.value, 10) || 25201
                        )}
                      class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
                    />
                  </div>

                  <div class="sm:col-span-4">
                    <label
                      for="cy-player-name"
                      class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                    >
                      Player Name
                    </label>
                    <input
                      id="cy-player-name"
                      type="text"
                      value={cy.player_name}
                      oninput={(e) =>
                        updateServerField("cypress", "player_name", e.currentTarget.value)}
                      placeholder="LawnPlayer"
                      class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                    />
                    {#if !cy.player_name.trim()}
                      <p class="mt-1 text-[11px] text-[var(--status-warning)]">
                        Player Name is required to join.
                      </p>
                    {/if}
                  </div>
                </div>

                <!-- AI Bots & Overlay Toggles -->
                <div
                  class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-control)] pt-3"
                >
                  <div class="flex flex-wrap gap-5 text-[13px] text-[var(--fg-primary)]">
                    <label class="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={cy.enable_map_loader}
                        onchange={(e) =>
                          updateServerField(
                            "cypress",
                            "enable_map_loader",
                            e.currentTarget.checked
                          )}
                        class="h-4 w-4 accent-[var(--accent)]"
                      />
                      <span>Enable Map Loader (<kbd class="mono text-[11px]">INSERT</kbd>)</span>
                    </label>
                    <label class="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={cy.enable_cinematic_tools}
                        onchange={(e) =>
                          updateServerField(
                            "cypress",
                            "enable_cinematic_tools",
                            e.currentTarget.checked
                          )}
                        class="h-4 w-4 accent-[var(--accent)]"
                      />
                      <span>Enable Cinematic Tools</span>
                    </label>
                  </div>

                  <div class="flex items-center gap-2.5 text-[12px]">
                    <span class="text-[var(--fg-secondary)]">
                      AI Bots ({launcher.aiBotsEnabled ? "Max · 24v24" : "Off"})
                    </span>
                    <ToggleSwitch
                      checked={launcher.aiBotsEnabled}
                      label="Toggle AI Bots for Cypress"
                      ontoggle={() => launcher.toggleAiBots(!launcher.aiBotsEnabled)}
                    />
                  </div>
                </div>
              </div>
            </div>
          {/if}
        </div>
      </section>

      <!-- Right: Launch Action & Active Preset Summary -->
      <aside
        class="flex flex-col justify-between rounded-[4px] border border-[var(--border-strong)] bg-[var(--bg-card)] p-5 lg:col-span-4"
      >
        <div>
          <div class="flex items-center justify-between gap-2">
            <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Launch Summary</h2>
            {#if launcher.bootstrap.discovery.exe_valid}
              <span
                class="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--status-nominal)]"
              >
                <CheckCircle2 size={12} />
                Ready
              </span>
            {:else}
              <span
                class="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--status-warning)]"
              >
                <AlertTriangle size={12} />
                Set game path
              </span>
            {/if}
          </div>
          <dl class="mt-3 space-y-2 text-[13px]">
            <div class="flex items-center justify-between gap-2">
              <dt class="text-[var(--fg-secondary)]">Mode</dt>
              <dd class="font-medium text-[var(--fg-primary)]">
                {launcher.formatMode(launcher.activeMode)}
              </dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="text-[var(--fg-secondary)]">Preset</dt>
              <dd class="truncate font-medium text-[var(--fg-primary)]">
                {launcher.activeProfile?.name ?? "None"}
              </dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="text-[var(--fg-secondary)]">Active Mods</dt>
              <dd class="tabular text-[var(--fg-primary)]">
                {#if isStockOfficial}
                  0 (Stock Vanilla)
                {:else}
                  {launcher.enabledModsInActiveProfile.length} · {formatBytes(totalEnabledBytes)}
                {/if}
              </dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="text-[var(--fg-secondary)]">Plugins</dt>
              <dd class="text-[var(--fg-primary)]">
                {launcher.activeMode === "official_ea" ? "Disabled (Clean)" : "Verified"}
              </dd>
            </div>
            {#if launcher.activeMode === "cypress"}
              <div class="flex items-center justify-between gap-2">
                <dt class="text-[var(--fg-secondary)]">Local Server</dt>
                <dd
                  class="mono text-[12px] {launcher.cypressServer.running
                    ? 'text-[var(--status-nominal)]'
                    : 'text-[var(--fg-secondary)]'}"
                >
                  {launcher.cypressServer.running
                    ? `UDP ${launcher.cypressServer.port}`
                    : "Stopped"}
                </dd>
              </div>
            {/if}
          </dl>

          <!-- Enabled Mods Compact List -->
          <div class="mt-4 border-t border-[var(--border-control)] pt-3">
            <div class="text-[12px] font-medium text-[var(--fg-secondary)]">Load Order</div>
            {#if isStockOfficial}
              <p class="mt-1.5 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
                Stock Official EA launches without mods so online matchmaking stays completely
                vanilla.
              </p>
            {:else if launcher.enabledModsInActiveProfile.length === 0}
              <p class="mt-1.5 text-[12px] text-[var(--fg-secondary)]">
                No mods enabled in this preset.
              </p>
            {:else}
              <ol
                class="mt-1.5 max-h-[200px] space-y-1 overflow-y-auto pr-1 text-[12px] text-[var(--fg-primary)]"
              >
                {#each launcher.enabledModsInActiveProfile as mod, idx (mod.id)}
                  <li class="flex items-center justify-between gap-2">
                    <span class="truncate">
                      <span class="mono mr-1.5 text-[var(--fg-secondary)]">{idx + 1}.</span>
                      {mod.name}
                    </span>
                    <span class="mono shrink-0 text-[11px] text-[var(--fg-secondary)]">
                      {mod.fbmod_version ? `v${mod.fbmod_version}` : mod.format}
                    </span>
                  </li>
                {/each}
              </ol>
            {/if}
          </div>
        </div>

        <div class="mt-5 space-y-3 border-t border-[var(--border-control)] pt-4">
          {#if launcher.frostyProgress}
            <div class="space-y-1.5">
              <div class="flex items-center justify-between text-[12px]">
                <span class="truncate text-[var(--fg-primary)]">
                  {launcher.frostyProgress.message}
                </span>
                <span class="mono shrink-0 text-[var(--fg-secondary)]">
                  {launcher.frostyProgress.percent}%
                </span>
              </div>
              <div class="h-[3px] w-full overflow-hidden rounded-full bg-[var(--border-control)]">
                <div
                  class="h-full bg-[var(--accent)] transition-all duration-200"
                  style="width: {launcher.frostyProgress.percent}%"
                ></div>
              </div>
            </div>
          {:else if launcher.lastSessionOutcome}
            <div class="flex items-center gap-2 text-[12px] text-[var(--fg-secondary)]">
              <ShieldCheck size={14} class="shrink-0 text-[var(--status-nominal)]" />
              <span class="tabular">
                Last session: {formatDuration(launcher.lastSessionOutcome.duration_secs)}
                {launcher.lastSessionOutcome.qualified_for_lkg ? " · Snapshot saved" : ""}
              </span>
            </div>
          {/if}

          <button
            type="button"
            disabled={launcher.launching}
            onclick={() => launcher.requestLaunch()}
            class="flex w-full items-center justify-center gap-2 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-4 py-2.5 text-[14px] font-semibold text-[var(--accent-fg)] transition hover:opacity-90 active:scale-[0.99] disabled:opacity-50"
          >
            <Play size={16} />
            {primaryCtaLabel}
          </button>
        </div>
      </aside>
    </div>
  </div>
{/if}
