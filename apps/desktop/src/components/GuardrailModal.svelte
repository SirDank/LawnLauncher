<script lang="ts">
  import { AlertTriangle, Info, ShieldAlert, X } from "@lucide/svelte";
  import { tick } from "svelte";
  import { trapFocusKeydown } from "../lib/a11y";
  import { launcher } from "../lib/state.svelte";
  import type { GuardrailSeverity } from "../lib/types";

  let guardrailDialogEl = $state<HTMLDivElement | null>(null);
  let mutatorDialogEl = $state<HTMLDivElement | null>(null);
  let guardrailPrimaryBtn = $state<HTMLButtonElement | null>(null);
  let guardrailFallbackBtn = $state<HTMLButtonElement | null>(null);
  let mutatorCancelBtn = $state<HTMLButtonElement | null>(null);

  const hasSuggestedDisables = $derived(
    (launcher.pendingGuardrails ?? []).some((f) => f.suggested_disable_ids.length > 0)
  );

  const isGuardrailOpen = $derived(
    Boolean(launcher.pendingGuardrails && launcher.pendingGuardrails.length > 0)
  );
  const isMutatorOpen = $derived(Boolean(launcher.pendingMutatorConfirm));

  // Focus first meaningful control when a dialog opens and restore focus on close.
  $effect(() => {
    if (!isGuardrailOpen && !isMutatorOpen) return;
    const previouslyFocused = document.activeElement as HTMLElement | null;

    tick().then(() => {
      if (isMutatorOpen) {
        mutatorCancelBtn?.focus();
      } else if (isGuardrailOpen) {
        (guardrailPrimaryBtn ?? guardrailFallbackBtn)?.focus();
      }
    });

    return () => {
      previouslyFocused?.focus();
    };
  });

  function severityLabel(severity: GuardrailSeverity): string {
    switch (severity) {
      case "critical":
        return "High Risk";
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
    if (event.key === "Tab") {
      if (isMutatorOpen) {
        trapFocusKeydown(event, mutatorDialogEl);
      } else if (isGuardrailOpen) {
        trapFocusKeydown(event, guardrailDialogEl);
      }
      return;
    }
    if (event.key !== "Escape") return;
    if (isMutatorOpen) {
      handleMutatorCancel();
    } else if (isGuardrailOpen) {
      launcher.cancelGuardrailModal();
    }
  }

  function handleBackdropClick(event: MouseEvent, onClose: () => void) {
    if (event.target === event.currentTarget) {
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isGuardrailOpen && launcher.pendingGuardrails}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="guardrail-modal-title"
    tabindex="-1"
    onclick={(e) => handleBackdropClick(e, () => launcher.cancelGuardrailModal())}
  >
    <div
      bind:this={guardrailDialogEl}
      class="w-full max-w-[540px] rounded-[8px] border border-[var(--border-strong)] bg-[var(--bg-elevated)]"
      style="box-shadow: var(--shadow-dialog)"
    >
      <div
        class="flex items-start justify-between gap-4 border-b border-[var(--border-control)] px-5 py-4"
      >
        <div>
          <h2 id="guardrail-modal-title" class="text-[16px] font-semibold text-[var(--fg-primary)]">
            Pre-launch compatibility check
          </h2>
          <p class="mt-0.5 text-[13px] text-[var(--fg-secondary)]">
            Review these mod conflicts or Official EA risks before starting. You can still launch
            anyway.
          </p>
        </div>
        <button
          type="button"
          onclick={() => launcher.cancelGuardrailModal()}
          aria-label="Close compatibility dialog"
          class="rounded-[6px] p-1 text-[var(--fg-secondary)] transition-colors hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]"
        >
          <X size={16} />
        </button>
      </div>

      <div
        class="max-h-80 divide-y divide-[var(--border-control)] overflow-y-auto overscroll-contain px-5 py-1"
      >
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
              <span class="text-[var(--fg-tertiary)]">·</span>
              <span class="text-[var(--fg-primary)]">{finding.title}</span>
            </div>
            <p class="mt-1.5 text-[13px] leading-relaxed text-[var(--fg-secondary)]">
              {finding.message}
            </p>
            {#if finding.affected_mod_ids.length > 0}
              <p class="mono mt-1.5 text-[11px] text-[var(--fg-tertiary)]">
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
          bind:this={guardrailFallbackBtn}
          type="button"
          onclick={() => launcher.cancelGuardrailModal()}
          class="fluent-btn px-3.5 py-1.5 text-[13px] font-medium"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={() => launcher.confirmLaunchAnyway()}
          class="fluent-btn px-3.5 py-1.5 text-[13px] font-medium"
        >
          Launch Anyway
        </button>
        {#if hasSuggestedDisables}
          <button
            bind:this={guardrailPrimaryBtn}
            type="button"
            onclick={() => launcher.confirmLaunchResolveAuto()}
            class="fluent-btn-primary px-3.5 py-1.5 text-[13px]"
          >
            Resolve Automatically
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if isMutatorOpen && launcher.pendingMutatorConfirm}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="mutator-modal-title"
    tabindex="-1"
    onclick={(e) => handleBackdropClick(e, handleMutatorCancel)}
  >
    <div
      bind:this={mutatorDialogEl}
      class="w-full max-w-[460px] rounded-[8px] border border-[var(--border-strong)] bg-[var(--bg-elevated)]"
      style="box-shadow: var(--shadow-dialog)"
    >
      <div
        class="flex items-start justify-between gap-4 border-b border-[var(--border-control)] px-5 py-4"
      >
        <div class="flex items-center gap-2.5">
          <AlertTriangle size={16} class="shrink-0 text-[var(--status-warning)]" />
          <h2 id="mutator-modal-title" class="text-[15px] font-semibold text-[var(--fg-primary)]">
            Enable opt-in utility mod?
          </h2>
        </div>
        <button
          type="button"
          onclick={handleMutatorCancel}
          aria-label="Close opt-in confirmation dialog"
          class="rounded-[6px] p-1 text-[var(--fg-secondary)] transition-colors hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]"
        >
          <X size={16} />
        </button>
      </div>

      <div class="px-5 py-4 text-[13px] leading-relaxed text-[var(--fg-secondary)]">
        <p class="font-semibold text-[var(--fg-primary)]">{launcher.pendingMutatorConfirm.name}</p>
        <p class="mt-1.5">
          {launcher.pendingMutatorConfirm.guardrails.warning_message ??
            launcher.pendingMutatorConfirm.description}
        </p>
        <p class="mt-2.5 text-[12px] text-[var(--fg-tertiary)]">
          Opt-in utilities stay off by default and are never turned on automatically.
        </p>
      </div>

      <div
        class="flex items-center justify-end gap-2 border-t border-[var(--border-control)] px-5 py-3.5"
      >
        <button
          bind:this={mutatorCancelBtn}
          type="button"
          onclick={handleMutatorCancel}
          class="fluent-btn px-3.5 py-1.5 text-[13px] font-medium"
        >
          Keep Disabled
        </button>
        <button
          type="button"
          onclick={handleMutatorConfirm}
          class="fluent-btn-primary px-3.5 py-1.5 text-[13px]"
        >
          Enable Anyway
        </button>
      </div>
    </div>
  </div>
{/if}
