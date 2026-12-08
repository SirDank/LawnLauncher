<script lang="ts">
  import { AlertTriangle, Info, Play, Server, Square, Terminal } from "@lucide/svelte";
  import { handleRovingKeydown } from "../../lib/a11y";
  import { launcher } from "../../lib/state.svelte";
  import type { PrivateServerSettings } from "../../lib/types";
  import ToggleSwitch from "../ToggleSwitch.svelte";

  interface Props {
    mode: "gardengate" | "cypress";
  }

  let { mode }: Props = $props();

  const JOIN_TARGETS: { id: "local" | "direct_ip"; label: string }[] = [
    { id: "local", label: "Local" },
    { id: "direct_ip", label: "Direct IP" }
  ];

  const isCypress = $derived(mode === "cypress");
  const defaultPort = $derived(isCypress ? 25201 : 25200);
  const idPrefix = $derived(isCypress ? "cy" : "gg");

  const settings = $derived<PrivateServerSettings | null>(
    launcher.config ? (isCypress ? launcher.config.cypress : launcher.config.gardengate) : null
  );

  const activeJoinTarget = $derived<"local" | "direct_ip">(
    settings?.role === "direct_ip" ? "direct_ip" : "local"
  );

  const hostFieldsLocked = $derived(isCypress && launcher.cypressServer.running);

  function updateField<K extends keyof PrivateServerSettings>(
    key: K,
    value: PrivateServerSettings[K]
  ) {
    if (!launcher.config) return;
    if (isCypress) {
      launcher.updateConfig({ cypress: { ...launcher.config.cypress, [key]: value } });
    } else {
      launcher.updateConfig({ gardengate: { ...launcher.config.gardengate, [key]: value } });
    }
  }

  function handleServerPresetChange(e: Event) {
    const id = (e.currentTarget as HTMLSelectElement).value;
    const preset = launcher.bootstrap?.server_presets.find((p) => p.id === id);
    if (!preset || !launcher.config) return;
    if (isCypress) {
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
</script>

{#if launcher.bootstrap && settings}
  <div class="space-y-4">
    <div>
      <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
        {isCypress ? "Cypress Dedicated Server & Client" : "GardenGate Private Server"}
      </h2>
      <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
        {#if isCypress}
          Run a background Cypress dedicated server on this PC, or join a remote Cypress host by IP.
        {:else}
          Host an in-client Listen Server or join a local, LAN, or remote GardenGate server. Only
          <code class="mono text-[12px]">GardenGate_GW1.dll</code> is loaded.
        {/if}
      </p>
    </div>

    {#if isCypress}
      <div
        class="flex items-start gap-2.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3.5 py-2.5 text-[12px] text-[var(--fg-secondary)]"
      >
        <Info size={14} class="mt-0.5 shrink-0 text-[var(--accent)]" />
        <div class="leading-snug">
          <span class="font-medium text-[var(--fg-primary)]">Upstream Cypress GW1 note:</span>
          Current <code class="mono text-[11px]">Cypress_GW1.dll</code> builds have an incomplete
          GW1 server hook (<code class="mono text-[11px]">fb_EnginePeer_init</code> /
          <code class="mono text-[11px]">fb_Server_start</code>) that can trigger
          <code class="mono text-[11px]">Disconnect: No Reply</code> on self-hosted servers. For
          reliable local hosting today, use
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
    {/if}

    <!-- Section 1: Host / Dedicated Server -->
    <div class="space-y-3 border-t border-[var(--border-control)] pt-4">
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div class="min-w-0 flex-1">
          <div
            class="flex flex-wrap items-center gap-2 text-[13px] font-semibold text-[var(--fg-primary)]"
          >
            <Server size={14} class="text-[var(--accent)]" />
            <span>
              {isCypress ? "Managed Cypress Dedicated Server" : "Listen Host — Host & Play"}
            </span>
            {#if isCypress}
              {#if launcher.cypressServer.running}
                <span
                  class="mono inline-flex items-center gap-1.5 text-[11px] font-medium text-[var(--status-nominal)]"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-[var(--status-nominal)]"></span>
                  Running · PID {launcher.cypressServer.pid ?? "—"} · UDP
                  {launcher.cypressServer.port}
                </span>
              {:else}
                <span class="mono text-[11px] font-normal text-[var(--fg-secondary)]">Stopped</span>
              {/if}
            {/if}
          </div>
          <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
            {#if isCypress}
              {#if launcher.cypressServer.running}
                Active map: {launcher.cypressServer.level_label || settings.server_level_path}
              {:else}
                Starts a background <code class="mono text-[11px]">-server</code> instance you can join
                from this PC or LAN.
              {/if}
            {:else}
              Hosts inside your GW1 client (one instance per PC). Share your IP and UDP port so
              friends can join via Direct IP.
            {/if}
          </p>
        </div>

        {#if isCypress}
          {#if launcher.cypressServer.running}
            <button
              type="button"
              disabled={launcher.stoppingCypressServer}
              onclick={() => launcher.stopCypressServer()}
              class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--status-critical)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-semibold text-[var(--status-critical)] transition-colors hover:bg-[var(--hover-subtle)] disabled:opacity-50"
            >
              <Square size={12} />
              {launcher.stoppingCypressServer ? "Stopping..." : "Stop Cypress Server"}
            </button>
          {:else}
            <button
              type="button"
              disabled={launcher.startingCypressServer || launcher.launching}
              onclick={() => launcher.startCypressServer()}
              class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[var(--accent-fg)] transition hover:opacity-90 disabled:opacity-50"
            >
              <Play size={13} />
              {launcher.startingCypressServer ? "Starting..." : "Start Cypress Server"}
            </button>
          {/if}
        {:else}
          <button
            type="button"
            disabled={launcher.launching}
            onclick={() => launcher.hostAndPlayGardenGate()}
            class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[var(--accent-fg)] transition hover:opacity-90 disabled:opacity-50"
          >
            <Play size={13} />
            Host &amp; Play (GardenGate)
          </button>
        {/if}
      </div>

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-12">
        <div class="sm:col-span-5">
          <label
            for="{idPrefix}-host-preset"
            class="block text-[12px] font-medium text-[var(--fg-secondary)]"
          >
            {isCypress ? "Server Map & Mode Preset" : "Host Map & Mode Preset"}
          </label>
          <select
            id="{idPrefix}-host-preset"
            disabled={hostFieldsLocked}
            value={settings.server_preset_id}
            onchange={handleServerPresetChange}
            class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] py-1.5 pl-2.5 pr-7 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] disabled:cursor-not-allowed disabled:opacity-60"
          >
            {#each launcher.bootstrap.server_presets as preset (preset.id)}
              <option value={preset.id}>{preset.label}</option>
            {/each}
          </select>
        </div>

        <div class="sm:col-span-2">
          <label
            for="{idPrefix}-host-port"
            class="block text-[12px] font-medium text-[var(--fg-secondary)]"
          >
            {isCypress ? "Server Port" : "UDP Port"}
          </label>
          <input
            id="{idPrefix}-host-port"
            type="number"
            min="1"
            max="65535"
            disabled={hostFieldsLocked}
            value={settings.port}
            oninput={(e) =>
              updateField("port", Number.parseInt(e.currentTarget.value, 10) || defaultPort)}
            class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] disabled:cursor-not-allowed disabled:opacity-60"
          />
        </div>

        <div class="sm:col-span-2">
          <label
            for="{idPrefix}-host-max-players"
            class="block text-[12px] font-medium text-[var(--fg-secondary)]"
          >
            Max Players
          </label>
          <input
            id="{idPrefix}-host-max-players"
            type="number"
            min="2"
            max="24"
            disabled={hostFieldsLocked}
            value={settings.max_players ?? 24}
            oninput={(e) => {
              const parsed = Number.parseInt(e.currentTarget.value, 10);
              const clamped = Number.isNaN(parsed) ? 24 : Math.min(24, Math.max(2, parsed));
              updateField("max_players", clamped);
            }}
            title="Sets -Network.MaxClientCount (2-24 human slots); AI bot counts come from PrivatePlayGW1.fbmod"
            class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] disabled:cursor-not-allowed disabled:opacity-60"
          />
        </div>

        <div class="sm:col-span-3">
          <label
            for="{idPrefix}-host-password"
            class="block text-[12px] font-medium text-[var(--fg-secondary)]"
          >
            Password (optional)
          </label>
          <input
            id="{idPrefix}-host-password"
            type="password"
            disabled={hostFieldsLocked}
            value={settings.server_password}
            oninput={(e) => updateField("server_password", e.currentTarget.value)}
            placeholder="Open server"
            class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] disabled:cursor-not-allowed disabled:opacity-60"
          />
        </div>
      </div>

      {#if isCypress}
        <div class="flex flex-wrap items-center justify-between gap-2">
          <label
            class="flex cursor-pointer items-center gap-2 text-[12px] text-[var(--fg-secondary)]"
          >
            <input
              type="checkbox"
              disabled={hostFieldsLocked}
              checked={settings.server_console}
              onchange={(e) => updateField("server_console", e.currentTarget.checked)}
              class="h-3.5 w-3.5 accent-[var(--accent)]"
            />
            <Terminal size={13} />
            <span>
              Show Frostbite server console window (<code class="mono text-[11px]">-console</code>)
            </span>
          </label>
          <span class="text-[11px] text-[var(--fg-secondary)]">
            Logged to <code class="mono">data\logs\cypress-server.log</code>
          </span>
        </div>
      {:else}
        <p class="text-[11px] text-[var(--fg-secondary)]">
          Max Players sets human slots (<code class="mono">-Network.MaxClientCount</code>, 2–24). AI
          bot counts are baked into <code class="mono">PrivatePlayGW1.fbmod</code>.
        </p>
      {/if}
    </div>

    <!-- Section 2: Join Client -->
    <div class="space-y-3 border-t border-[var(--border-control)] pt-4">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div>
          <div class="text-[13px] font-semibold text-[var(--fg-primary)]">
            {isCypress ? "Join Cypress Server" : "Join GardenGate Server"}
          </div>
          <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
            {isCypress
              ? "Connect to your local Cypress server or enter a remote host IP."
              : "Connect to a local server or a friend's Direct IP."}
          </p>
        </div>

        <div
          role="radiogroup"
          aria-label={isCypress ? "Cypress join target" : "GardenGate join target"}
          class="inline-flex rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-0.5"
        >
          {#each JOIN_TARGETS as target, idx (target.id)}
            {@const active = activeJoinTarget === target.id}
            <button
              type="button"
              role="radio"
              aria-checked={active}
              tabindex={active ? 0 : -1}
              onclick={() => updateField("role", target.id)}
              onkeydown={(e) =>
                handleRovingKeydown(e, idx, JOIN_TARGETS, (next) => updateField("role", next.id))}
              class="whitespace-nowrap rounded-[3px] px-3 py-1 text-[12px] font-medium transition-colors {active
                ? 'bg-[var(--accent)] font-semibold text-[var(--accent-fg)]'
                : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
            >
              {target.label}
            </button>
          {/each}
        </div>
      </div>

      {#if isCypress && activeJoinTarget === "local" && !launcher.cypressServer.running}
        <div
          class="flex flex-wrap items-center justify-between gap-3 rounded-[4px] border border-[var(--status-warning)] bg-[var(--bg-panel)] px-3.5 py-2.5 text-[12px]"
        >
          <div class="flex items-center gap-2 text-[var(--fg-secondary)]">
            <AlertTriangle size={14} class="shrink-0 text-[var(--status-warning)]" />
            <span>Local Cypress server is stopped. Start it first or launch both together.</span>
          </div>
          <button
            type="button"
            disabled={launcher.startingCypressServer || launcher.launching}
            onclick={() => launcher.startAndJoinCypress()}
            class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-3 py-1 text-[12px] font-semibold text-[var(--accent-fg)] transition hover:opacity-90 disabled:opacity-50"
          >
            <Play size={12} />
            Start Server &amp; Join
          </button>
        </div>
      {/if}

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-12">
        <div class="sm:col-span-5">
          <label
            for="{idPrefix}-client-ip"
            class="block text-[12px] font-medium text-[var(--fg-secondary)]"
          >
            Server IP Address
          </label>
          <input
            id="{idPrefix}-client-ip"
            type="text"
            disabled={activeJoinTarget === "local"}
            value={activeJoinTarget === "local" ? "127.0.0.1" : settings.target_ip}
            oninput={(e) => updateField("target_ip", e.currentTarget.value)}
            placeholder="192.168.1.50"
            class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] disabled:cursor-not-allowed disabled:opacity-60"
          />
        </div>

        <div class="sm:col-span-3">
          <label
            for="{idPrefix}-client-port"
            class="block text-[12px] font-medium text-[var(--fg-secondary)]"
          >
            Port
          </label>
          <input
            id="{idPrefix}-client-port"
            type="number"
            min="1"
            max="65535"
            disabled={activeJoinTarget === "local"}
            value={isCypress && activeJoinTarget === "local" && launcher.cypressServer.running
              ? launcher.cypressServer.port
              : settings.port}
            oninput={(e) =>
              updateField("port", Number.parseInt(e.currentTarget.value, 10) || defaultPort)}
            class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] disabled:cursor-not-allowed disabled:opacity-60"
          />
        </div>

        <div class="sm:col-span-4">
          <label
            for="{idPrefix}-player-name"
            class="block text-[12px] font-medium text-[var(--fg-secondary)]"
          >
            Player Name
          </label>
          <input
            id="{idPrefix}-player-name"
            type="text"
            value={settings.player_name}
            oninput={(e) => updateField("player_name", e.currentTarget.value)}
            placeholder="LawnPlayer"
            aria-invalid={!settings.player_name.trim()}
            class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)]"
          />
          {#if !settings.player_name.trim()}
            <p class="mt-1 text-[11px] text-[var(--status-warning)]">
              Enter a player name to join.
            </p>
          {/if}
        </div>
      </div>

      <div
        class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-control)] pt-3"
      >
        <div class="flex flex-wrap gap-5 text-[13px] text-[var(--fg-primary)]">
          <label class="flex cursor-pointer items-center gap-2">
            <input
              type="checkbox"
              checked={settings.enable_map_loader}
              onchange={(e) => updateField("enable_map_loader", e.currentTarget.checked)}
              class="h-4 w-4 accent-[var(--accent)]"
            />
            <span>Map Loader (<kbd class="mono text-[11px]">INSERT</kbd>)</span>
          </label>
          <label class="flex cursor-pointer items-center gap-2">
            <input
              type="checkbox"
              checked={settings.enable_cinematic_tools}
              onchange={(e) => updateField("enable_cinematic_tools", e.currentTarget.checked)}
              class="h-4 w-4 accent-[var(--accent)]"
            />
            <span>Cinematic Tools</span>
          </label>
        </div>

        <div class="flex items-center gap-2.5 text-[12px]">
          <span class="text-[var(--fg-secondary)]">
            AI Bots ({launcher.aiBotsEnabled ? "24v24" : "Off"})
          </span>
          <ToggleSwitch
            checked={launcher.aiBotsEnabled}
            label={isCypress ? "Toggle AI Bots for Cypress" : "Toggle AI Bots for GardenGate"}
            ontoggle={() => launcher.toggleAiBots(!launcher.aiBotsEnabled)}
          />
        </div>
      </div>
    </div>
  </div>
{/if}
