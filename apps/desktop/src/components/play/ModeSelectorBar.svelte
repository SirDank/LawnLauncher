<script lang="ts">
  import { Bot, Globe, Network, Radio } from "@lucide/svelte";
  import { handleRovingKeydown } from "../../lib/a11y";
  import { launcher } from "../../lib/state.svelte";
  import type { LaunchMode } from "../../lib/types";

  const MODES: { id: LaunchMode; label: string; hint: string }[] = [
    { id: "official_ea", label: "Official EA", hint: "EA App matchmaking" },
    { id: "offline_ai", label: "Offline AI", hint: "Solo bots & Map Loader" },
    { id: "gardengate", label: "GardenGate", hint: "Listen host or join" },
    { id: "cypress", label: "Cypress", hint: "Dedicated server" }
  ];
</script>

<section aria-label="Launch mode selection">
  <div
    role="tablist"
    aria-label="Launch modes"
    class="grid grid-cols-1 gap-1 rounded-[8px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-1 sm:grid-cols-2 lg:grid-cols-4"
  >
    {#each MODES as mode, idx (mode.id)}
      {@const selected = launcher.activeMode === mode.id}
      <button
        type="button"
        role="tab"
        aria-selected={selected}
        tabindex={selected ? 0 : -1}
        onclick={() => launcher.selectMode(mode.id)}
        onkeydown={(e) =>
          handleRovingKeydown(e, idx, MODES, (next) => launcher.selectMode(next.id))}
        class="relative flex items-center justify-between gap-2 rounded-[6px] px-3.5 py-2.5 text-left transition-[background-color,color,box-shadow] duration-150 {selected
          ? 'bg-[var(--bg-card)] text-[var(--fg-primary)] shadow-[var(--shadow-card)]'
          : 'text-[var(--fg-secondary)] hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]'}"
      >
        {#if selected}
          <span
            aria-hidden="true"
            class="absolute left-3.5 right-3.5 bottom-0 h-[2px] rounded-t-full bg-[var(--accent)]"
          ></span>
        {/if}

        <div class="min-w-0">
          <div class="flex items-center gap-2 text-[13px] font-semibold">
            {#if mode.id === "official_ea"}
              <Globe
                size={15}
                class={selected ? "text-[var(--accent)]" : "text-[var(--fg-tertiary)]"}
              />
            {:else if mode.id === "offline_ai"}
              <Bot
                size={15}
                class={selected ? "text-[var(--accent)]" : "text-[var(--fg-tertiary)]"}
              />
            {:else if mode.id === "gardengate"}
              <Network
                size={15}
                class={selected ? "text-[var(--accent)]" : "text-[var(--fg-tertiary)]"}
              />
            {:else}
              <Radio
                size={15}
                class={selected ? "text-[var(--accent)]" : "text-[var(--fg-tertiary)]"}
              />
            {/if}
            <span class="whitespace-nowrap">{mode.label}</span>
          </div>
          <div class="mt-0.5 truncate pl-6 text-[11px] text-[var(--fg-tertiary)]">
            {mode.hint}
          </div>
        </div>

        {#if mode.id === "cypress" && launcher.cypressServer.running}
          <span
            class="inline-flex shrink-0 items-center gap-1.5 text-[11px] font-medium text-[var(--status-nominal)]"
          >
            <span class="h-1.5 w-1.5 rounded-full bg-[var(--status-nominal)]"></span>
            Live
          </span>
        {/if}
      </button>
    {/each}
  </div>
</section>
