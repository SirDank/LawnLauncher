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
    class="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4"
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
        class="relative flex items-center justify-between gap-2 rounded-[4px] border px-3.5 py-2.5 text-left transition-colors {selected
          ? 'border-[var(--accent)] bg-[var(--bg-accent-subtle)]'
          : 'border-[var(--border-control)] bg-[var(--bg-panel)] hover:border-[var(--border-strong)] hover:bg-[var(--hover-subtle)]'}"
      >
        {#if selected}
          <span
            aria-hidden="true"
            class="absolute left-3 right-3 top-0 h-[2px] rounded-b-full bg-[var(--accent)]"
          ></span>
        {/if}

        <div class="min-w-0">
          <div class="flex items-center gap-2 text-[13px] font-semibold text-[var(--fg-primary)]">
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
            <span>{mode.label}</span>
          </div>
          <div class="mt-0.5 truncate pl-[23px] text-[11px] text-[var(--fg-secondary)]">
            {mode.hint}
          </div>
        </div>

        {#if mode.id === "cypress" && launcher.cypressServer.running}
          <span
            class="inline-flex shrink-0 items-center gap-1 text-[11px] font-medium text-[var(--status-nominal)]"
          >
            <span class="h-1.5 w-1.5 rounded-full bg-[var(--status-nominal)]"></span>
            Live
          </span>
        {/if}
      </button>
    {/each}
  </div>
</section>
