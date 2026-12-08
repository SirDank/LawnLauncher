<script lang="ts">
  import {
    AlertTriangle,
    Archive,
    CheckCircle2,
    Copy,
    Download,
    History,
    RefreshCw,
    RotateCcw,
    XCircle
  } from "@lucide/svelte";
  import { handleRovingKeydown } from "../lib/a11y";
  import { formatDuration, formatShortSha } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";
  import type { LogFileName } from "../lib/types";

  let confirmingPanic = $state(false);
  let copiedLogs = $state(false);

  const LOG_FILES: {
    id: LogFileName;
    label: string;
  }[] = [
    { id: "lawnlauncher.log", label: "lawnlauncher.log" },
    { id: "frosty-worker.log", label: "frosty-worker.log" },
    { id: "dinput8-proxy.log", label: "dinput8-proxy.log" },
    { id: "cypress-server.log", label: "cypress-server.log" }
  ];

  async function copyCurrentLogs() {
    try {
      await navigator.clipboard.writeText(launcher.logContent);
      copiedLogs = true;
      launcher.notify("info", `Copied ${launcher.selectedLog} to clipboard.`);
      setTimeout(() => {
        copiedLogs = false;
      }, 2000);
    } catch {
      launcher.notify("warning", "Clipboard access unavailable in this browser context.");
    }
  }

  async function confirmPanicReset() {
    confirmingPanic = false;
    await launcher.panicReset();
  }
</script>

<div class="space-y-5">
  <!-- Health Checks Table -->
  <section
    aria-label="System and portable health checks"
    class="surface-card overflow-hidden rounded-[4px]"
  >
    <div
      class="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-control)] bg-[var(--bg-panel)] px-4 py-3"
    >
      <div>
        <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
          Environment Health Checks
        </h2>
        <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
          {launcher.diagnostics?.webview2_mode ?? "Checking portable runtime..."}
        </p>
      </div>
      <button
        type="button"
        onclick={() => launcher.refreshDiagnostics()}
        class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
      >
        <RefreshCw size={13} />
        Run Health Checks
      </button>
    </div>

    {#if launcher.diagnostics}
      <ul class="divide-y divide-[var(--border-control)]">
        {#each launcher.diagnostics.checks as check (check.id)}
          <li class="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 text-[13px]">
            <div class="min-w-0 flex-1">
              <div class="font-medium text-[var(--fg-primary)]">{check.label}</div>
              <div class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">{check.detail}</div>
            </div>
            <div class="flex shrink-0 items-center gap-1.5 text-[12px] font-semibold">
              {#if check.status === "ok"}
                <CheckCircle2 size={14} class="text-[var(--status-nominal)]" />
                <span class="text-[var(--status-nominal)]">OK</span>
              {:else if check.status === "warning"}
                <AlertTriangle size={14} class="text-[var(--status-warning)]" />
                <span class="text-[var(--status-warning)]">Warning</span>
              {:else}
                <XCircle size={14} class="text-[var(--status-critical)]" />
                <span class="text-[var(--status-critical)]">Error</span>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <!-- Runtime Tools & Frosty SDK Inventory -->
  {#if launcher.bootstrap && launcher.bootstrap.tools.length > 0}
    <section
      aria-label="Runtime tools and Frosty SDK inventory"
      class="surface-card overflow-hidden rounded-[4px]"
    >
      <div
        class="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-control)] bg-[var(--bg-panel)] px-4 py-3"
      >
        <div>
          <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
            Runtime Tools &amp; Frosty SDK (<code class="mono text-[12px]">tools/</code>)
          </h2>
          <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
            Bundled Frosty GW1 runtime assemblies and third-party hook/server DLLs staged cleanly
            inside portable <code class="mono text-[11px]">tools/</code>.
          </p>
        </div>
        <button
          type="button"
          onclick={() => launcher.verifyAndFetchTools()}
          class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
        >
          <Download size={13} />
          Verify Tools
        </button>
      </div>

      <ul class="divide-y divide-[var(--border-control)]">
        {#each launcher.bootstrap.tools as tool (tool.id)}
          <li class="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 text-[13px]">
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <span class="font-medium text-[var(--fg-primary)]">{tool.name}</span>
                <span class="mono text-[11px] text-[var(--fg-secondary)]">
                  v{tool.version} · {tool.license}
                </span>
              </div>
              <div class="mono mt-0.5 text-[11px] text-[var(--fg-secondary)]">
                {tool.install_relpath} · {formatShortSha(tool.sha256)}
              </div>
            </div>
            <div class="flex shrink-0 items-center gap-1.5 text-[12px] font-semibold">
              {#if tool.installed}
                <CheckCircle2 size={14} class="text-[var(--status-nominal)]" />
                <span class="text-[var(--status-nominal)]">
                  {tool.download_policy === "bundled" ? "Bundled" : "Installed"}
                </span>
              {:else if tool.sha256 === "pending_staging"}
                <AlertTriangle size={14} class="text-[var(--fg-secondary)]" />
                <span class="text-[var(--fg-secondary)]">Not Staged</span>
              {:else}
                <AlertTriangle size={14} class="text-[var(--status-warning)]" />
                <span class="text-[var(--status-warning)]">Missing</span>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <!-- Recovery & Support Actions -->
  <section aria-label="Recovery and diagnostics actions" class="surface-card rounded-[4px] p-4">
    <div class="flex flex-wrap items-start justify-between gap-4">
      <div>
        <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Recovery &amp; Rollback</h2>
        <p class="mt-0.5 text-[12px] text-[var(--fg-secondary)]">
          {#if launcher.bootstrap?.latest_lkg}
            Latest working snapshot for {launcher.activeProfile?.name}:
            {launcher.bootstrap.latest_lkg.enabled_mod_ids.length} mod(s) ·
            {formatDuration(launcher.bootstrap.latest_lkg.session_duration_secs)} clean run.
          {:else}
            A 45-second clean session automatically saves a rollback snapshot for this preset.
          {/if}
        </p>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          onclick={() => launcher.exportDiagnostics()}
          class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
        >
          <Archive size={13} />
          Export Diagnostics ZIP
        </button>

        <button
          type="button"
          disabled={!launcher.bootstrap?.latest_lkg}
          onclick={() => launcher.rollbackLkg()}
          class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)] disabled:opacity-45"
        >
          <History size={13} />
          Rollback to LKG Profile
        </button>

        {#if !confirmingPanic}
          <button
            type="button"
            onclick={() => (confirmingPanic = true)}
            class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--status-critical)] px-3 py-1.5 text-[12px] font-medium text-[var(--status-critical)] hover:bg-[var(--hover-subtle)]"
          >
            <RotateCcw size={13} />
            Panic Vanilla Reset
          </button>
        {/if}
      </div>
    </div>

    {#if confirmingPanic}
      <div
        class="mt-3.5 flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-control)] pt-3"
      >
        <p class="text-[12px] text-[var(--fg-primary)]">
          Confirm reset: unstages <code class="mono">dinput8.dll</code> and
          <code class="mono">launch_manifest.json</code>, deletes
          <code class="mono">ModData\</code>, and clears <code class="mono">GAME_DATA_DIR</code>.
          Your portable <code class="mono">mods/</code> and <code class="mono">profiles/</code> stay untouched.
        </p>
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => (confirmingPanic = false)}
            class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1 text-[12px] text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
          >
            Cancel
          </button>
          <button
            type="button"
            onclick={confirmPanicReset}
            class="rounded-[4px] bg-[var(--status-critical)] px-3 py-1 text-[12px] font-semibold text-white hover:opacity-90"
          >
            Confirm Vanilla Reset
          </button>
        </div>
      </div>
    {/if}
  </section>

  <!-- Live Log Viewer -->
  <section aria-label="Launcher log viewer" class="surface-card overflow-hidden rounded-[4px]">
    <div
      class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-control)] bg-[var(--bg-panel)] px-4 py-2"
    >
      <div role="tablist" aria-label="Select log file" class="flex flex-wrap items-center gap-1">
        {#each LOG_FILES as file, idx (file.id)}
          {@const selected = launcher.selectedLog === file.id}
          <button
            type="button"
            role="tab"
            aria-selected={selected}
            tabindex={selected ? 0 : -1}
            onclick={() => launcher.switchLog(file.id)}
            onkeydown={(e) =>
              handleRovingKeydown(e, idx, LOG_FILES, (next) => launcher.switchLog(next.id))}
            class="mono rounded-[3px] px-2.5 py-1 text-[12px] transition-colors {selected
              ? 'bg-[var(--bg-card)] font-semibold text-[var(--fg-primary)]'
              : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
          >
            {file.label}
          </button>
        {/each}
      </div>

      <button
        type="button"
        onclick={copyCurrentLogs}
        class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-2.5 py-1 text-[12px] text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
      >
        <Copy size={12} />
        {copiedLogs ? "Copied" : "Copy Logs"}
      </button>
    </div>

    <pre
      class="mono max-h-[260px] overflow-auto bg-[var(--bg-base)] p-4 text-[12px] leading-relaxed text-[var(--fg-secondary)]">{launcher.logContent ||
        "No log entries recorded yet."}</pre>
  </section>
</div>
