<script lang="ts">
  import {
    AlertTriangle,
    ArrowDown,
    ArrowUp,
    ArrowUpDown,
    CheckCircle2,
    Copy,
    Download,
    ExternalLink,
    FolderSearch,
    Pencil,
    Plus,
    RefreshCw,
    RotateCcw,
    Search,
    Trash2,
    Upload,
    X
  } from "@lucide/svelte";
  import { handleRovingKeydown } from "../lib/a11y";
  import { subscribeDragDrop } from "../lib/ipc";
  import {
    computeModFilterCounts,
    filterAndSortMods,
    formatCategoryLabel,
    getExternalSourceLabel,
    isBuiltinProfileId,
    isExternalHeavyMod,
    resolveConflictNames,
    type ModFilterTab
  } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";
  import { formatBytes } from "../lib/types";
  import ToggleSwitch from "./ToggleSwitch.svelte";

  let searchQuery = $state("");
  let filterTab = $state<ModFilterTab>("all");
  let fileInputEl = $state<HTMLInputElement | null>(null);
  let searchInputEl = $state<HTMLInputElement | null>(null);
  let dragHover = $state(false);

  const filterCounts = $derived(
    launcher.bootstrap
      ? computeModFilterCounts(launcher.bootstrap.mods, launcher.editingProfile)
      : { all: 0, enabled: 0, core: 0, heavy: 0, local: 0 }
  );

  const visibleFilterTabs = $derived(
    (
      [
        { id: "all", label: "All" },
        { id: "enabled", label: "Enabled" },
        { id: "core", label: "Curated" },
        { id: "heavy", label: "External" },
        { id: "local", label: "Local" }
      ] as { id: ModFilterTab; label: string }[]
    ).filter((tab) => tab.id !== "heavy" || filterCounts.heavy > 0)
  );

  const rows = $derived(
    launcher.bootstrap
      ? filterAndSortMods(launcher.bootstrap.mods, launcher.editingProfile, filterTab, searchQuery)
      : []
  );

  const editingEnabledCount = $derived(
    launcher.editingProfile ? launcher.editingProfile.mods.filter((m) => m.enabled).length : 0
  );

  const hasActiveFilter = $derived(filterTab !== "all" || searchQuery.trim().length > 0);
  const effectiveEditingProfileId = $derived(
    launcher.editingProfile?.id ?? launcher.activeProfileId
  );
  const editingIsBuiltin = $derived(
    launcher.editingProfile ? isBuiltinProfileId(launcher.editingProfile.id) : true
  );
  const usePresetSelect = $derived((launcher.bootstrap?.profiles.length ?? 0) > 3);

  $effect(() => {
    let disposed = false;
    let cleanup: (() => void) | null = null;
    subscribeDragDrop({
      onHover: (hovering) => {
        dragHover = hovering;
      },
      onDrop: (paths) => {
        dragHover = false;
        launcher.importLocalModPaths(paths);
      }
    }).then((unlisten) => {
      if (disposed) {
        unlisten();
      } else {
        cleanup = unlisten;
      }
    });

    const handleSearchShortcut = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchInputEl?.focus();
        searchInputEl?.select();
        return;
      }
      if (e.key === "/" && !e.ctrlKey && !e.metaKey && !e.altKey) {
        const tag = (e.target as HTMLElement | null)?.tagName;
        if (tag !== "INPUT" && tag !== "TEXTAREA" && tag !== "SELECT") {
          e.preventDefault();
          searchInputEl?.focus();
        }
      }
    };

    window.addEventListener("keydown", handleSearchShortcut);

    return () => {
      disposed = true;
      cleanup?.();
      window.removeEventListener("keydown", handleSearchShortcut);
    };
  });

  function triggerImport() {
    if (launcher.isDesktop) {
      launcher.importLocalMod();
    } else {
      fileInputEl?.click();
    }
  }

  function resetFilters() {
    searchQuery = "";
    filterTab = "all";
  }

  function handleBrowserFilePick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) {
      launcher.importLocalMod(file);
    }
    input.value = "";
  }

  function handleHtmlDragOver(e: DragEvent) {
    if (launcher.isDesktop) return;
    e.preventDefault();
    dragHover = true;
  }

  function handleHtmlDragLeave(e: DragEvent) {
    if (launcher.isDesktop) return;
    if (e.currentTarget === e.target) {
      dragHover = false;
    }
  }

  async function handleHtmlDrop(e: DragEvent) {
    if (launcher.isDesktop) return;
    e.preventDefault();
    dragHover = false;
    const files = Array.from(e.dataTransfer?.files ?? []);
    for (const file of files) {
      await launcher.importLocalMod(file);
    }
  }
</script>

{#if launcher.bootstrap}
  <div
    class="relative space-y-4"
    ondragover={handleHtmlDragOver}
    ondragleave={handleHtmlDragLeave}
    ondrop={handleHtmlDrop}
    role="region"
    aria-label="Mods library workspace"
  >
    <!-- Hidden file input strictly for browser preview import fallback -->
    <input
      bind:this={fileInputEl}
      type="file"
      accept=".fbmod,.zip,.rar,.7z"
      onchange={handleBrowserFilePick}
      class="hidden"
      aria-hidden="true"
      tabindex="-1"
    />

    {#if dragHover}
      <div
        class="pointer-events-none fixed inset-0 z-40 flex items-center justify-center bg-black/55 p-6"
      >
        <div
          class="flex max-w-[440px] flex-col items-center rounded-[8px] border-2 border-dashed border-[var(--accent)] bg-[var(--bg-elevated)] px-8 py-7 text-center"
          style="box-shadow: var(--shadow-dialog)"
        >
          <Upload size={24} class="text-[var(--accent)]" />
          <div class="mt-3 text-[15px] font-semibold text-[var(--fg-primary)]">
            Drop GW1 mod archive to import
          </div>
          <p class="mt-1 text-[12px] text-[var(--fg-secondary)]">
            Supports <code class="mono">.fbmod</code>, <code class="mono">.zip</code>,
            <code class="mono">.rar</code>, and <code class="mono">.7z</code>. Curated downloads
            match their card automatically.
          </p>
        </div>
      </div>
    {/if}

    <!-- Top Command Row: Preset Switcher + Actions -->
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-2">
        <span class="text-[12px] font-medium text-[var(--fg-secondary)]">Preset</span>
        {#if usePresetSelect}
          <select
            aria-label="Editing launch preset"
            value={effectiveEditingProfileId}
            onchange={(e) => launcher.selectEditingProfile(e.currentTarget.value)}
            class="fluent-select min-w-[160px] px-2.5 py-1.5 text-[12px] font-medium"
          >
            {#each launcher.bootstrap.profiles as profile (profile.id)}
              <option value={profile.id}>
                {profile.name} ({profile.mods.filter((m) => m.enabled).length})
              </option>
            {/each}
          </select>
        {:else}
          <div
            role="radiogroup"
            aria-label="Editing launch preset"
            class="inline-flex rounded-[8px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-1"
          >
            {#each launcher.bootstrap.profiles as profile, idx (profile.id)}
              {@const selected = effectiveEditingProfileId === profile.id}
              {@const count = profile.mods.filter((m) => m.enabled).length}
              <button
                type="button"
                role="radio"
                aria-checked={selected}
                tabindex={selected ? 0 : -1}
                onclick={() => launcher.selectEditingProfile(profile.id)}
                onkeydown={(e) =>
                  launcher.bootstrap &&
                  handleRovingKeydown(e, idx, launcher.bootstrap.profiles, (next) =>
                    launcher.selectEditingProfile(next.id)
                  )}
                class="inline-flex items-center gap-2 whitespace-nowrap rounded-[6px] px-3 py-1.5 text-[12px] font-medium transition-[background-color,color,box-shadow] duration-150 {selected
                  ? 'bg-[var(--bg-card)] font-semibold text-[var(--fg-primary)] shadow-[var(--shadow-control)]'
                  : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
              >
                <span>{profile.name}</span>
                <span class="tabular text-[11px] text-[var(--fg-tertiary)]">{count}</span>
              </button>
            {/each}
          </div>
        {/if}

        <div class="flex items-center gap-1">
          <button
            type="button"
            onclick={() => launcher.openCreatePreset()}
            title="New custom preset"
            aria-label="New custom preset"
            class="fluent-btn p-1.5"
          >
            <Plus size={13} />
          </button>
          {#if launcher.editingProfile}
            <button
              type="button"
              onclick={() =>
                launcher.editingProfile && launcher.openDuplicatePreset(launcher.editingProfile)}
              title="Duplicate current preset"
              aria-label="Duplicate {launcher.editingProfile.name}"
              class="fluent-btn p-1.5"
            >
              <Copy size={13} />
            </button>
            {#if !editingIsBuiltin}
              <button
                type="button"
                onclick={() =>
                  launcher.editingProfile && launcher.openRenamePreset(launcher.editingProfile)}
                title="Rename custom preset"
                aria-label="Rename {launcher.editingProfile.name}"
                class="fluent-btn p-1.5"
              >
                <Pencil size={13} />
              </button>
              <button
                type="button"
                onclick={() =>
                  launcher.editingProfile && launcher.openDeletePreset(launcher.editingProfile)}
                title="Delete custom preset"
                aria-label="Delete {launcher.editingProfile.name}"
                class="fluent-btn p-1.5 hover:text-[var(--status-critical)]"
              >
                <Trash2 size={13} />
              </button>
            {/if}
          {/if}
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          disabled={launcher.syncingMods || launcher.coreFetchBanner.running}
          onclick={() => launcher.syncCoreMods()}
          title="Check mod-assets for missing or outdated curated mods (SHA-256 delta sync)"
          class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
        >
          <RefreshCw size={13} class={launcher.syncingMods ? "animate-spin" : ""} />
          {#if launcher.syncingMods}
            Syncing…
          {:else if launcher.pendingModSyncs.total > 0}
            Sync Mods ({launcher.pendingModSyncs.total})
          {:else}
            Sync Mods
          {/if}
        </button>

        {#if editingIsBuiltin}
          <button
            type="button"
            disabled={!launcher.editingProfile || launcher.resettingDefaults}
            onclick={() => launcher.resetEditingProfileToDefaults()}
            title="Restore default mod selection and load order for this preset"
            class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
          >
            <RotateCcw size={13} />
            {launcher.resettingDefaults ? "Resetting…" : "Reset Defaults"}
          </button>
        {/if}

        <button
          type="button"
          disabled={!launcher.editingProfile || editingEnabledCount < 2}
          onclick={() => launcher.autoSortMods()}
          title="Sort load order automatically (QoL → Gameplay → Local → Visuals / Audio → Utility → Diagnostics)"
          class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
        >
          <ArrowUpDown size={13} />
          Auto-Sort
        </button>

        <button
          type="button"
          disabled={launcher.scanningDownloads}
          onclick={() => launcher.scanDownloads()}
          class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
        >
          <FolderSearch size={13} />
          {launcher.scanningDownloads ? "Scanning…" : "Scan Downloads"}
        </button>

        <button
          type="button"
          onclick={triggerImport}
          class="fluent-btn-primary px-3.5 py-1.5 text-[12px]"
        >
          <Upload size={13} />
          Import Mod
        </button>
      </div>
    </div>

    <!-- Unified Mod Library Table -->
    <section aria-label="Curated and local GW1 mods" class="surface-card overflow-hidden">
      <!-- Integrated Filter Tabs & Search Header -->
      <div
        class="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-control)] bg-[var(--bg-panel)] px-4 py-2.5"
      >
        <div
          role="tablist"
          aria-label="Filter mods by tier"
          class="inline-flex flex-wrap gap-1 rounded-[6px] border border-[var(--border-control)] bg-[var(--bg-base)]/60 p-0.5"
        >
          {#each visibleFilterTabs as tab, idx (tab.id)}
            {@const active = filterTab === tab.id}
            <button
              type="button"
              role="tab"
              aria-selected={active}
              tabindex={active ? 0 : -1}
              onclick={() => (filterTab = tab.id)}
              onkeydown={(e) =>
                handleRovingKeydown(e, idx, visibleFilterTabs, (next) => (filterTab = next.id))}
              class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-[4px] px-2.5 py-1 text-[12px] font-medium transition-[background-color,color,box-shadow] duration-150 {active
                ? 'bg-[var(--bg-card)] font-semibold text-[var(--fg-primary)] shadow-[var(--shadow-control)]'
                : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
            >
              <span>{tab.label}</span>
              <span class="tabular text-[11px] text-[var(--fg-tertiary)]">
                {filterCounts[tab.id]}
              </span>
            </button>
          {/each}
        </div>

        <div class="relative min-w-[220px] max-w-[300px] flex-1">
          <Search
            size={14}
            class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--fg-tertiary)]"
          />
          <label for="mod-search-input" class="sr-only">Filter mods</label>
          <input
            bind:this={searchInputEl}
            id="mod-search-input"
            type="text"
            autocomplete="off"
            bind:value={searchQuery}
            placeholder="Filter mods…"
            class="fluent-input w-full py-1.5 pl-8 pr-8 text-[12px]"
          />
          {#if searchQuery.length > 0}
            <button
              type="button"
              onclick={() => (searchQuery = "")}
              aria-label="Clear filter"
              class="absolute right-2 top-1/2 -translate-y-1/2 rounded-[4px] p-0.5 text-[var(--fg-secondary)] hover:bg-[var(--hover-subtle)] hover:text-[var(--fg-primary)]"
            >
              <X size={13} />
            </button>
          {:else}
            <kbd
              aria-hidden="true"
              class="fluent-kbd pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 opacity-65"
            >
              /
            </kbd>
          {/if}
        </div>
      </div>

      {#if rows.length === 0}
        <div class="flex flex-col items-center justify-center px-6 py-12 text-center">
          <p class="text-[13px] font-medium text-[var(--fg-primary)]">
            {filterTab === "local" && searchQuery.trim().length === 0
              ? "No local mods imported yet"
              : "No mods match your current filter"}
          </p>
          <p class="mt-1 text-[12px] text-[var(--fg-secondary)]">
            {filterTab === "local" && searchQuery.trim().length === 0
              ? "Drop a .fbmod, .zip, .rar, or .7z archive anywhere here, or import a file."
              : "Clear the search query or reset filters to view all available mods."}
          </p>
          <div class="mt-4 flex items-center gap-2">
            {#if hasActiveFilter}
              <button
                type="button"
                onclick={resetFilters}
                class="fluent-btn px-3 py-1.5 text-[12px] font-medium"
              >
                Reset filters
              </button>
            {/if}
            {#if filterTab === "local"}
              <button
                type="button"
                onclick={triggerImport}
                class="fluent-btn-primary px-3 py-1.5 text-[12px]"
              >
                <Upload size={13} />
                Import Mod
              </button>
            {/if}
          </div>
        </div>
      {:else}
        <ul class="divide-y divide-[var(--border-control)]">
          {#each rows as row (row.mod.id)}
            {@const dl = launcher.activeDownloads[row.mod.id]}
            {@const dlPct =
              dl && dl.total_bytes > 0
                ? Math.round((dl.bytes_downloaded / dl.total_bytes) * 100)
                : 0}
            {@const externalHeavy = isExternalHeavyMod(row.mod)}
            {@const sourceLabel = getExternalSourceLabel(row.mod.external_url)}
            {@const conflictNames = resolveConflictNames(
              row.mod.guardrails.conflicts_with,
              launcher.bootstrap.mods
            )}
            {@const canToggle =
              row.enabled ||
              row.mod.installed ||
              row.mod.download_policy === "auto_on_setup" ||
              row.mod.download_policy === "on_enable"}
            {@const canDirectFetch =
              row.mod.download_policy === "auto_on_setup" ||
              row.mod.download_policy === "on_enable" ||
              row.mod.download_policy === "manual"}
            <li
              class="px-4 py-3 transition-colors duration-150 {row.enabled
                ? 'bg-[var(--bg-accent-subtle)]/35 hover:bg-[var(--bg-accent-subtle)]/65'
                : 'hover:bg-[var(--hover-subtle)]'}"
            >
              <div class="flex items-start justify-between gap-4">
                <!-- Left: Toggle + Fixed Load-Order Column + Details -->
                <div class="flex min-w-0 flex-1 items-start gap-3">
                  <ToggleSwitch
                    checked={row.enabled}
                    label="Toggle {row.mod.name}"
                    disabled={Boolean(dl)}
                    interactive={canToggle}
                    className="mt-0.5"
                    title={canToggle
                      ? row.enabled
                        ? "Disable mod"
                        : row.mod.installed
                          ? "Enable mod"
                          : "Download from mod-assets and enable mod"
                      : canDirectFetch
                        ? "Download this mod first using the Download button"
                        : `Get on ${sourceLabel} first, then drop or scan to enable`}
                    ontoggle={() => launcher.toggleMod(row.mod, !row.enabled)}
                  />

                  <span
                    class="mono mt-0.5 w-6 shrink-0 text-right text-[12px] {row.enabled
                      ? 'font-semibold text-[var(--accent)]'
                      : 'text-[var(--fg-tertiary)]/55'}"
                  >
                    {row.enabled ? `#${row.enabledIndex + 1}` : "—"}
                  </span>

                  <div class="min-w-0 flex-1">
                    <div class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                      <span class="text-[13px] font-semibold text-[var(--fg-primary)]">
                        {row.mod.name}
                      </span>
                      <span class="tabular text-[12px] text-[var(--fg-tertiary)]">
                        v{row.mod.version} · {formatBytes(row.mod.size_bytes)} ·
                        {formatCategoryLabel(row.mod.category)}
                      </span>
                    </div>

                    <p class="mt-0.5 text-[12px] leading-relaxed text-[var(--fg-secondary)]">
                      {row.mod.description}
                    </p>

                    {#if (row.mod.installed && row.mod.local_import) || !row.mod.installed || row.mod.update_available || row.mod.opt_in_mutator || row.mod.guardrails.warn_in_modes.includes("official_ea") || conflictNames.length > 0}
                      <div class="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px]">
                        {#if row.mod.installed && row.mod.local_import}
                          <span class="inline-flex items-center gap-1 text-[var(--status-nominal)]">
                            <CheckCircle2 size={11} />
                            Local import
                          </span>
                        {:else if row.mod.installed && row.mod.update_available}
                          <span class="inline-flex items-center gap-1 text-[var(--accent)]">
                            <RefreshCw size={11} />
                            Update available (SHA-256 changed)
                          </span>
                        {:else if !row.mod.installed && !externalHeavy && row.mod.download_policy === "bundled"}
                          <span class="inline-flex items-center gap-1 text-[var(--fg-secondary)]">
                            <Download size={11} />
                            Not installed · Drop or import to add
                          </span>
                        {:else if !row.mod.installed && !externalHeavy}
                          <span class="inline-flex items-center gap-1 text-[var(--accent)]">
                            <Download size={11} />
                            {row.mod.download_policy === "manual"
                              ? "Not downloaded · Click Download to install"
                              : "Not downloaded · Syncs from mod-assets"}
                          </span>
                        {/if}

                        {#if row.mod.opt_in_mutator}
                          <span class="inline-flex items-center gap-1 text-[var(--status-warning)]">
                            <AlertTriangle size={11} />
                            Opt-in utility
                          </span>
                        {/if}

                        {#if row.mod.guardrails.warn_in_modes.includes("official_ea")}
                          <span class="inline-flex items-center gap-1 text-[var(--status-warning)]">
                            <AlertTriangle size={11} />
                            Offline / Private only
                          </span>
                        {/if}

                        {#if conflictNames.length > 0}
                          <span class="text-[var(--fg-tertiary)]">
                            Conflicts with: {conflictNames.join(", ")}
                          </span>
                        {/if}
                      </div>
                    {/if}
                  </div>
                </div>

                <!-- Right: Direct Sync, External Link, or Reorder Controls -->
                <div class="flex shrink-0 items-center gap-1.5 pt-0.5">
                  {#if canDirectFetch && (!row.mod.installed || row.mod.update_available)}
                    <button
                      type="button"
                      disabled={Boolean(dl) || launcher.coreFetchBanner.running}
                      onclick={() => launcher.downloadOrUpdateMod(row.mod)}
                      class="fluent-btn px-2.5 py-1 text-[12px] font-medium"
                    >
                      <Download size={12} class="text-[var(--accent)]" />
                      {row.mod.installed ? "Update" : "Download"}
                    </button>
                  {:else if !row.mod.installed && row.mod.external_url}
                    <a
                      href={row.mod.external_url}
                      target="_blank"
                      rel="noopener noreferrer"
                      onclick={(e) => {
                        if (launcher.isDesktop) {
                          e.preventDefault();
                        }
                        launcher.openExternalModPage(row.mod);
                      }}
                      class="fluent-btn px-2.5 py-1 text-[12px] font-medium"
                    >
                      <ExternalLink size={12} class="text-[var(--accent)]" />
                      Get on {sourceLabel}
                    </a>
                  {/if}

                  {#if row.enabled}
                    <button
                      type="button"
                      disabled={row.enabledIndex <= 0}
                      onclick={() => launcher.moveModOrder(row.mod.id, -1)}
                      aria-label="Move {row.mod.name} up"
                      class="fluent-btn p-1.5"
                    >
                      <ArrowUp size={13} />
                    </button>
                    <button
                      type="button"
                      disabled={row.enabledIndex >= row.totalEnabled - 1}
                      onclick={() => launcher.moveModOrder(row.mod.id, 1)}
                      aria-label="Move {row.mod.name} down"
                      class="fluent-btn p-1.5"
                    >
                      <ArrowDown size={13} />
                    </button>
                  {/if}

                  {#if row.mod.installed || row.mod.local_import}
                    <button
                      type="button"
                      disabled={Boolean(dl)}
                      onclick={() => launcher.requestUninstallMod(row.mod)}
                      title={row.mod.local_import
                        ? "Delete local mod file and remove entry"
                        : "Uninstall mod file (keeps catalog card)"}
                      aria-label={row.mod.local_import
                        ? `Remove ${row.mod.name}`
                        : `Uninstall ${row.mod.name}`}
                      class="rounded-[6px] p-1.5 text-[var(--fg-tertiary)] transition-colors hover:bg-[var(--hover-subtle)] hover:text-[var(--status-critical)] disabled:opacity-40"
                    >
                      <Trash2 size={13} />
                    </button>
                  {/if}
                </div>
              </div>

              {#if dl}
                <div class="mt-2.5 pl-16">
                  <div
                    class="flex items-center justify-between text-[11px] text-[var(--fg-secondary)]"
                  >
                    <span>
                      Downloading {dl.filename} ({formatBytes(dl.bytes_downloaded)} /
                      {formatBytes(dl.total_bytes)})
                    </span>
                    <span class="mono">{dlPct}%</span>
                  </div>
                  <div
                    role="progressbar"
                    aria-label="Downloading {dl.filename}"
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-valuenow={dlPct}
                    class="mt-1 h-1 w-full overflow-hidden rounded-full bg-[var(--border-control)]"
                  >
                    <div
                      class="h-full bg-[var(--accent)] transition-[width] duration-150"
                      style="width: {dlPct}%"
                    ></div>
                  </div>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}

      <div
        class="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-control)] bg-[var(--bg-panel)] px-4 py-2 text-[11px] text-[var(--fg-tertiary)]"
      >
        <span class="tabular">
          Showing {rows.length} of {launcher.bootstrap.mods.length} mods · {editingEnabledCount} enabled
          in {launcher.editingProfile?.name ?? "preset"}
        </span>
        <span>Drop .fbmod, .zip, .rar, or .7z files anywhere to import</span>
      </div>
    </section>
  </div>
{/if}
