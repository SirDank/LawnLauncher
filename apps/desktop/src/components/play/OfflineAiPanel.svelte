<script lang="ts">
  import { Bot, ChevronDown, ChevronRight, Info } from "@lucide/svelte";
  import { launcher } from "../../lib/state.svelte";
  import ToggleSwitch from "../ToggleSwitch.svelte";

  let showAdvancedMapArgs = $state(false);

  const selectedPreset = $derived(
    launcher.bootstrap?.offline_presets.find(
      (p) => p.id === launcher.config?.offline_ai.preset_id
    ) ??
      launcher.bootstrap?.offline_presets[0] ??
      null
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
</script>

{#if launcher.bootstrap && launcher.config}
  <div class="space-y-4">
    <div>
      <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
        Offline AI &amp; Map Loader
      </h2>
      <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
        Starts directly in a Garden Ops map with Map Loader ready. No EA App or admin prompt needed.
      </p>
    </div>

    <div
      class="rounded-[4px] border border-[var(--border-accent-subtle)] bg-[var(--bg-accent-subtle)] px-4 py-3 text-[12px] leading-relaxed"
    >
      <div class="flex items-start gap-2.5">
        <Info size={15} class="mt-0.5 shrink-0 text-[var(--accent)]" />
        <div class="space-y-1 text-[var(--fg-secondary)]">
          <div class="text-[13px] font-semibold text-[var(--fg-primary)]">
            Starting AI bot matches
          </div>
          <p>
            GW1 boots into <strong class="text-[var(--fg-primary)]">Garden Ops</strong> first so the match
            initializes cleanly (stock Garden Ops does not include friendly bots).
          </p>
          <p>
            Once you spawn in, press
            <kbd
              class="mono mx-0.5 rounded-[3px] border border-[var(--border-strong)] bg-[var(--bg-card)] px-1.5 py-0.5 text-[11px] font-semibold text-[var(--fg-primary)]"
            >
              INSERT
            </kbd>
            to open <strong class="text-[var(--fg-primary)]">PvZ GW Map Loader</strong> and switch
            to
            <strong class="text-[var(--fg-primary)]">Team Vanquish</strong>,
            <strong class="text-[var(--fg-primary)]">Suburbination</strong>, or
            <strong class="text-[var(--fg-primary)]">Gardens &amp; Graveyards</strong> with full AI bots.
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
        class="mt-1.5 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3 py-2 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)]"
      >
        {#each launcher.bootstrap.offline_presets as preset (preset.id)}
          <option value={preset.id}>{preset.label}</option>
        {/each}
      </select>
      {#if selectedPreset}
        <p class="mt-1 text-[11px] text-[var(--fg-secondary)]">{selectedPreset.notes}</p>
      {/if}
    </div>

    <div
      class="flex items-start justify-between gap-4 border-t border-[var(--border-control)] pt-3.5"
    >
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-2">
          <Bot size={14} class="text-[var(--accent)]" />
          <span class="text-[13px] font-semibold text-[var(--fg-primary)]">AI Bots</span>
          <span class="mono text-[11px] text-[var(--fg-secondary)]">
            {launcher.aiBotsEnabled ? "ON · 24v24 max (PrivatePlayGW1)" : "OFF · Solo only"}
          </span>
        </div>
        <p class="mt-1 text-[12px] leading-snug text-[var(--fg-secondary)]">
          Bot count is fixed at 24v24 by <code class="mono text-[11px]">PrivatePlayGW1</code> and
          activates in Team Vanquish, Suburbination, and Gardens &amp; Graveyards after switching
          maps with <kbd class="mono text-[11px]">INSERT</kbd>.
        </p>
      </div>
      <ToggleSwitch
        checked={launcher.aiBotsEnabled}
        label="Toggle AI Bots (PrivatePlayGW1)"
        className="mt-0.5"
        ontoggle={() => launcher.toggleAiBots(!launcher.aiBotsEnabled)}
      />
    </div>

    <div class="border-t border-[var(--border-control)] pt-3">
      <button
        type="button"
        aria-expanded={showAdvancedMapArgs}
        onclick={() => (showAdvancedMapArgs = !showAdvancedMapArgs)}
        class="flex w-full items-center justify-between rounded-[4px] px-1 py-1 text-[12px] font-medium text-[var(--fg-secondary)] transition-colors hover:text-[var(--fg-primary)]"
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
        <div class="mt-2.5 grid grid-cols-1 gap-3 sm:grid-cols-2">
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
              class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[12px] text-[var(--fg-primary)] focus:border-[var(--accent)]"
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
              class="mono mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[12px] text-[var(--fg-primary)] focus:border-[var(--accent)]"
            />
          </div>
        </div>
      {/if}
    </div>

    <label
      class="flex cursor-pointer items-center gap-2.5 border-t border-[var(--border-control)] pt-3 text-[13px] text-[var(--fg-primary)]"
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
        <span class="ml-1 text-[12px] text-[var(--fg-secondary)]">(free-cam &amp; HUD toggle)</span>
      </span>
    </label>
  </div>
{/if}
