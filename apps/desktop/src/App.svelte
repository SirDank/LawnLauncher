<script lang="ts">
  import {
    FolderOpen,
    Play,
    Settings,
    X
  } from "lucide-svelte";
  import DiagnosticsView from "./components/DiagnosticsView.svelte";
  import FirstRunBanner from "./components/FirstRunBanner.svelte";
  import GuardrailModal from "./components/GuardrailModal.svelte";
  import ModsView from "./components/ModsView.svelte";
  import PlayView from "./components/PlayView.svelte";
  import SettingsView from "./components/SettingsView.svelte";
  import { subscribeTauriEvents } from "./lib/ipc";
  import { launcher } from "./lib/state.svelte";
  import type { NavTab } from "./lib/types";

  const NAV_ITEMS: { id: NavTab; label: string }[] = [
    { id: "play", label: "Play" },
    { id: "mods", label: "Mods" },
    { id: "diagnostics", label: "Diagnostics" },
    { id: "settings", label: "Settings" }
  ];

  const pageMeta = $derived.by(() => {
    switch (launcher.activeTab) {
      case "play":
        return {
          title: "Play",
          subtitle: "Choose a launch mode and start Plants vs. Zombies: Garden Warfare 1."
        };
      case "mods":
        return {
          title: "Mods",
          subtitle: "Enable, auto-sort, and import Frosty mods for each launch mode preset."
        };
      case "diagnostics":
        return {
          title: "Diagnostics",
          subtitle: "Inspect portable isolation, bundled tools, logs, LKG rollback, and vanilla reset."
        };
      case "settings":
        return {
          title: "Settings",
          subtitle: "Configure GW1 installation path, Fluent 2 theme, and portable updates."
        };
    }
  });

  $effect(() => {
    launcher.init();

    let disposed = false;
    let cleanupEvents: (() => void) | null = null;
    subscribeTauriEvents({
      onFrostyProgress: (ev) => {
        launcher.frostyProgress = ev;
      },
      onAssetProgress: (ev) => {
        launcher.activeDownloads = { ...launcher.activeDownloads, [ev.asset_id]: ev };
      },
      onThemeChanged: (theme) => {
        launcher.applyThemeTokens(theme);
      },
      onLaunchFinished: (outcome) => {
        launcher.handleLaunchFinishedEvent(outcome);
      }
    }).then((unlisten) => {
      if (disposed) {
        unlisten();
      } else {
        cleanupEvents = unlisten;
      }
    });

    const handleKeydown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === "r" || e.key.toLowerCase() === "p")) {
        e.preventDefault();
      }
      if (launcher.isDesktop && e.key === "F5") {
        e.preventDefault();
      }
    };

    const handleContextMenu = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) {
        return;
      }
      e.preventDefault();
    };

    window.addEventListener("keydown", handleKeydown);
    window.addEventListener("contextmenu", handleContextMenu);

    return () => {
      disposed = true;
      cleanupEvents?.();
      window.removeEventListener("keydown", handleKeydown);
      window.removeEventListener("contextmenu", handleContextMenu);
    };
  });
</script>

<div class="flex h-full min-h-screen w-full overflow-hidden bg-[var(--bg-base)] text-[var(--fg-primary)]">
  <!-- Fixed 240px Fluent 2 Navigation Sidebar -->
  <aside
    class="flex w-[220px] shrink-0 flex-col justify-between border-r border-[var(--border-control)] bg-[var(--bg-panel)] md:w-[240px]"
  >
    <div>
      <!-- Brand Header -->
      <div class="flex items-center gap-2.5 border-b border-[var(--border-control)] px-4 py-4">
        <img
          src="/logo.svg"
          alt=""
          width="28"
          height="28"
          aria-hidden="true"
          class="h-7 w-7 shrink-0 rounded-[6px]"
        />
        <div class="min-w-0">
          <div class="truncate text-[15px] font-semibold leading-tight text-[var(--fg-primary)]">
            LawnLauncher
          </div>
          <div class="truncate text-[11px] text-[var(--fg-secondary)]">
            for Garden Warfare 1
          </div>
        </div>
      </div>

      <!-- Primary Navigation -->
      <nav aria-label="Main navigation" class="space-y-1 p-2.5">
        {#each NAV_ITEMS as item (item.id)}
          {@const active = launcher.activeTab === item.id}
          <button
            type="button"
            aria-current={active ? "page" : undefined}
            onclick={() => (launcher.activeTab = item.id)}
            class="relative flex w-full items-center gap-2.5 rounded-[4px] px-3 py-2 text-[13px] font-medium {active
              ? 'bg-[var(--bg-card)] text-[var(--fg-primary)]'
              : 'text-[var(--fg-secondary)] hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]'}"
          >
            {#if active}
              <span
                aria-hidden="true"
                class="absolute left-0 top-1.5 bottom-1.5 w-[3px] rounded-r-full bg-[var(--accent)]"
              ></span>
            {/if}
            {#if item.id === "play"}
              <Play size={15} class={active ? "text-[var(--accent)]" : ""} />
            {:else if item.id === "mods"}
              <Layers size={15} class={active ? "text-[var(--accent)]" : ""} />
            {:else if item.id === "diagnostics"}
              <Activity size={15} class={active ? "text-[var(--accent)]" : ""} />
            {:else}
              <Settings size={15} class={active ? "text-[var(--accent)]" : ""} />
            {/if}
            <span>{item.label}</span>
            {#if item.id === "mods" && launcher.enabledModsInActiveProfile.length > 0}
              <span class="mono ml-auto text-[11px] text-[var(--fg-secondary)]">
                {launcher.enabledModsInActiveProfile.length}
              </span>
            {/if}
          </button>
        {/each}
      </nav>
    </div>

    <!-- Compact Portable Footer Metadata -->
    <div class="border-t border-[var(--border-control)] px-4 py-3 text-[11px] text-[var(--fg-secondary)]">
      <div class="flex items-center justify-between">
        <span class="mono">v{launcher.bootstrap?.app_version ?? "1.0.0"}</span>
        <span>GPL-3.0</span>
      </div>
      <div class="mt-0.5 truncate">
        {launcher.isDesktop ? "Tauri v2 · WebView2 Isolated" : "Preview Mode · Port 3000"}
      </div>
    </div>
  </aside>

  <!-- Main Workspace Area -->
  <div class="flex min-w-0 flex-1 flex-col overflow-hidden">
    <!-- Single-Row Top Command Header -->
    <header
      class="flex shrink-0 items-center justify-between gap-4 border-b border-[var(--border-control)] bg-[var(--bg-panel)] px-6 py-3.5"
    >
      <div class="min-w-0">
        <h1 class="truncate text-[18px] font-semibold leading-tight text-[var(--fg-primary)]">
          {pageMeta.title}
        </h1>
        <p class="mt-0.5 truncate text-[12px] text-[var(--fg-secondary)]">
          {pageMeta.subtitle}
        </p>
      </div>

      {#if launcher.bootstrap}
        <div class="flex shrink-0 items-center gap-3 text-[12px] text-[var(--fg-secondary)]">
          <span class="hidden sm:inline">
            {launcher.formatMode(launcher.activeMode)} · {launcher.activeProfile?.name ?? "Default"}
          </span>
        </div>
      {/if}
    </header>

    <!-- Scrollable Content Canvas -->
    <main class="flex-1 overflow-y-auto px-6 py-5">
      <div class="mx-auto max-w-[1080px]">
        {#if launcher.bootstrap?.in_protected_program_files}
          <section
            aria-label="Protected directory warning"
            class="mb-4 flex items-start gap-2.5 rounded-[4px] border border-[var(--status-warning)] bg-[var(--bg-card)] px-4 py-3 text-[13px]"
          >
            <AlertTriangle size={16} class="mt-0.5 shrink-0 text-[var(--status-warning)]" />
            <div>
              <span class="font-semibold text-[var(--fg-primary)]">
                Move LawnLauncher out of Program Files
              </span>
              <span class="ml-1.5 text-[var(--fg-secondary)]">
                Portable folders inside <code class="mono text-[12px]">%ProgramFiles%</code> cannot write
                <code class="mono text-[12px]">data/</code> or <code class="mono text-[12px]">mods/</code>
                without elevation. Extract to a writable folder such as
                <code class="mono text-[12px]">C:\Games\LawnLauncher\</code>.
              </span>
            </div>
          </section>
        {/if}

        <FirstRunBanner />

        {#if launcher.loading}
          <div
            class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-8 text-center text-[13px] text-[var(--fg-secondary)]"
          >
            Initializing portable workspace and verifying GW1 installation...
          </div>
        {:else if launcher.activeTab === "play"}
          <PlayView />
        {:else if launcher.activeTab === "mods"}
          <ModsView />
        {:else if launcher.activeTab === "diagnostics"}
          <DiagnosticsView />
        {:else}
          <SettingsView />
        {/if}
      </div>
    </main>
  </div>
</div>

<GuardrailModal />

<!-- Bottom-Right Toast Notification -->
{#if launcher.toast}
  <div
    role="status"
    aria-live="polite"
    class="fixed right-5 bottom-5 z-50 flex max-w-[420px] items-center gap-2.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] px-4 py-2.5 text-[13px] text-[var(--fg-primary)] shadow-lg"
  >
    {#if launcher.toast.kind === "success"}
      <CheckCircle2 size={15} class="shrink-0 text-[var(--status-nominal)]" />
    {:else if launcher.toast.kind === "warning"}
      <AlertTriangle size={15} class="shrink-0 text-[var(--status-warning)]" />
    {:else if launcher.toast.kind === "error"}
      <AlertTriangle size={15} class="shrink-0 text-[var(--status-critical)]" />
    {:else}
      <Info size={15} class="shrink-0 text-[var(--accent)]" />
    {/if}
    <span class="leading-snug">{launcher.toast.message}</span>
    <button
      type="button"
      onclick={() => (launcher.toast = null)}
      aria-label="Dismiss notification"
      class="ml-1 shrink-0 rounded-[4px] p-0.5 text-[var(--fg-secondary)] hover:bg-[var(--hover-subtle)]"
    >
      <X size={14} />
    </button>
  </div>
{/if}
