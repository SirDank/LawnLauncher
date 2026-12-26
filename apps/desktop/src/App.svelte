<script lang="ts">
  import {
    Activity,
    AlertTriangle,
    CheckCircle2,
    Coffee,
    ExternalLink,
    Info,
    Layers,
    Play,
    Settings,
    X
  } from "@lucide/svelte";
  import DiagnosticsView from "./components/DiagnosticsView.svelte";
  import FirstRunBanner from "./components/FirstRunBanner.svelte";
  import GuardrailModal from "./components/GuardrailModal.svelte";
  import ModActionModals from "./components/ModActionModals.svelte";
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

  const pageTitle = $derived.by(() => {
    switch (launcher.activeTab) {
      case "play":
        return "Play";
      case "mods":
        return "Mods";
      case "diagnostics":
        return "Diagnostics";
      case "settings":
        return "Settings";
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
        launcher.handleAssetProgress(ev);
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
      if (
        (e.ctrlKey || e.metaKey) &&
        (e.key.toLowerCase() === "r" || e.key.toLowerCase() === "p")
      ) {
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

<div
  class="flex h-full min-h-screen w-full overflow-hidden bg-[var(--bg-base)] text-[var(--fg-primary)]"
>
  <aside
    class="flex w-[224px] shrink-0 flex-col justify-between border-r border-[var(--border-control)] bg-[var(--bg-panel)] md:w-[236px]"
  >
    <div>
      <!-- Brand Header -->
      <div class="flex items-center gap-3 px-4 py-4">
        <img
          src="/logo.svg"
          alt=""
          width="28"
          height="28"
          aria-hidden="true"
          class="h-7 w-7 shrink-0 rounded-[6px]"
        />
        <div class="min-w-0">
          <div
            class="truncate text-[15px] font-semibold leading-tight tracking-[-0.01em] text-[var(--fg-primary)]"
          >
            LawnLauncher
          </div>
          <div class="truncate text-[11px] text-[var(--fg-tertiary)]">Garden Warfare 1</div>
        </div>
      </div>

      <!-- Primary Navigation -->
      <nav aria-label="Main navigation" class="space-y-1 px-2.5 pt-1">
        {#each NAV_ITEMS as item (item.id)}
          {@const active = launcher.activeTab === item.id}
          <button
            type="button"
            aria-current={active ? "page" : undefined}
            onclick={() => (launcher.activeTab = item.id)}
            class="relative flex w-full items-center gap-3 rounded-[6px] px-3 py-2 text-[13px] font-medium transition-[background-color,color] duration-150 {active
              ? 'bg-[var(--bg-card)] text-[var(--fg-primary)] shadow-[var(--shadow-control)]'
              : 'text-[var(--fg-secondary)] hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]'}"
          >
            {#if active}
              <span
                aria-hidden="true"
                class="absolute left-0 top-2 bottom-2 w-[3px] rounded-r-full bg-[var(--accent)]"
              ></span>
            {/if}
            {#if item.id === "play"}
              <Play size={15} class={active ? "text-[var(--accent)]" : "opacity-80"} />
            {:else if item.id === "mods"}
              <Layers size={15} class={active ? "text-[var(--accent)]" : "opacity-80"} />
            {:else if item.id === "diagnostics"}
              <Activity size={15} class={active ? "text-[var(--accent)]" : "opacity-80"} />
            {:else}
              <Settings size={15} class={active ? "text-[var(--accent)]" : "opacity-80"} />
            {/if}
            <span class="whitespace-nowrap">{item.label}</span>
            {#if item.id === "mods" && launcher.enabledModsInActiveProfile.length > 0}
              <span class="tabular ml-auto text-[11px] text-[var(--fg-tertiary)]">
                {launcher.enabledModsInActiveProfile.length}
              </span>
            {:else if item.id === "settings" && launcher.updateCheck?.update_available}
              <span
                class="ml-auto rounded-full bg-[var(--accent)] px-1.5 py-0.5 text-[10px] font-semibold leading-none text-[var(--accent-fg)]"
              >
                Update
              </span>
            {/if}
          </button>
        {/each}
      </nav>
    </div>

    <!-- Quiet Footer Links & Portable Metadata -->
    <div class="border-t border-[var(--border-control)] px-2.5 py-3">
      <div class="space-y-0.5">
        <button
          type="button"
          onclick={() =>
            launcher.openExternalLink("https://dankware.alwaysdata.net/discord", "Discord")}
          title="https://dankware.alwaysdata.net/discord"
          class="group flex w-full items-center gap-2.5 rounded-[6px] px-2.5 py-1.5 text-[12px] font-medium text-[var(--fg-secondary)] transition-[background-color,color] duration-150 hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]"
        >
          <svg
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="currentColor"
            aria-hidden="true"
            class="shrink-0 text-[#5865F2] opacity-90 group-hover:opacity-100"
          >
            <path
              d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994.021-.041.001-.09-.041-.106a13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028ZM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418Zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418Z"
            />
          </svg>
          <span class="whitespace-nowrap">Discord</span>
          <ExternalLink
            size={11}
            class="ml-auto shrink-0 text-[var(--fg-tertiary)] opacity-0 transition-opacity duration-150 group-hover:opacity-100"
          />
        </button>
        <button
          type="button"
          onclick={() =>
            launcher.openExternalLink("https://buymeacoffee.com/sirdankk", "Buy Me a Coffee")}
          title="https://buymeacoffee.com/sirdankk"
          class="group flex w-full items-center gap-2.5 rounded-[6px] px-2.5 py-1.5 text-[12px] font-medium text-[var(--fg-secondary)] transition-[background-color,color] duration-150 hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]"
        >
          <Coffee size={14} class="shrink-0 text-[var(--status-warning)] opacity-90" />
          <span class="whitespace-nowrap">Buy Me a Coffee</span>
          <ExternalLink
            size={11}
            class="ml-auto shrink-0 text-[var(--fg-tertiary)] opacity-0 transition-opacity duration-150 group-hover:opacity-100"
          />
        </button>
      </div>

      <div
        class="mt-2.5 flex items-center justify-between border-t border-[var(--border-control)] px-2.5 pt-2.5 text-[11px] text-[var(--fg-tertiary)]"
      >
        <span class="mono">v{launcher.bootstrap?.app_version ?? "1.0.3"}</span>
        <span>Portable · GPL-3.0</span>
      </div>
    </div>
  </aside>

  <!-- Main Workspace Area -->
  <div class="flex min-w-0 flex-1 flex-col overflow-hidden">
    <!-- Clean Single-Row Page Header -->
    <header
      class="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-[var(--border-control)] px-6"
    >
      <h1
        class="truncate text-[20px] font-semibold leading-none tracking-[-0.015em] text-[var(--fg-primary)]"
      >
        {pageTitle}
      </h1>

      {#if launcher.bootstrap && !launcher.bootstrap.discovery.exe_valid}
        <button
          type="button"
          onclick={() => (launcher.activeTab = "settings")}
          class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap text-[12px] font-medium text-[var(--status-warning)] underline-offset-2 hover:underline"
        >
          <AlertTriangle size={13} />
          Set GW1 game folder
        </button>
      {/if}
    </header>

    <!-- Scrollable Content Canvas -->
    <main class="scroll-stable flex-1 overflow-y-auto px-6 py-6">
      <div class="mx-auto max-w-[1120px]">
        {#if launcher.bootstrap?.in_protected_program_files}
          <section
            aria-label="Protected directory warning"
            class="surface-card mb-5 flex items-start gap-3 border-[var(--status-warning)]/60 px-4 py-3 text-[13px]"
          >
            <AlertTriangle size={16} class="mt-0.5 shrink-0 text-[var(--status-warning)]" />
            <div class="leading-relaxed">
              <span class="font-semibold text-[var(--fg-primary)]">
                Move LawnLauncher out of Program Files
              </span>
              <span class="ml-1.5 text-[var(--fg-secondary)]">
                Folders under <code class="mono text-[12px]">%ProgramFiles%</code> need admin rights
                to write <code class="mono text-[12px]">data/</code> and
                <code class="mono text-[12px]">mods/</code>. Move it to a writable path such as
                <code class="mono text-[12px]">C:\Games\LawnLauncher\</code>.
              </span>
            </div>
          </section>
        {/if}

        <FirstRunBanner />

        {#if launcher.loading}
          <div class="surface-card p-8 text-center text-[13px] text-[var(--fg-secondary)]">
            Checking portable workspace and GW1 install…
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
<ModActionModals />

<!-- Bottom-Right Toast Notification -->
{#if launcher.toast}
  <div
    role="status"
    aria-live="polite"
    class="fixed right-5 bottom-5 z-50 flex max-w-[420px] items-center gap-2.5 rounded-[8px] border border-[var(--border-strong)] bg-[var(--bg-elevated)] px-4 py-3 text-[13px] text-[var(--fg-primary)]"
    style="box-shadow: var(--shadow-dialog)"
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
      class="ml-1 shrink-0 rounded-[4px] p-1 text-[var(--fg-secondary)] transition-colors hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]"
    >
      <X size={14} />
    </button>
  </div>
{/if}
