<script lang="ts">
  import {
    AlertTriangle,
    Archive,
    Check,
    CheckCircle2,
    Copy,
    Download,
    History,
    RefreshCw,
    RotateCcw,
    WrapText,
    XCircle
  } from "@lucide/svelte";
  import { handleRovingKeydown } from "../lib/a11y";
  import { formatDuration, formatShortSha } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";
  import type { LogFileName } from "../lib/types";

  let confirmingPanic = $state(false);
  let copiedLogs = $state(false);
  let wrapLines = $state(false);

  const LOG_FILES: {
    id: LogFileName;
    label: string;
  }[] = [
    { id: "lawnlauncher.log", label: "lawnlauncher.log" },
    { id: "frosty-worker.log", label: "frosty-worker.log" },
    { id: "dinput8-proxy.log", label: "dinput8-proxy.log" },
    { id: "gardengate.log", label: "gardengate.log" },
    { id: "cypress-server.log", label: "cypress-server.log" }
  ];

  const checkSummary = $derived.by(() => {
    const checks = launcher.diagnostics?.checks ?? [];
    const ok = checks.filter((c) => c.status === "ok").length;
    return { ok, total: checks.length };
  });

  const toolSummary = $derived.by(() => {
    const tools = launcher.bootstrap?.tools ?? [];
    const installed = tools.filter((t) => t.installed).length;
    return { installed, total: tools.length };
  });

  const logLineCount = $derived(
    launcher.logContent.trim() ? launcher.logContent.trim().split("\n").length : 0
  );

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
  <!-- Top Summary & Actions Row -->
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-[13px] text-[var(--fg-secondary)]">
      {#if checkSummary.total > 0}
        <span class="tabular font-medium text-[var(--fg-primary)]">
          {checkSummary.ok}/{checkSummary.total} checks passing
        </span>
      {/if}
      {#if toolSummary.total > 0}
        <span aria-hidden="true" class="text-[var(--fg-tertiary)]">·</span>
        <span class="tabular">
          {toolSummary.installed}/{toolSummary.total} tools ready
        </span>
      {/if}
      {#if launcher.diagnostics?.webview2_mode}
        <span aria-hidden="true" class="hidden text-[var(--fg-tertiary)] sm:inline">·</span>
        <span class="hidden text-[12px] text-[var(--fg-tertiary)] sm:inline">
          {launcher.diagnostics.webview2_mode}
        </span>
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <button
        type="button"
        onclick={() => launcher.refreshDiagnostics()}
        class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
      >
        <RefreshCw size={13} />
        Run Checks
      </button>

      <button
        type="button"
        onclick={() => launcher.verifyAndFetchTools()}
        class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
      >
        <Download size={13} />
        Verify Tools
      </button>

      <button
        type="button"
        onclick={() => launcher.exportDiagnostics()}
        class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
      >
        <Archive size={13} />
        Export ZIP
      </button>
    </div>
  </div>

  <!-- 2-Column Health & Tools / Recovery Workbench -->
  <div class="grid grid-cols-1 gap-5 lg:grid-cols-12">
    <!-- Left Column: Environment Health Checks -->
    <section
      aria-label="System and portable health checks"
      class="surface-card overflow-hidden lg:col-span-7"
    >
      <div
        class="flex items-center justify-between gap-3 border-b border-[var(--border-control)] bg-[var(--bg-panel)] px-4 py-3"
      >
        <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Health Checks</h2>
        {#if checkSummary.total > 0}
          <span class="tabular text-[12px] text-[var(--fg-tertiary)]">
            {checkSummary.ok} of {checkSummary.total} OK
          </span>
        {/if}
      </div>

      {#if launcher.diagnostics}
        <ul class="divide-y divide-[var(--border-control)]">
          {#each launcher.diagnostics.checks as check (check.id)}
            <li class="flex items-start justify-between gap-4 px-4 py-2.5 text-[13px]">
              <div class="min-w-0 flex-1">
                <div class="font-medium text-[var(--fg-primary)]">{check.label}</div>
                <div class="mt-0.5 text-[12px] leading-snug text-[var(--fg-secondary)]">
                  {check.detail}
                </div>
              </div>
              <div class="flex shrink-0 items-center gap-1.5 pt-0.5 text-[12px] font-semibold">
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

    <!-- Right Column: Runtime Tools + Recovery & Rollback -->
    <div class="flex flex-col gap-5 lg:col-span-5">
      {#if launcher.bootstrap && launcher.bootstrap.tools.length > 0}
        <section
          aria-label="Runtime tools and Frosty SDK inventory"
          class="surface-card overflow-hidden"
        >
          <div
            class="flex items-center justify-between gap-3 border-b border-[var(--border-control)] bg-[var(--bg-panel)] px-4 py-3"
          >
            <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">Runtime Tools</h2>
            <code class="mono text-[11px] text-[var(--fg-tertiary)]">tools/</code>
          </div>

          <ul class="divide-y divide-[var(--border-control)]">
            {#each launcher.bootstrap.tools as tool (tool.id)}
              <li class="flex items-start justify-between gap-3 px-4 py-2.5 text-[13px]">
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                    <span class="font-medium text-[var(--fg-primary)]">{tool.name}</span>
                    <span class="mono text-[11px] text-[var(--fg-tertiary)]">v{tool.version}</span>
                  </div>
                  <div class="mono mt-0.5 truncate text-[11px] text-[var(--fg-secondary)]">
                    {tool.install_relpath} · {formatShortSha(tool.sha256)}
                  </div>
                </div>
                <div class="flex shrink-0 items-center gap-1.5 pt-0.5 text-[12px] font-semibold">
                  {#if tool.installed}
                    <CheckCircle2 size={13} class="text-[var(--status-nominal)]" />
                    <span class="text-[var(--status-nominal)]">
                      {tool.download_policy === "bundled" ? "Bundled" : "Installed"}
                    </span>
                  {:else if tool.sha256 === "pending_staging"}
                    <AlertTriangle size={13} class="text-[var(--fg-secondary)]" />
                    <span class="text-[var(--fg-secondary)]">Not Staged</span>
                  {:else}
                    <AlertTriangle size={13} class="text-[var(--status-warning)]" />
                    <span class="text-[var(--status-warning)]">Missing</span>
                  {/if}
                </div>
              </li>
            {/each}
          </ul>
        </section>
      {/if}

      <section
        aria-label="Recovery and diagnostics actions"
        class="surface-card flex flex-1 flex-col justify-between p-4"
      >
        <div>
          <h2 class="text-[14px] font-semibold text-[var(--fg-primary)]">
            Recovery &amp; Rollback
          </h2>
          <p class="mt-1 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
            {#if launcher.bootstrap?.latest_lkg}
              Working snapshot for {launcher.activeProfile?.name}:
              <span class="tabular text-[var(--fg-primary)]">
                {launcher.bootstrap.latest_lkg.enabled_mod_ids.length} mods
              </span>
              · {formatDuration(launcher.bootstrap.latest_lkg.session_duration_secs)} clean session.
            {:else}
              A 45-second clean session automatically saves a rollback snapshot for this preset.
            {/if}
          </p>
        </div>

        <div class="mt-3.5 flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={!launcher.bootstrap?.latest_lkg}
            onclick={() => launcher.rollbackLkg()}
            class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
          >
            <History size={13} />
            Rollback LKG
          </button>

          {#if !confirmingPanic}
            <button
              type="button"
              onclick={() => (confirmingPanic = true)}
              class="fluent-btn-danger px-3 py-1.5 text-[12px] font-medium"
            >
              <RotateCcw size={13} />
              Vanilla Reset
            </button>
          {/if}
        </div>

        {#if confirmingPanic}
          <div class="mt-3.5 space-y-2.5 border-t border-[var(--border-control)] pt-3">
            <p class="text-[12px] leading-relaxed text-[var(--fg-secondary)]">
              Unstages <code class="mono text-[11px]">dinput8.dll</code> and
              <code class="mono text-[11px]">launch_manifest.json</code>, deletes
              <code class="mono text-[11px]">ModData\</code>, and clears
              <code class="mono text-[11px]">GAME_DATA_DIR</code>. Portable
              <code class="mono text-[11px]">mods/</code> and
              <code class="mono text-[11px]">profiles/</code> stay untouched.
            </p>
            <div class="flex items-center gap-2">
              <button
                type="button"
                onclick={() => (confirmingPanic = false)}
                class="fluent-btn px-3 py-1 text-[12px] font-medium"
              >
                Cancel
              </button>
              <button
                type="button"
                onclick={confirmPanicReset}
                class="inline-flex items-center rounded-[6px] bg-[var(--status-critical)] px-3 py-1 text-[12px] font-semibold text-white transition-opacity hover:opacity-90"
              >
                Confirm Vanilla Reset
              </button>
            </div>
          </div>
        {/if}
      </section>
    </div>
  </div>

  <!-- Live Log Viewer -->
  <section aria-label="Launcher log viewer" class="surface-card overflow-hidden">
    <div
      class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-control)] bg-[var(--bg-panel)] px-4 py-2"
    >
      <div
        role="tablist"
        aria-label="Select log file"
        class="inline-flex flex-wrap items-center gap-1 rounded-[6px] border border-[var(--border-control)] bg-[var(--bg-base)]/60 p-0.5"
      >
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
            class="mono whitespace-nowrap rounded-[4px] px-2.5 py-1 text-[11px] transition-[background-color,color,box-shadow] duration-150 {selected
              ? 'bg-[var(--bg-card)] font-semibold text-[var(--fg-primary)] shadow-[var(--shadow-control)]'
              : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
          >
            {file.label}
          </button>
        {/each}
      </div>

      <div class="flex items-center gap-2">
        <span class="tabular text-[11px] text-[var(--fg-tertiary)]">
          {logLineCount}
          {logLineCount === 1 ? "line" : "lines"}
        </span>

        <button
          type="button"
          aria-pressed={wrapLines}
          onclick={() => (wrapLines = !wrapLines)}
          title="Toggle word wrap"
          class="fluent-btn px-2.5 py-1 text-[12px] font-medium {wrapLines
            ? 'border-[var(--accent)] text-[var(--accent)]'
            : ''}"
        >
          <WrapText size={12} />
          Wrap
        </button>

        <button
          type="button"
          onclick={copyCurrentLogs}
          class="fluent-btn px-2.5 py-1 text-[12px] font-medium"
        >
          {#if copiedLogs}
            <Check size={12} class="text-[var(--status-nominal)]" />
            Copied
          {:else}
            <Copy size={12} />
            Copy
          {/if}
        </button>
      </div>
    </div>

    <pre
      class="mono max-h-64 overflow-auto bg-[var(--bg-base)] p-4 text-[12px] leading-relaxed text-[var(--fg-secondary)] {wrapLines
        ? 'whitespace-pre-wrap break-all'
        : 'whitespace-pre'}">{launcher.logContent || "No log entries recorded yet."}</pre>
  </section>
</div>
