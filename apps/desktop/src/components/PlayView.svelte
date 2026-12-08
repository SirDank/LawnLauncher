<script lang="ts">
  import { AlertTriangle, History, RotateCcw, SlidersHorizontal, X } from "@lucide/svelte";
  import { formatDuration } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";
  import LaunchSummaryCard from "./play/LaunchSummaryCard.svelte";
  import ModeSelectorBar from "./play/ModeSelectorBar.svelte";
  import OfficialEaPanel from "./play/OfficialEaPanel.svelte";
  import OfflineAiPanel from "./play/OfflineAiPanel.svelte";
  import PrivateServerPanel from "./play/PrivateServerPanel.svelte";

  const modeHeading = $derived.by(() => {
    switch (launcher.activeMode) {
      case "official_ea":
        return {
          title: "Official EA",
          subtitle: "Private plugins and proxy DLLs stay cleared when starting through EA App."
        };
      case "offline_ai":
        return {
          title: "Offline AI",
          subtitle:
            "Starts straight into Garden Ops with Map Loader ready — no EA App or admin prompt."
        };
      case "gardengate":
        return {
          title: "GardenGate",
          subtitle: "Host an in-client Listen Server or join a local, LAN, or Direct IP host."
        };
      case "cypress":
        return {
          title: "Cypress",
          subtitle: "Run a local dedicated server or join a remote Cypress host by IP."
        };
    }
  });
</script>

{#if launcher.bootstrap && launcher.config}
  <div class="space-y-5">
    {#if launcher.showLkgRollbackBanner && launcher.lastSessionOutcome && launcher.bootstrap.latest_lkg}
      <section
        aria-label="Last-Known-Good crash rollback suggestion"
        class="surface-card border-[var(--status-warning)]/60 px-4 py-3.5"
      >
        <div class="flex flex-wrap items-start justify-between gap-3">
          <div class="flex items-start gap-2.5 text-[13px]">
            <AlertTriangle size={16} class="mt-0.5 shrink-0 text-[var(--status-warning)]" />
            <div>
              <div class="font-semibold text-[var(--fg-primary)]">
                GW1 closed early ({formatDuration(
                  launcher.lastSessionOutcome.duration_secs
                )}{launcher.lastSessionOutcome.exit_code !== null
                  ? `, code ${launcher.lastSessionOutcome.exit_code}`
                  : ""})
              </div>
              <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
                A working snapshot is ready for this preset ({launcher.bootstrap.latest_lkg
                  .enabled_mod_ids.length} mods from a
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
              class="fluent-btn-primary px-3 py-1.5 text-[12px]"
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
              class="fluent-btn-danger px-3 py-1.5 text-[12px] font-medium"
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
        class="surface-card flex flex-wrap items-center justify-between gap-3 border-[var(--status-warning)]/60 px-4 py-3 text-[13px]"
      >
        <div class="flex items-start gap-2.5">
          <AlertTriangle size={16} class="mt-0.5 shrink-0 text-[var(--status-warning)]" />
          <div>
            <span class="font-semibold text-[var(--fg-primary)]">Plugin load warning</span>
            <span class="ml-1.5 text-[var(--fg-secondary)]">
              Module failed to load last session: {launcher.proxyWarningMessage}. Check
              <code class="mono text-[12px]">dinput8-proxy.log</code>.
            </span>
          </div>
        </div>
        <button
          type="button"
          onclick={() => (launcher.activeTab = "diagnostics")}
          class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
        >
          Open Diagnostics
        </button>
      </section>
    {/if}

    <ModeSelectorBar />

    <div class="grid grid-cols-1 items-start gap-5 lg:grid-cols-12">
      <section class="surface-card p-6 lg:col-span-8">
        <div
          class="flex flex-wrap items-start justify-between gap-4 border-b border-[var(--border-control)] pb-4"
        >
          <div class="min-w-0 flex-1">
            <h2 class="text-[16px] font-semibold tracking-[-0.01em] text-[var(--fg-primary)]">
              {modeHeading.title}
            </h2>
            <p class="mt-1 text-[13px] text-[var(--fg-secondary)]">
              {modeHeading.subtitle}
            </p>
          </div>
          <button
            type="button"
            onclick={() => launcher.openModsForActiveMode()}
            class="fluent-btn shrink-0 px-3 py-1.5 text-[12px] font-medium"
          >
            <SlidersHorizontal size={13} />
            Configure Mods
          </button>
        </div>

        <div class="pt-5">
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
