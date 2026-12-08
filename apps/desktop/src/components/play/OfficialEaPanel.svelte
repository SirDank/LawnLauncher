<script lang="ts">
  import { CheckCircle2, ShieldAlert } from "@lucide/svelte";
  import { handleRovingKeydown } from "../../lib/a11y";
  import { launcher } from "../../lib/state.svelte";

  const EA_VARIANTS: { id: "vanilla" | "modded"; title: string; body: string; modded: boolean }[] =
    [
      {
        id: "vanilla",
        title: "Stock Vanilla",
        body: "Launches completely stock with no mods or custom data paths. Best for standard online matchmaking.",
        modded: false
      },
      {
        id: "modded",
        title: "Modded Official",
        body: "Applies your visual and QoL preset through the EA App, then restores your normal setup automatically on exit.",
        modded: true
      }
    ];
</script>

{#if launcher.config}
  <div class="space-y-4">
    <div>
      <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Official EA Launch</h2>
      <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
        Private server plugins and proxy DLLs are cleared automatically before starting through the
        EA App.
      </p>
    </div>

    <div
      role="radiogroup"
      aria-label="Official EA launch type"
      class="grid grid-cols-1 gap-3 sm:grid-cols-2"
    >
      {#each EA_VARIANTS as variant, idx (variant.id)}
        {@const selected = launcher.config.official_ea_modded === variant.modded}
        <button
          type="button"
          role="radio"
          aria-checked={selected}
          tabindex={selected ? 0 : -1}
          onclick={() => launcher.updateConfig({ official_ea_modded: variant.modded })}
          onkeydown={(e) =>
            handleRovingKeydown(e, idx, EA_VARIANTS, (next) =>
              launcher.updateConfig({ official_ea_modded: next.modded })
            )}
          class="rounded-[4px] border px-3.5 py-3 text-left transition-colors {selected
            ? 'border-[var(--accent)] bg-[var(--bg-accent-subtle)]'
            : 'border-[var(--border-control)] bg-[var(--bg-panel)] hover:border-[var(--border-strong)] hover:bg-[var(--hover-subtle)]'}"
        >
          <div
            class="flex items-center justify-between text-[13px] font-semibold text-[var(--fg-primary)]"
          >
            <span>{variant.title}</span>
            {#if selected}
              <CheckCircle2
                size={14}
                class={variant.modded ? "text-[var(--accent)]" : "text-[var(--status-nominal)]"}
              />
            {/if}
          </div>
          <p class="mt-1 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
            {variant.body}
          </p>
        </button>
      {/each}
    </div>

    {#if launcher.config.official_ea_modded}
      <div
        class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-control)] pt-3.5"
      >
        <div class="min-w-0 flex-1 text-[12px] text-[var(--fg-secondary)]">
          <span class="font-medium text-[var(--fg-primary)]"> Mods not showing up in EA App? </span>
          Restart the EA Background Service once as administrator so it picks up the active mod folder.
        </div>
        <button
          type="button"
          onclick={() => launcher.restartEaServiceUac()}
          class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] transition-colors hover:bg-[var(--hover-subtle)]"
        >
          <ShieldAlert size={13} class="text-[var(--status-warning)]" />
          Restart EA Service (Admin)
        </button>
      </div>
    {/if}
  </div>
{/if}
