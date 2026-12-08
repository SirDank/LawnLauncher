<script lang="ts">
  import { AlertTriangle, CheckCircle2, Play, ShieldCheck } from "@lucide/svelte";
  import { formatDuration } from "../../lib/rules";
  import { launcher } from "../../lib/state.svelte";
  import { formatBytes } from "../../lib/types";

  const totalEnabledBytes = $derived(
    launcher.enabledModsInActiveProfile.reduce((sum, m) => sum + (m.size_bytes || 0), 0)
  );

  const isStockOfficial = $derived(
    launcher.activeMode === "official_ea" && !launcher.config?.official_ea_modded
  );

  const primaryCtaLabel = $derived(
    launcher.launching
      ? "Preparing Launch..."
      : launcher.activeMode === "official_ea"
        ? "Launch Official EA"
        : launcher.activeMode === "offline_ai"
          ? "Launch Offline AI"
          : launcher.activeMode === "gardengate"
            ? "Join GardenGate Server"
            : "Join Cypress Server"
  );
</script>

{#if launcher.bootstrap && launcher.config}
  <aside
    class="surface-card flex flex-col justify-between rounded-[4px] border-[var(--border-strong)] p-5 lg:sticky lg:top-0 lg:col-span-4 lg:self-start"
  >
    <div>
      <div class="flex items-center justify-between gap-2">
        <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Launch Summary</h2>
        {#if launcher.bootstrap.discovery.exe_valid}
          <span
            class="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--status-nominal)]"
          >
            <CheckCircle2 size={12} />
            Ready
          </span>
        {:else}
          <button
            type="button"
            onclick={() => (launcher.activeTab = "settings")}
            class="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--status-warning)] underline-offset-2 hover:underline"
          >
            <AlertTriangle size={12} />
            Set game path
          </button>
        {/if}
      </div>

      <dl class="mt-3 space-y-2 text-[13px]">
        <div class="flex items-center justify-between gap-2">
          <dt class="text-[var(--fg-secondary)]">Mode</dt>
          <dd class="font-medium text-[var(--fg-primary)]">
            {launcher.formatMode(launcher.activeMode)}
          </dd>
        </div>
        <div class="flex items-center justify-between gap-2">
          <dt class="text-[var(--fg-secondary)]">Preset</dt>
          <dd class="truncate font-medium text-[var(--fg-primary)]">
            {launcher.activeProfile?.name ?? "None"}
          </dd>
        </div>
        <div class="flex items-center justify-between gap-2">
          <dt class="text-[var(--fg-secondary)]">Active Mods</dt>
          <dd class="tabular text-[var(--fg-primary)]">
            {#if isStockOfficial}
              0 (Stock Vanilla)
            {:else}
              {launcher.enabledModsInActiveProfile.length} · {formatBytes(totalEnabledBytes)}
            {/if}
          </dd>
        </div>
        <div class="flex items-center justify-between gap-2">
          <dt class="text-[var(--fg-secondary)]">Plugins</dt>
          <dd class="text-[var(--fg-primary)]">
            {launcher.activeMode === "official_ea" ? "Disabled (Clean)" : "Verified"}
          </dd>
        </div>
        {#if launcher.activeMode === "cypress"}
          <div class="flex items-center justify-between gap-2">
            <dt class="text-[var(--fg-secondary)]">Local Server</dt>
            <dd
              class="mono text-[12px] {launcher.cypressServer.running
                ? 'text-[var(--status-nominal)]'
                : 'text-[var(--fg-secondary)]'}"
            >
              {launcher.cypressServer.running ? `UDP ${launcher.cypressServer.port}` : "Stopped"}
            </dd>
          </div>
        {/if}
      </dl>

      <div class="mt-4 border-t border-[var(--border-control)] pt-3">
        <div class="text-[12px] font-medium text-[var(--fg-secondary)]">Load Order</div>
        {#if isStockOfficial}
          <p class="mt-1.5 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
            Stock Official EA launches without mods so online matchmaking stays vanilla.
          </p>
        {:else if launcher.enabledModsInActiveProfile.length === 0}
          <p class="mt-1.5 text-[12px] text-[var(--fg-secondary)]">
            No mods enabled in this preset.
          </p>
        {:else}
          <ol
            class="mt-1.5 max-h-[210px] space-y-1 overflow-y-auto pr-1 text-[12px] text-[var(--fg-primary)]"
          >
            {#each launcher.enabledModsInActiveProfile as mod, idx (mod.id)}
              <li class="flex items-center justify-between gap-2">
                <span class="truncate">
                  <span class="mono mr-1.5 text-[var(--fg-secondary)]">{idx + 1}.</span>
                  {mod.name}
                </span>
                <span class="mono shrink-0 text-[11px] text-[var(--fg-secondary)]">
                  {mod.fbmod_version ? `v${mod.fbmod_version}` : mod.format}
                </span>
              </li>
            {/each}
          </ol>
        {/if}
      </div>
    </div>

    <div class="mt-5 space-y-3 border-t border-[var(--border-control)] pt-4">
      {#if launcher.frostyProgress}
        <div class="space-y-1.5" aria-live="polite">
          <div class="flex items-center justify-between text-[12px]">
            <span class="truncate text-[var(--fg-primary)]">
              {launcher.frostyProgress.message}
            </span>
            <span class="mono shrink-0 text-[var(--fg-secondary)]">
              {launcher.frostyProgress.percent}%
            </span>
          </div>
          <div
            role="progressbar"
            aria-label="Mod compilation progress"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={launcher.frostyProgress.percent}
            class="h-[3px] w-full overflow-hidden rounded-full bg-[var(--border-control)]"
          >
            <div
              class="h-full bg-[var(--accent)] transition-all duration-200"
              style="width: {launcher.frostyProgress.percent}%"
            ></div>
          </div>
        </div>
      {:else if launcher.lastSessionOutcome}
        <div class="flex items-center gap-2 text-[12px] text-[var(--fg-secondary)]">
          <ShieldCheck size={14} class="shrink-0 text-[var(--status-nominal)]" />
          <span class="tabular">
            Last session: {formatDuration(launcher.lastSessionOutcome.duration_secs)}
            {launcher.lastSessionOutcome.qualified_for_lkg ? " · Snapshot saved" : ""}
          </span>
        </div>
      {/if}

      <button
        type="button"
        disabled={launcher.launching}
        onclick={() => launcher.requestLaunch()}
        class="flex w-full items-center justify-center gap-2 whitespace-nowrap rounded-[4px] bg-[var(--accent)] px-4 py-2.5 text-[14px] font-semibold text-[var(--accent-fg)] transition hover:opacity-90 active:scale-[0.99] disabled:opacity-50"
      >
        <Play size={16} />
        {primaryCtaLabel}
      </button>
    </div>
  </aside>
{/if}
