<script lang="ts">
  import { AlertTriangle, Info, ShieldAlert, X } from "@lucide/svelte";
  import { launcher } from "../lib/state.svelte";
  import type { GuardrailSeverity } from "../lib/types";

  const hasSuggestedDisables = $derived(
    (launcher.pendingGuardrails ?? []).some((f) => f.suggested_disable_ids.length > 0)
  );

  function severityLabel(severity: GuardrailSeverity): string {
    switch (severity) {
      case "critical":
        return "Critical Risk";
      case "warning":
        return "Warning";
      case "info":
        return "Heads Up";
    }
  }

  function severityColor(severity: GuardrailSeverity): string {
    switch (severity) {
      case "critical":
        return "text-[var(--status-critical)]";
      case "warning":
        return "text-[var(--status-warning)]";
      case "info":
        return "text-[var(--accent)]";
    }
  }

  function handleMutatorConfirm() {
    const mod = launcher.pendingMutatorConfirm;
    launcher.pendingMutatorConfirm = null;
    if (mod) {
      launcher.toggleMod(mod, true, true);
    }
  }

  function handleMutatorCancel() {
    launcher.pendingMutatorConfirm = null;
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    if (launcher.pendingMutatorConfirm) {
      handleMutatorCancel();
    } else if (launcher.pendingGuardrails && launcher.pendingGuardrails.length > 0) {
      launcher.cancelGuardrailModal();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if launcher.pendingGuardrails && launcher.pendingGuardrails.length > 0}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="guardrail-modal-title"
  >
    <div
      class="w-full max-w-[560px] rounded-[8px] border border-[var(--border-control)] bg-[var(--bg-card)] shadow-2xl"
    >
      <div
        class="flex items-start justify-between gap-4 border-b border-[var(--border-control)] px-5 py-4"
      >
        <div>
          <h2 id="guardrail-modal-title" class="text-[16px] font-semibold text-[var(--fg-primary)]">
            Pre-launch compatibility check
          </h2>
          <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
            LawnLauncher flags conflicts and Official EA risks before launch without blocking your
            override.
          </p>
        </div>
        <button
          type="button"
          onclick={() => launcher.cancelGuardrailModal()}
          aria-label="Close compatibility dialog"
          class="rounded-[4px] p-1 text-[var(--fg-secondary)] hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]"
        >
          <X size={16} />
        </button>
      </div>

      <div class="max-h-[340px] divide-y divide-[var(--border-control)] overflow-y-auto px-5 py-1">
        {#each launcher.pendingGuardrails as finding (finding.code)}
          <div class="py-3.5">
            <div class="flex items-center gap-2 text-[13px] font-semibold">
              {#if finding.severity === "critical"}
                <ShieldAlert size={15} class="shrink-0 text-[var(--status-critical)]" />
              {:else if finding.severity === "warning"}
                <AlertTriangle size={15} class="shrink-0 text-[var(--status-warning)]" />
              {:else}
                <Info size={15} class="shrink-0 text-[var(--accent)]" />
              {/if}
              <span class={severityColor(finding.severity)}>{severityLabel(finding.severity)}</span>
              <span class="text-[var(--fg-secondary)]">·</span>
              <span class="text-[var(--fg-primary)]">{finding.title}</span>
            </div>
            <p class="mt-1.5 text-[13px] leading-relaxed text-[var(--fg-secondary)]">
              {finding.message}
            </p>
            {#if finding.affected_mod_ids.length > 0}
              <p class="mono mt-1.5 text-[11px] text-[var(--fg-secondary)]">
                Affected: {finding.affected_mod_ids.join(", ")}
              </p>
            {/if}
          </div>
        {/each}
      </div>

      <div
        class="flex flex-wrap items-center justify-end gap-2 border-t border-[var(--border-control)] px-5 py-3.5"
      >
        <button
          type="button"
          onclick={() => launcher.cancelGuardrailModal()}
          class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3.5 py-1.5 text-[13px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={() => launcher.confirmLaunchAnyway()}
          class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3.5 py-1.5 text-[13px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
        >
          Launch Anyway
        </button>
        {#if hasSuggestedDisables}
          <button
            type="button"
            onclick={() => launcher.confirmLaunchResolveAuto()}
            class="rounded-[4px] bg-[var(--accent)] px-3.5 py-1.5 text-[13px] font-semibold text-[var(--accent-fg)] hover:opacity-90"
          >
            Resolve Automatically
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if launcher.pendingMutatorConfirm}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="mutator-modal-title"
  >
    <div
      class="w-full max-w-[480px] rounded-[8px] border border-[var(--border-control)] bg-[var(--bg-card)] shadow-2xl"
    >
      <div
        class="flex items-start justify-between gap-4 border-b border-[var(--border-control)] px-5 py-4"
      >
        <div class="flex items-center gap-2">
          <AlertTriangle size={17} class="shrink-0 text-[var(--status-warning)]" />
          <h2 id="mutator-modal-title" class="text-[15px] font-semibold text-[var(--fg-primary)]">
            Enable opt-in utility mod?
          </h2>
        </div>
        <button
          type="button"
          onclick={handleMutatorCancel}
          aria-label="Close opt-in confirmation dialog"
          class="rounded-[4px] p-1 text-[var(--fg-secondary)] hover:bg-[var(--hover-subtle)]"
        >
          <X size={16} />
        </button>
      </div>

      <div class="px-5 py-4 text-[13px] leading-relaxed text-[var(--fg-secondary)]">
        <p class="font-medium text-[var(--fg-primary)]">{launcher.pendingMutatorConfirm.name}</p>
        <p class="mt-1.5">
          {launcher.pendingMutatorConfirm.guardrails.warning_message ??
            launcher.pendingMutatorConfirm.description}
        </p>
        <p class="mt-2.5 text-[12px]">
          Opt-in cheat and save/achievement mutators stay disabled by default and are never
          auto-enabled.
        </p>
      </div>

      <div
        class="flex items-center justify-end gap-2 border-t border-[var(--border-control)] px-5 py-3.5"
      >
        <button
          type="button"
          onclick={handleMutatorCancel}
          class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3.5 py-1.5 text-[13px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
        >
          Keep Disabled
        </button>
        <button
          type="button"
          onclick={handleMutatorConfirm}
          class="rounded-[4px] bg-[var(--accent)] px-3.5 py-1.5 text-[13px] font-semibold text-[var(--accent-fg)] hover:opacity-90"
        >
          Enable Anyway
        </button>
      </div>
    </div>
  </div>
{/if}
