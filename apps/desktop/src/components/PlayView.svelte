<script lang="ts">
  import { AlertTriangle, History, RotateCcw, SlidersHorizontal, X } from "@lucide/svelte";
  import { formatDuration } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";
  import LaunchSummaryCard from "./play/LaunchSummaryCard.svelte";
  import ModeSelectorBar from "./play/ModeSelectorBar.svelte";
  import OfficialEaPanel from "./play/OfficialEaPanel.svelte";
  import OfflineAiPanel from "./play/OfflineAiPanel.svelte";
  import PrivateServerPanel from "./play/PrivateServerPanel.svelte";
</script>

{#if launcher.bootstrap && launcher.config}
  <div class="space-y-5">
    {#if launcher.showLkgRollbackBanner && launcher.lastSessionOutcome && launcher.bootstrap.latest_lkg}
      <section
        aria-label="Last-Known-Good crash rollback suggestion"
        class="surface-card rounded-[4px] border-[var(--status-warning)] px-4 py-3.5"
      >
        <div class="flex flex-wrap items-start justify-between gap-3">
          <div class="flex items-start gap-2.5 text-[13px]">
            <AlertTriangle size={16} class="mt-0.5 shrink-0 text-[var(--status-warning)]" />
            <div>
              <div class="font-semibold text-[var(--fg-primary)]">
                GW1 closed early ({formatDuration(launcher.lastSessionOutcome.duration_secs)}
                {launcher.lastSessionOutcome.exit_code !== null
                  ? `, code ${launcher.lastSessionOutcome.exit_code}`
                  : ""})
              </div>
              <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
                A working snapshot is available for this preset ({launcher.bootstrap.latest_lkg
                  .enabled_mod_ids.length} mod(s) from a
                {formatDuration(launcher.bootstrap.latest_lkg.session_duration_secs)} session).
              </p>
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onclick={async () => {
                await launcher.rollbackLkg();
                await launcher.dismissSessionBanner();
              }}
              class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[var(--accent-fg)] transition hover:opacity-90"
            >
              <History size={13} />
              Restore Snapshot
            </button>
            <button
              type="button"
              onclick={async () => {
                await launcher.panicReset();
                await launcher.dismissSessionBanner();
              }}
              class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--status-critical)] px-3 py-1.5 text-[12px] font-medium text-[var(--status-critical)] transition-colors hover:bg-[var(--hover-subtle)]"
            >
              <RotateCcw size={13} />
              Vanilla Reset
            </button>
            <button
              type="button"
              aria-label="Dismiss rollback suggestion"
              onclick={() => launcher.dismissSessionBanner()}
              class="rounded-[4px] p-1 text-[var(--fg-secondary)] transition-colors hover:bg-[var(--hover-subtle)]"
            >
              <X size={14} />
            </button>
          </div>
        </div>
      </section>
    {/if}

    {#if launcher.proxyWarningMessage}
      <section
        aria-label="Proxy DLL load warning"
        class="surface-card flex flex-wrap items-center justify-between gap-3 rounded-[4px] border-[var(--status-warning)] px-4 py-3 text-[13px]"
      >
        <div class="flex items-start gap-2.5">
          <AlertTriangle size={16} class="mt-0.5 shrink-0 text-[var(--status-warning)]" />
          <div>
            <span class="font-semibold text-[var(--fg-primary)]">Plugin load warning</span>
            <span class="ml-1.5 text-[var(--fg-secondary)]">
              A required module did not load last session: {launcher.proxyWarningMessage}. Check
              Diagnostics &rarr; <code class="mono text-[12px]">dinput8-proxy.log</code>.
            </span>
          </div>
        </div>
        <button
          type="button"
          onclick={() => (launcher.activeTab = "diagnostics")}
          class="whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-2.5 py-1 text-[12px] font-medium text-[var(--fg-primary)] transition-colors hover:bg-[var(--hover-subtle)]"
        >
          Open Diagnostics
        </button>
      </section>
    {/if}

    <ModeSelectorBar />

    <div class="grid grid-cols-1 gap-5 lg:grid-cols-12">
      <section class="surface-card rounded-[4px] p-5 lg:col-span-8">
        <div
          class="flex flex-wrap items-center justify-between gap-4 border-b border-[var(--border-control)] pb-4"
        >
          <div class="min-w-[200px] flex-1">
            <div class="text-[12px] font-medium text-[var(--fg-secondary)]">
              Mod Preset ({launcher.formatMode(launcher.activeMode)})
            </div>
            <div class="mt-0.5 flex flex-wrap items-baseline gap-2">
              <span class="text-[14px] font-semibold text-[var(--fg-primary)]">
                {launcher.activeProfile?.name ?? "Default"}
              </span>
              <span class="tabular text-[12px] text-[var(--fg-secondary)]">
                · {launcher.enabledModsInActiveProfile.length} enabled
              </span>
            </div>
          </div>
          <button
            type="button"
            onclick={() => launcher.openModsForActiveMode()}
            class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[13px] font-medium text-[var(--fg-primary)] transition-colors hover:bg-[var(--hover-subtle)]"
          >
            <SlidersHorizontal size={14} />
            Configure Mods
          </button>
        </div>

        <div class="pt-4">
          {#if launcher.activeMode === "official_ea"}
            <OfficialEaPanel />
          {:else if launcher.activeMode === "offline_ai"}
            <OfflineAiPanel />
          {:else if launcher.activeMode === "gardengate"}
            <PrivateServerPanel mode="gardengate" />
          {:else if launcher.activeMode === "cypress"}
            <PrivateServerPanel mode="cypress" />
          {/if}
        </div>
      </section>

      <LaunchSummaryCard />
    </div>
  </div>
{/if}
