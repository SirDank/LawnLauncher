<script lang="ts">
  import { ShieldAlert } from "@lucide/svelte";
  import { handleRovingKeydown } from "../../lib/a11y";
  import { launcher } from "../../lib/state.svelte";

  const EA_VARIANTS: { id: "vanilla" | "modded"; title: string; body: string; modded: boolean }[] =
    [
      {
        id: "vanilla",
        title: "Stock Vanilla",
        body: "Clean stock launch with no mods or custom data paths.",
        modded: false
      },
      {
        id: "modded",
        title: "Modded Official",
        body: "Applies your Official preset through EA App and restores stock settings on exit.",
        modded: true
      }
    ];
</script>

{#if launcher.config}
  <div class="space-y-5">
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
          class="flex items-start gap-3 rounded-[6px] border px-4 py-3.5 text-left transition-[background-color,border-color] duration-100 {selected
            ? 'border-[var(--accent)] bg-[var(--bg-accent-subtle)]'
            : 'border-[var(--border-control)] bg-[var(--bg-panel)] hover:border-[var(--border-strong)] hover:bg-[var(--hover-subtle)]'}"
        >
          <span
            aria-hidden="true"
            class="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition-[background-color,border-color] duration-100 {selected
              ? 'border-[var(--accent)] bg-[var(--accent)]'
              : 'border-[var(--border-strong)] bg-[var(--bg-field)]'}"
          >
            {#if selected}
              <span class="h-1.5 w-1.5 rounded-full bg-[var(--accent-fg)]"></span>
            {/if}
          </span>

          <div class="min-w-0 flex-1">
            <div class="text-[13px] font-semibold text-[var(--fg-primary)]">
              {variant.title}
            </div>
            <p class="mt-1 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
              {variant.body}
            </p>
          </div>
        </button>
      {/each}
    </div>

    {#if launcher.config.official_ea_modded}
      <div
        class="flex flex-wrap items-center justify-between gap-4 border-t border-[var(--border-control)] pt-4"
      >
        <div class="min-w-0 flex-1 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
          <span class="font-medium text-[var(--fg-primary)]">Mods not loading via EA App?</span>
          Restart the EA Background Service once as administrator so it picks up the active mod folder.
        </div>
        <button
          type="button"
          onclick={() => launcher.restartEaServiceUac()}
          class="fluent-btn shrink-0 px-3 py-1.5 text-[12px] font-medium"
        >
          <ShieldAlert size={13} class="text-[var(--status-warning)]" />
          Restart EA Service (Admin)
        </button>
      </div>
    {/if}
  </div>
{/if}
