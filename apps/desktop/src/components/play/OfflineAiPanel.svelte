<script lang="ts">
  import { ChevronDown, ChevronRight } from "@lucide/svelte";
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
  <div class="space-y-5">
    <div>
      <label
        for="offline-preset-select"
        class="block text-[12px] font-medium text-[var(--fg-secondary)]"
      >
        Entry Map (Garden Ops)
      </label>
      <select
        id="offline-preset-select"
        value={launcher.config.offline_ai.preset_id}
        onchange={handleOfflinePresetChange}
        class="fluent-select mt-1.5 w-full px-3 py-2 text-[13px]"
      >
        {#each launcher.bootstrap.offline_presets as preset (preset.id)}
          <option value={preset.id}>{preset.label}</option>
        {/each}
      </select>
      <p class="mt-2 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
        Boots into Garden Ops first so the match initializes cleanly. Once spawned, press
        <kbd class="fluent-kbd mx-1">INSERT</kbd>
        for Map Loader to switch into Team Vanquish, Suburbination, or Gardens &amp; Graveyards.
      </p>
      {#if selectedPreset && selectedPreset.id !== "ops-garden-center"}
        <p class="mt-1 text-[11px] text-[var(--fg-tertiary)]">{selectedPreset.notes}</p>
      {/if}
    </div>

    <div
      class="flex items-start justify-between gap-4 border-t border-[var(--border-control)] pt-4"
    >
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-baseline gap-2">
          <span class="text-[13px] font-semibold text-[var(--fg-primary)]">AI Bots</span>
          <span class="tabular text-[12px] text-[var(--fg-secondary)]">
            {launcher.aiBotsEnabled ? "On · 24v24 max (PrivatePlayGW1)" : "Off · Solo only"}
          </span>
        </div>
        <p class="mt-1 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
          Fills Team Vanquish, Suburbination, and Gardens &amp; Graveyards matches with bots once
          you switch maps.
        </p>
      </div>
      <ToggleSwitch
        checked={launcher.aiBotsEnabled}
        label="Toggle AI Bots (PrivatePlayGW1)"
        className="mt-0.5"
        ontoggle={() => launcher.toggleAiBots(!launcher.aiBotsEnabled)}
      />
    </div>

    <div class="border-t border-[var(--border-control)] pt-4">
      <label class="flex cursor-pointer items-center gap-2.5 text-[13px] text-[var(--fg-primary)]">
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
          class="fluent-checkbox"
        />
        <span>
          Cinematic Tools
          <span class="ml-1.5 text-[12px] text-[var(--fg-secondary)]">
            Free-cam and HUD toggle
          </span>
        </span>
      </label>
    </div>

    <div class="border-t border-[var(--border-control)] pt-3">
      <button
        type="button"
        aria-expanded={showAdvancedMapArgs}
        onclick={() => (showAdvancedMapArgs = !showAdvancedMapArgs)}
        class="flex w-full items-center justify-between rounded-[6px] px-1 py-1.5 text-[12px] font-medium text-[var(--fg-secondary)] transition-colors hover:text-[var(--fg-primary)]"
      >
        <span class="flex items-center gap-1.5">
          {#if showAdvancedMapArgs}
            <ChevronDown size={14} />
          {:else}
            <ChevronRight size={14} />
          {/if}
          Advanced map arguments
        </span>
        <span class="mono text-[11px] text-[var(--fg-tertiary)]">
          {launcher.config.offline_ai.layer_inclusion}
        </span>
      </button>

      {#if showAdvancedMapArgs}
        <div class="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2">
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
              autocomplete="off"
              spellcheck={false}
              value={launcher.config.offline_ai.level_path}
              oninput={(e) =>
                launcher.config &&
                launcher.updateConfig({
                  offline_ai: {
                    ...launcher.config.offline_ai,
                    level_path: e.currentTarget.value
                  }
                })}
              class="fluent-input mono mt-1.5 w-full px-3 py-1.5 text-[12px]"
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
              autocomplete="off"
              spellcheck={false}
              value={launcher.config.offline_ai.layer_inclusion}
              oninput={(e) =>
                launcher.config &&
                launcher.updateConfig({
                  offline_ai: {
                    ...launcher.config.offline_ai,
                    layer_inclusion: e.currentTarget.value
                  }
                })}
              class="fluent-input mono mt-1.5 w-full px-3 py-1.5 text-[12px]"
            />
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}
