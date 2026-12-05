<script lang="ts">
  import {
    AlertTriangle,
    Bot,
    Globe,
    History,
    Network,
    Play,
    Radio,
    RotateCcw,
    ShieldAlert,
    ShieldCheck,
    SlidersHorizontal,
    X
  } from "lucide-svelte";
  import { formatDuration } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";
  import { formatBytes, type LaunchMode, type ServerRole } from "../lib/types";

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
      subtitle: "PrivatePlay bots & Map Loader · 0-UAC"
    },
    {
      id: "gardengate",
      label: "GardenGate",
      subtitle: "Local, Host, or Direct IP · 0-UAC"
    },
    {
      id: "cypress",
      label: "Cypress",
      subtitle: "Local, Host, or Direct IP · 0-UAC"
    }
  ];

  const ROLES: { id: ServerRole; label: string }[] = [
    { id: "local", label: "Local" },
    { id: "host", label: "Host" },
    { id: "direct_ip", label: "Direct IP" }
  ];

  const activeServerConfig = $derived(
    launcher.activeMode === "cypress"
      ? launcher.config?.cypress ?? null
      : launcher.config?.gardengate ?? null
  );

  const selectedPreset = $derived(
    launcher.bootstrap?.offline_presets.find(
      (p) => p.id === launcher.config?.offline_ai.preset_id
    ) ?? launcher.bootstrap?.offline_presets[0] ?? null
  );

  const totalEnabledBytes = $derived(
    launcher.enabledModsInActiveProfile.reduce((sum, m) => sum + (m.size_bytes || 0), 0)
  );

  function handlePresetChange(e: Event) {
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

  function updateServerField<K extends keyof NonNullable<typeof activeServerConfig>>(
    key: K,
    value: NonNullable<typeof activeServerConfig>[K]
  ) {
    if (!launcher.config || !activeServerConfig) return;
    if (launcher.activeMode === "cypress") {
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
                  ? `, exit code ${launcher.lastSessionOutcome.exit_code}`
                  : ""})
              </div>
              <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
                Your active profile has a verified Last-Known-Good snapshot ({launcher.bootstrap.latest_lkg.enabled_mod_ids.length}
                mod(s) from a {formatDuration(launcher.bootstrap.latest_lkg.session_duration_secs)} clean run).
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
              class="inline-flex items-center gap-1.5 rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[var(--accent-fg)] hover:opacity-90"
            >
              <History size={13} />
              Restore Last-Known-Good Profile
            </button>
            <button
              type="button"
              onclick={async () => {
                await launcher.panicReset();
                await launcher.dismissSessionBanner();
              }}
              class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--status-critical)] px-3 py-1.5 text-[12px] font-medium text-[var(--status-critical)] hover:bg-[var(--hover-subtle)]"
            >
              <RotateCcw size={13} />
              Panic Vanilla Reset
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
            <span class="font-semibold text-[var(--fg-primary)]">Proxy DLL load warning</span>
            <span class="ml-1.5 text-[var(--fg-secondary)]">
              Required module failed to load in the last session: {launcher.proxyWarningMessage}. Check
              Diagnostics &rarr; <code class="mono text-[12px]">dinput8-proxy.log</code>.
            </span>
          </div>
        </div>
        <button
          type="button"
          onclick={() => (launcher.activeTab = "diagnostics")}
          class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-2.5 py-1 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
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
            class="flex flex-col items-start rounded-[4px] border px-3.5 py-3 text-left transition-colors {selected
              ? 'border-[var(--accent)] bg-[var(--bg-card)]'
              : 'border-[var(--border-control)] bg-[var(--bg-panel)] hover:bg-[var(--hover-subtle)]'}"
          >
            <div class="flex w-full items-center justify-between gap-2">
              <span class="flex items-center gap-2 text-[14px] font-semibold text-[var(--fg-primary)]">
                {#if mode.id === "official_ea"}
                  <Globe size={15} class={selected ? "text-[var(--accent)]" : "text-[var(--fg-secondary)]"} />
                {:else if mode.id === "offline_ai"}
                  <Bot size={15} class={selected ? "text-[var(--accent)]" : "text-[var(--fg-secondary)]"} />
                {:else if mode.id === "gardengate"}
                  <Network size={15} class={selected ? "text-[var(--accent)]" : "text-[var(--fg-secondary)]"} />
                {:else}
                  <Radio size={15} class={selected ? "text-[var(--accent)]" : "text-[var(--fg-secondary)]"} />
                {/if}
                {mode.label}
              </span>
              {#if selected}
                <span class="text-[11px] font-semibold text-[var(--accent)]">Active</span>
              {/if}
            </div>
            <span class="mt-1 text-[12px] text-[var(--fg-secondary)]">{mode.subtitle}</span>
          </button>
        {/each}
      </div>
    </section>

    <!-- Primary Workbench Grid -->
    <div class="grid grid-cols-1 gap-5 lg:grid-cols-12">
      <!-- Left: Contextual Mode Settings + Profile Binding -->
      <section class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-5 lg:col-span-8">
        <!-- Mode-Bound Profile Bar -->
        <div class="flex flex-wrap items-end justify-between gap-4 border-b border-[var(--border-control)] pb-4">
          <div class="min-w-[220px] flex-1">
            <label
              for="play-profile-select"
              class="block text-[12px] font-medium text-[var(--fg-secondary)]"
            >
              Active Mod Profile ({launcher.formatMode(launcher.activeMode)})
            </label>
            <select
              id="play-profile-select"
              value={launcher.activeProfileId}
              onchange={(e) => launcher.bindProfileToCurrentMode(e.currentTarget.value)}
              class="mt-1.5 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
            >
              {#each launcher.bootstrap.profiles as profile (profile.id)}
                <option value={profile.id}>
                  {profile.name} ({profile.mods.filter((m) => m.enabled).length} enabled)
                </option>
              {/each}
            </select>
          </div>
          <button
            type="button"
            onclick={() => (launcher.activeTab = "mods")}
            class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[13px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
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
                <h3 class="text-[14px] font-semibold text-[var(--fg-primary)]">
                  Official EA App Launch Method
                </h3>
                <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
                  <code class="mono text-[12px]">dinput8.dll</code> and
                  <code class="mono text-[12px]">launch_manifest.json</code> are completely unstaged before
                  every Official EA launch.
                </p>
              </div>

              <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                <button
                  type="button"
                  onclick={() => launcher.updateConfig({ official_ea_modded: false })}
                  class="rounded-[4px] border px-3.5 py-3 text-left transition-colors {!launcher.config
                    .official_ea_modded
                    ? 'border-[var(--accent)] bg-[var(--bg-panel)]'
                    : 'border-[var(--border-control)] hover:bg-[var(--hover-subtle)]'}"
                >
                  <div class="flex items-center justify-between text-[13px] font-semibold text-[var(--fg-primary)]">
                    <span>Stock Vanilla</span>
                    {#if !launcher.config.official_ea_modded}
                      <span class="text-[11px] text-[var(--status-nominal)]">Selected</span>
                    {/if}
                  </div>
                  <p class="mt-1 text-[12px] text-[var(--fg-secondary)]">
                    0-UAC launch with clean game directory and zero GAME_DATA_DIR changes.
                  </p>
                </button>

                <button
                  type="button"
                  onclick={() => launcher.updateConfig({ official_ea_modded: true })}
                  class="rounded-[4px] border px-3.5 py-3 text-left transition-colors {launcher.config
                    .official_ea_modded
                    ? 'border-[var(--accent)] bg-[var(--bg-panel)]'
                    : 'border-[var(--border-control)] hover:bg-[var(--hover-subtle)]'}"
                >
                  <div class="flex items-center justify-between text-[13px] font-semibold text-[var(--fg-primary)]">
                    <span>Modded Official (RAII)</span>
                    {#if launcher.config.official_ea_modded}
                      <span class="text-[11px] text-[var(--accent)]">Selected</span>
                    {/if}
                  </div>
                  <p class="mt-1 text-[12px] text-[var(--fg-secondary)]">
                    Sets HKCU GAME_DATA_DIR &amp; cycles EADesktop (0-UAC); on-demand UAC available below if EA Background Service caches the old environment.
                  </p>
                </button>
              </div>

              {#if launcher.config.official_ea_modded}
                <div class="flex flex-wrap items-center justify-between gap-3 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3.5 py-2.5">
                  <div class="min-w-0 flex-1 text-[12px] text-[var(--fg-secondary)]">
                    <span class="font-medium text-[var(--fg-primary)]">Mods not loading via EA App?</span>
                    If unprivileged <code class="mono text-[11px]">EADesktop.exe</code> refresh didn&apos;t pick up
                    <code class="mono text-[11px]">GAME_DATA_DIR</code>, restart the EA service once with UAC.
                  </div>
                  <button
                    type="button"
                    onclick={() => launcher.restartEaServiceUac()}
                    class="inline-flex shrink-0 items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
                  >
                    <ShieldAlert size={13} class="text-[var(--status-warning)]" />
                    Restart EABackgroundService (Admin UAC)
                  </button>
                </div>
              {/if}
            </div>
          {:else if launcher.activeMode === "offline_ai"}
            <div class="space-y-4">
              <div>
                <h3 class="text-[14px] font-semibold text-[var(--fg-primary)]">
                  Offline AI & Map Loader Preset
                </h3>
                <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
                  Uses <code class="mono text-[12px]">PvZ-GW-Map-Loader.dll</code> via verified
                  <code class="mono text-[12px]">dinput8.dll</code> chain-loading (0-UAC).
                </p>
              </div>

              <div>
                <label
                  for="offline-preset-select"
                  class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                >
                  Map & Mode Preset
                </label>
                <select
                  id="offline-preset-select"
                  value={launcher.config.offline_ai.preset_id}
                  onchange={handlePresetChange}
                  class="mt-1.5 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                >
                  {#each launcher.bootstrap.offline_presets as preset (preset.id)}
                    <option value={preset.id}>{preset.label}</option>
                  {/each}
                </select>
              </div>

              <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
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
                    class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[12px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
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
                    class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[12px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                  />
                </div>
              </div>

              {#if selectedPreset}
                <p class="text-[12px] leading-relaxed text-[var(--fg-secondary)]">
                  {selectedPreset.notes}
                </p>
              {/if}

              <label class="flex cursor-pointer items-center gap-2.5 pt-1 text-[13px] text-[var(--fg-primary)]">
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
                <span>Chain-load GW1 Cinematic Tools (GW1-CameraTools.dll)</span>
              </label>
            </div>
          {:else if activeServerConfig}
            <div class="space-y-4">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 class="text-[14px] font-semibold text-[var(--fg-primary)]">
                    {launcher.activeMode === "gardengate" ? "GardenGate" : "Cypress"} Private Server
                  </h3>
                  <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
                    Mutual exclusion enforced in <code class="mono text-[12px]">dinput8.dll</code>:
                    only {launcher.activeMode === "gardengate" ? "GardenGate" : "Cypress"} loads for this session.
                  </p>
                </div>

                <!-- Role Segmented Control -->
                <div
                  role="group"
                  aria-label="Private server role"
                  class="inline-flex rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-0.5"
                >
                  {#each ROLES as role (role.id)}
                    <button
                      type="button"
                      onclick={() => updateServerField("role", role.id)}
                      class="rounded-[3px] px-3 py-1 text-[12px] font-medium transition-colors {activeServerConfig.role ===
                      role.id
                        ? 'bg-[var(--accent)] text-[var(--accent-fg)]'
                        : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
                    >
                      {role.label}
                    </button>
                  {/each}
                </div>
              </div>

              <div class="grid grid-cols-1 gap-3 sm:grid-cols-12">
                <div class="sm:col-span-5">
                  <label
                    for="server-target-ip"
                    class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                  >
                    {activeServerConfig.role === "host" ? "Bind / Advertise IP" : "Server IP Address"}
                  </label>
                  <input
                    id="server-target-ip"
                    type="text"
                    value={activeServerConfig.target_ip}
                    oninput={(e) => updateServerField("target_ip", e.currentTarget.value)}
                    placeholder="127.0.0.1"
                    class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                  />
                </div>

                <div class="sm:col-span-3">
                  <label
                    for="server-port"
                    class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                  >
                    Port
                  </label>
                  <input
                    id="server-port"
                    type="number"
                    min="1"
                    max="65535"
                    value={activeServerConfig.port}
                    oninput={(e) =>
                      updateServerField("port", Number.parseInt(e.currentTarget.value, 10) || 25200)}
                    class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                  />
                </div>

                <div class="sm:col-span-4">
                  <label
                    for="server-player-name"
                    class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                  >
                    Player Name
                  </label>
                  <input
                    id="server-player-name"
                    type="text"
                    value={activeServerConfig.player_name}
                    oninput={(e) => updateServerField("player_name", e.currentTarget.value)}
                    class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                  />
                </div>
              </div>

              <div>
                <label
                  for="server-password"
                  class="block text-[12px] font-medium text-[var(--fg-secondary)]"
                >
                  Server Password (optional)
                </label>
                <input
                  id="server-password"
                  type="password"
                  value={activeServerConfig.server_password}
                  oninput={(e) => updateServerField("server_password", e.currentTarget.value)}
                  placeholder="Leave blank if open"
                  class="mt-1 w-full max-w-[320px] rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
                />
              </div>

              <div class="flex flex-wrap gap-5 pt-1 text-[13px] text-[var(--fg-primary)]">
                <label class="flex cursor-pointer items-center gap-2">
                  <input
                    type="checkbox"
                    checked={activeServerConfig.enable_map_loader}
                    onchange={(e) => updateServerField("enable_map_loader", e.currentTarget.checked)}
                    class="h-4 w-4 accent-[var(--accent)]"
                  />
                  <span>Chain-load Map Loader (PvZ-GW-Map-Loader.dll)</span>
                </label>
                <label class="flex cursor-pointer items-center gap-2">
                  <input
                    type="checkbox"
                    checked={activeServerConfig.enable_cinematic_tools}
                    onchange={(e) =>
                      updateServerField("enable_cinematic_tools", e.currentTarget.checked)}
                    class="h-4 w-4 accent-[var(--accent)]"
                  />
                  <span>Chain-load Cinematic Tools (GW1-CameraTools.dll)</span>
                </label>
              </div>
            </div>
          {/if}
        </div>
      </section>

      <!-- Right: Launch Action & Active Profile Summary -->
      <aside class="flex flex-col justify-between rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-5 lg:col-span-4">
        <div>
          <h3 class="text-[14px] font-semibold text-[var(--fg-primary)]">Launch Summary</h3>
          <dl class="mt-3 space-y-2.5 text-[13px]">
            <div class="flex items-center justify-between gap-2">
              <dt class="text-[var(--fg-secondary)]">Target</dt>
              <dd class="mono text-[12px] text-[var(--fg-primary)]">PVZ.Main_Win64_Retail.exe</dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="text-[var(--fg-secondary)]">Profile</dt>
              <dd class="font-medium text-[var(--fg-primary)]">
                {launcher.activeProfile?.name ?? "None"}
              </dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="text-[var(--fg-secondary)]">Active Mods</dt>
              <dd class="tabular text-[var(--fg-primary)]">
                {#if launcher.activeMode === "official_ea" && !launcher.config.official_ea_modded}
                  0 (Stock Vanilla)
                {:else}
                  {launcher.enabledModsInActiveProfile.length} · {formatBytes(totalEnabledBytes)}
                {/if}
              </dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="text-[var(--fg-secondary)]">Proxy DLL</dt>
              <dd class="text-[var(--fg-primary)]">
                {launcher.activeMode === "official_ea"
                  ? "Unstaged (Clean)"
                  : "dinput8.dll verified"}
              </dd>
            </div>
          </dl>

          <!-- Enabled Mods Compact List -->
          <div class="mt-4 border-t border-[var(--border-control)] pt-3">
            <div class="text-[12px] font-medium text-[var(--fg-secondary)]">Load Order</div>
            {#if launcher.activeMode === "official_ea" && !launcher.config.official_ea_modded}
              <p class="mt-1.5 text-[12px] text-[var(--fg-secondary)]">
                Vanilla Official EA ignores ModData so matchmaking remains completely stock.
              </p>
            {:else if launcher.enabledModsInActiveProfile.length === 0}
              <p class="mt-1.5 text-[12px] text-[var(--fg-secondary)]">
                No mods enabled in this profile.
              </p>
            {:else}
              <ol class="mt-1.5 space-y-1 text-[12px] text-[var(--fg-primary)]">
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
                <span class="truncate text-[var(--fg-primary)]">{launcher.frostyProgress.message}</span>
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
                {launcher.lastSessionOutcome.qualified_for_lkg ? " · LKG saved" : ""}
              </span>
            </div>
          {/if}

          <button
            type="button"
            disabled={launcher.launching}
            onclick={() => launcher.requestLaunch()}
            class="flex w-full items-center justify-center gap-2 rounded-[4px] bg-[var(--accent)] px-4 py-2.5 text-[14px] font-semibold text-[var(--accent-fg)] transition-opacity hover:opacity-90 disabled:opacity-50"
          >
            <Play size={16} />
            {launcher.launching ? "Preparing Launch..." : `Launch ${launcher.formatMode(launcher.activeMode)}`}
          </button>
        </div>
      </aside>
    </div>
  </div>
{/if}
