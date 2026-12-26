<script lang="ts">
  import { AlertTriangle, Trash2, X } from "@lucide/svelte";
  import { tick } from "svelte";
  import { trapFocusKeydown } from "../lib/a11y";
  import { launcher } from "../lib/state.svelte";

  let uninstallDialogEl = $state<HTMLDivElement | null>(null);
  let uninstallCancelBtn = $state<HTMLButtonElement | null>(null);

  let presetDialogEl = $state<HTMLFormElement | null>(null);
  let presetNameInputEl = $state<HTMLInputElement | null>(null);
  let presetDeleteCancelBtn = $state<HTMLButtonElement | null>(null);

  let presetName = $state("");
  let presetDesc = $state("");
  let presetError = $state("");

  const isUninstallOpen = $derived(Boolean(launcher.pendingUninstallMod));
  const isPresetOpen = $derived(Boolean(launcher.pendingPresetModal));

  const presetTitle = $derived.by(() => {
    const modal = launcher.pendingPresetModal;
    if (!modal) return "";
    switch (modal.mode) {
      case "create":
        return "New Preset";
      case "duplicate":
        return "Duplicate Preset";
      case "rename":
        return "Rename Preset";
      case "delete":
        return "Delete Custom Preset";
    }
  });

  const presetSubmitLabel = $derived.by(() => {
    const modal = launcher.pendingPresetModal;
    if (!modal) return "";
    switch (modal.mode) {
      case "create":
        return launcher.savingPreset ? "Creating…" : "Create Preset";
      case "duplicate":
        return launcher.savingPreset ? "Duplicating…" : "Duplicate Preset";
      case "rename":
        return launcher.savingPreset ? "Saving…" : "Save Changes";
      case "delete":
        return launcher.savingPreset ? "Deleting…" : "Delete Preset";
    }
  });

  $effect(() => {
    const modal = launcher.pendingPresetModal;
    if (!modal) return;
    presetError = "";
    if (modal.mode === "create") {
      presetName = "";
      presetDesc = "";
    } else if (modal.mode === "duplicate") {
      presetName = `${modal.profile?.name ?? "Preset"} Copy`.slice(0, 64);
      presetDesc = modal.profile?.description ?? "";
    } else if (modal.mode === "rename") {
      presetName = modal.profile?.name ?? "";
      presetDesc = modal.profile?.description ?? "";
    }
  });

  $effect(() => {
    if (!isUninstallOpen && !isPresetOpen) return;
    const previouslyFocused = document.activeElement as HTMLElement | null;

    tick().then(() => {
      if (isUninstallOpen) {
        uninstallCancelBtn?.focus();
      } else if (launcher.pendingPresetModal?.mode === "delete") {
        presetDeleteCancelBtn?.focus();
      } else if (isPresetOpen) {
        presetNameInputEl?.focus();
        presetNameInputEl?.select();
      }
    });

    return () => {
      if (previouslyFocused?.isConnected) {
        previouslyFocused.focus();
      }
    };
  });

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Tab") {
      if (isUninstallOpen) {
        trapFocusKeydown(event, uninstallDialogEl);
      } else if (isPresetOpen) {
        trapFocusKeydown(event, presetDialogEl);
      }
      return;
    }
    if (event.key !== "Escape") return;
    if (isUninstallOpen) {
      launcher.cancelUninstallMod();
    } else if (isPresetOpen) {
      launcher.closePresetModal();
    }
  }

  function handleBackdropClick(event: MouseEvent, onClose: () => void) {
    if (event.target === event.currentTarget) {
      onClose();
    }
  }

  async function submitPresetForm(event: SubmitEvent) {
    event.preventDefault();
    const modal = launcher.pendingPresetModal;
    if (!modal) return;

    if (modal.mode === "delete") {
      if (modal.profile) {
        await launcher.deletePreset(modal.profile.id);
      }
      return;
    }

    const cleanName = presetName.trim();
    if (!cleanName) {
      presetError = "Enter a preset name.";
      presetNameInputEl?.focus();
      return;
    }
    presetError = "";

    if (modal.mode === "create") {
      await launcher.createPreset(cleanName, presetDesc);
    } else if (modal.mode === "duplicate" && modal.profile) {
      await launcher.duplicatePreset(modal.profile.id, cleanName);
    } else if (modal.mode === "rename" && modal.profile) {
      await launcher.renamePreset(modal.profile.id, cleanName, presetDesc);
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isUninstallOpen && launcher.pendingUninstallMod}
  {@const mod = launcher.pendingUninstallMod}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="uninstall-modal-title"
    tabindex="-1"
    onclick={(e) => handleBackdropClick(e, () => launcher.cancelUninstallMod())}
  >
    <div
      bind:this={uninstallDialogEl}
      class="w-full max-w-[460px] rounded-[8px] border border-[var(--border-strong)] bg-[var(--bg-elevated)]"
      style="box-shadow: var(--shadow-dialog)"
    >
      <div
        class="flex items-start justify-between gap-4 border-b border-[var(--border-control)] px-5 py-4"
      >
        <div class="flex items-start gap-2.5">
          <AlertTriangle size={18} class="mt-0.5 shrink-0 text-[var(--status-critical)]" />
          <div>
            <h2
              id="uninstall-modal-title"
              class="text-[16px] font-semibold text-[var(--fg-primary)]"
            >
              {mod.local_import ? "Remove local mod?" : "Uninstall mod file?"}
            </h2>
            <p class="mt-1 text-[13px] text-[var(--fg-secondary)]">{mod.name}</p>
          </div>
        </div>
        <button
          type="button"
          aria-label="Close dialog"
          disabled={launcher.uninstallingMod}
          onclick={() => launcher.cancelUninstallMod()}
          class="rounded-[4px] p-1 text-[var(--fg-secondary)] transition-colors hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)] disabled:opacity-40"
        >
          <X size={16} />
        </button>
      </div>

      <div class="space-y-3 px-5 py-4 text-[13px] leading-relaxed text-[var(--fg-secondary)]">
        {#if mod.local_import}
          <p>
            This permanently deletes <code class="mono text-[12px]">{mod.source_relpath}</code> from your
            portable folder and removes this mod entry from all presets.
          </p>
        {:else}
          <p>
            This deletes <code class="mono text-[12px]">{mod.source_relpath}</code> from disk and disables
            it across all presets. The catalog card stays visible so you can re-download it anytime.
          </p>
        {/if}
      </div>

      <div
        class="flex items-center justify-end gap-2 border-t border-[var(--border-control)] px-5 py-3.5"
      >
        <button
          bind:this={uninstallCancelBtn}
          type="button"
          disabled={launcher.uninstallingMod}
          onclick={() => launcher.cancelUninstallMod()}
          class="fluent-btn px-3.5 py-1.5 text-[12px] font-medium"
        >
          Cancel
        </button>
        <button
          type="button"
          disabled={launcher.uninstallingMod}
          onclick={() => launcher.confirmUninstallMod()}
          class="inline-flex items-center gap-1.5 rounded-[6px] bg-[var(--status-critical)] px-3.5 py-1.5 text-[12px] font-semibold text-white transition-opacity hover:opacity-90 disabled:opacity-50"
        >
          <Trash2 size={13} />
          {#if launcher.uninstallingMod}
            Removing…
          {:else if mod.local_import}
            Remove Mod
          {:else}
            Uninstall File
          {/if}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if isPresetOpen && launcher.pendingPresetModal}
  {@const modal = launcher.pendingPresetModal}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="preset-modal-title"
    tabindex="-1"
    onclick={(e) => handleBackdropClick(e, () => launcher.closePresetModal())}
  >
    <form
      bind:this={presetDialogEl}
      onsubmit={submitPresetForm}
      class="w-full max-w-[460px] rounded-[8px] border border-[var(--border-strong)] bg-[var(--bg-elevated)]"
      style="box-shadow: var(--shadow-dialog)"
    >
      <div
        class="flex items-start justify-between gap-4 border-b border-[var(--border-control)] px-5 py-4"
      >
        <div>
          <h2 id="preset-modal-title" class="text-[16px] font-semibold text-[var(--fg-primary)]">
            {presetTitle}
          </h2>
          {#if modal.mode === "duplicate" && modal.profile}
            <p class="mt-1 text-[12px] text-[var(--fg-secondary)]">
              Copies {modal.profile.mods.filter((m) => m.enabled).length} enabled mods and load order
              from "{modal.profile.name}".
            </p>
          {/if}
        </div>
        <button
          type="button"
          aria-label="Close dialog"
          disabled={launcher.savingPreset}
          onclick={() => launcher.closePresetModal()}
          class="rounded-[4px] p-1 text-[var(--fg-secondary)] transition-colors hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)] disabled:opacity-40"
        >
          <X size={16} />
        </button>
      </div>

      <div class="space-y-3.5 px-5 py-4">
        {#if modal.mode === "delete" && modal.profile}
          <p class="text-[13px] leading-relaxed text-[var(--fg-secondary)]">
            Delete custom preset <strong class="text-[var(--fg-primary)]">
              {modal.profile.name}
            </strong>? Any launch mode currently using it will switch back to its built-in default
            (Official or Private). Installed mod files are not deleted.
          </p>
        {:else}
          <div>
            <label
              for="preset-name-input"
              class="block text-[12px] font-medium text-[var(--fg-secondary)]"
            >
              Preset Name
            </label>
            <input
              bind:this={presetNameInputEl}
              id="preset-name-input"
              type="text"
              maxlength="64"
              autocomplete="off"
              bind:value={presetName}
              placeholder="e.g. Night Ops, Co-op Friends"
              aria-invalid={Boolean(presetError)}
              aria-describedby={presetError ? "preset-name-error" : undefined}
              class="fluent-input mt-1.5 w-full px-3 py-2 text-[13px]"
            />
            {#if presetError}
              <p
                id="preset-name-error"
                role="alert"
                class="mt-1 text-[11px] text-[var(--status-critical)]"
              >
                {presetError}
              </p>
            {/if}
          </div>

          {#if modal.mode === "create" || modal.mode === "rename"}
            <div>
              <label
                for="preset-desc-input"
                class="block text-[12px] font-medium text-[var(--fg-secondary)]"
              >
                Description (optional)
              </label>
              <input
                id="preset-desc-input"
                type="text"
                maxlength="140"
                autocomplete="off"
                bind:value={presetDesc}
                placeholder="Short note about this mod setup"
                class="fluent-input mt-1.5 w-full px-3 py-2 text-[13px]"
              />
            </div>
          {/if}
        {/if}
      </div>

      <div
        class="flex items-center justify-end gap-2 border-t border-[var(--border-control)] px-5 py-3.5"
      >
        <button
          bind:this={presetDeleteCancelBtn}
          type="button"
          disabled={launcher.savingPreset}
          onclick={() => launcher.closePresetModal()}
          class="fluent-btn px-3.5 py-1.5 text-[12px] font-medium"
        >
          Cancel
        </button>
        {#if modal.mode === "delete"}
          <button
            type="submit"
            disabled={launcher.savingPreset}
            class="inline-flex items-center gap-1.5 rounded-[6px] bg-[var(--status-critical)] px-3.5 py-1.5 text-[12px] font-semibold text-white transition-opacity hover:opacity-90 disabled:opacity-50"
          >
            <Trash2 size={13} />
            {presetSubmitLabel}
          </button>
        {:else}
          <button
            type="submit"
            disabled={launcher.savingPreset}
            class="fluent-btn-primary px-3.5 py-1.5 text-[12px]"
          >
            {presetSubmitLabel}
          </button>
        {/if}
      </div>
    </form>
  </div>
{/if}
