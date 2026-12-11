<script lang="ts">
  import { AlertTriangle, Download, DownloadCloud, RefreshCw, X } from "@lucide/svelte";
  import { launcher } from "../lib/state.svelte";
  import { formatBytes } from "../lib/types";

  const progressPct = $derived(
    launcher.coreFetchBanner.totalCount > 0
      ? Math.round(
          (launcher.coreFetchBanner.completedCount / launcher.coreFetchBanner.totalCount) * 100
        )
      : 0
  );
</script>

{#if launcher.updateCheck?.update_available && !launcher.updateBannerDismissed}
  <section aria-label="App update available" class="surface-card mb-5 px-4 py-3">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-2.5 text-[13px]">
        <DownloadCloud size={15} class="shrink-0 text-[var(--accent)]" />
        <div>
          <span class="font-medium text-[var(--fg-primary)]">
            LawnLauncher {launcher.updateCheck.latest_version ?? "update"} is available
          </span>
          <span class="ml-2 text-[var(--fg-secondary)]">
            App-only update · <code class="mono text-[11px]">data/</code>,
            <code class="mono text-[11px]">profiles/</code>, and
            <code class="mono text-[11px]">mods/</code> stay intact.
          </span>
        </div>
      </div>

      <div class="flex items-center gap-2">
        <button
          type="button"
          disabled={!launcher.canApplyUpdate}
          title={launcher.updateBlockedReason ?? undefined}
          onclick={() => launcher.applyUpdate()}
          class="fluent-btn-primary px-3 py-1 text-[12px]"
        >
          <DownloadCloud size={12} />
          {launcher.updatingApp ? "Updating…" : "Update Now"}
        </button>
        <button
          type="button"
          onclick={() => (launcher.updateBannerDismissed = true)}
          aria-label="Dismiss update notification"
          class="rounded-[4px] p-1 text-[var(--fg-secondary)] transition-colors hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]"
        >
          <X size={14} />
        </button>
      </div>
    </div>
  </section>
{/if}

{#if launcher.coreFetchBanner.visible}
  <section aria-label="Core pack sync status" class="surface-card mb-5 px-4 py-3">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-2.5 text-[13px]">
        {#if launcher.coreFetchBanner.error}
          <AlertTriangle size={15} class="shrink-0 text-[var(--status-warning)]" />
          <div>
            <span class="font-medium text-[var(--fg-primary)]">Core Pack sync paused</span>
            <span class="ml-2 text-[var(--fg-secondary)]">{launcher.coreFetchBanner.error}</span>
          </div>
        {:else}
          <Download size={15} class="shrink-0 text-[var(--accent)]" />
          <div>
            <span class="font-medium text-[var(--fg-primary)]">
              Syncing Core Pack mods from mod-assets
            </span>
            <span class="tabular ml-2 text-[var(--fg-secondary)]">
              {launcher.coreFetchBanner.completedCount}/{launcher.coreFetchBanner.totalCount}
              {#if launcher.coreFetchBanner.currentFile}
                · {launcher.coreFetchBanner.currentFile}
              {/if}
              {#if launcher.coreFetchBanner.currentTotalBytes > 0}
                ({formatBytes(launcher.coreFetchBanner.currentBytes)} /
                {formatBytes(launcher.coreFetchBanner.currentTotalBytes)})
              {/if}
            </span>
          </div>
        {/if}
      </div>

      {#if launcher.coreFetchBanner.error}
        <button
          type="button"
          onclick={() => launcher.syncCoreMods()}
          class="fluent-btn px-3 py-1 text-[12px] font-medium"
        >
          <RefreshCw size={12} />
          Retry
        </button>
      {:else}
        <span class="mono text-[12px] text-[var(--fg-secondary)]">{progressPct}%</span>
      {/if}
    </div>

    {#if !launcher.coreFetchBanner.error}
      <div
        role="progressbar"
        aria-label="Core Pack mod sync progress"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={progressPct}
        class="mt-2.5 h-1 w-full overflow-hidden rounded-full bg-[var(--border-control)]"
      >
        <div
          class="h-full bg-[var(--accent)] transition-[width] duration-200"
          style="width: {Math.max(progressPct, 6)}%"
        ></div>
      </div>
    {/if}
  </section>
{/if}
