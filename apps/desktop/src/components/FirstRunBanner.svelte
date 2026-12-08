<script lang="ts">
  import { AlertTriangle, Download, RefreshCw } from "@lucide/svelte";
  import { collectAutoSetupAssetIds } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";

  const progressPct = $derived(
    launcher.coreFetchBanner.totalCount > 0
      ? Math.round(
          (launcher.coreFetchBanner.completedCount / launcher.coreFetchBanner.totalCount) * 100
        )
      : 0
  );

  function retryFetch() {
    if (!launcher.bootstrap) return;
    const missing = collectAutoSetupAssetIds(launcher.bootstrap.mods, launcher.bootstrap.tools);
    if (missing.length > 0) {
      launcher.runCoreAssetBackgroundFetch(missing);
    }
  }
</script>

{#if launcher.coreFetchBanner.visible}
  <section
    aria-label="Core pack verification status"
    class="surface-card mb-4 rounded-[4px] px-4 py-3"
  >
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-2.5 text-[13px]">
        {#if launcher.coreFetchBanner.error}
          <AlertTriangle size={16} class="shrink-0 text-[var(--status-warning)]" />
          <div>
            <span class="font-medium text-[var(--fg-primary)]">Core pack verification paused</span>
            <span class="ml-2 text-[var(--fg-secondary)]">{launcher.coreFetchBanner.error}</span>
          </div>
        {:else}
          <Download size={16} class="shrink-0 text-[var(--accent)]" />
          <div>
            <span class="font-medium text-[var(--fg-primary)]">
              Verifying core mods and runtime tools
            </span>
            <span class="tabular ml-2 text-[var(--fg-secondary)]">
              {launcher.coreFetchBanner.completedCount}/{launcher.coreFetchBanner.totalCount}
              {#if launcher.coreFetchBanner.currentFile}
                · {launcher.coreFetchBanner.currentFile}
              {/if}
            </span>
          </div>
        {/if}
      </div>

      {#if launcher.coreFetchBanner.error}
        <button
          type="button"
          onclick={retryFetch}
          class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-2.5 py-1 text-[12px] font-medium text-[var(--fg-primary)] transition-colors hover:bg-[var(--hover-subtle)]"
        >
          <RefreshCw size={13} />
          Retry
        </button>
      {:else}
        <span class="mono text-[12px] text-[var(--fg-secondary)]">{progressPct}%</span>
      {/if}
    </div>

    {#if !launcher.coreFetchBanner.error}
      <div
        role="progressbar"
        aria-label="Core asset verification progress"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={progressPct}
        class="mt-2.5 h-[3px] w-full overflow-hidden rounded-full bg-[var(--border-control)]"
      >
        <div
          class="h-full bg-[var(--accent)] transition-all duration-200"
          style="width: {Math.max(progressPct, 6)}%"
        ></div>
      </div>
    {/if}
  </section>
{/if}
