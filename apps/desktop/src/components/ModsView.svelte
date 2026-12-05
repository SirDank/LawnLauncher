<script lang="ts">
  import {
    AlertTriangle,
    ArrowDown,
    ArrowUp,
    CheckCircle2,
    Download,
    ExternalLink,
    FolderPlus,
    FolderSearch,
    Plus,
    Search,
    Upload
  } from "lucide-svelte";
  import { subscribeDragDrop } from "../lib/ipc";
  import {
    filterAndSortMods,
    formatCategoryLabel,
    formatShortSha,
    getExternalSourceLabel,
    isExternalHeavyMod,
    type ModFilterTab
  } from "../lib/rules";
  import { launcher } from "../lib/state.svelte";
  import { formatBytes } from "../lib/types";

  let searchQuery = $state("");
  let filterTab = $state<ModFilterTab>("all");
  let creatingProfile = $state(false);
  let newProfileName = $state("");
  let newProfileDesc = $state("");
  let profileError = $state<string | null>(null);
  let fileInputEl = $state<HTMLInputElement | null>(null);
  let dragHover = $state(false);

  const FILTER_TABS: { id: ModFilterTab; label: string }[] = [
    { id: "all", label: "All" },
    { id: "enabled", label: "Enabled" },
    { id: "core", label: "Core Pack" },
    { id: "heavy", label: "Heavy (> 100 MB)" },
    { id: "local", label: "Local Imports" }
  ];

  const rows = $derived(
    launcher.bootstrap
      ? filterAndSortMods(launcher.bootstrap.mods, launcher.activeProfile, filterTab, searchQuery)
      : []
  );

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

    return () => {
      disposed = true;
      cleanup?.();
    };
  });

  async function handleCreateProfile(e: Event) {
    e.preventDefault();
    const trimmed = newProfileName.trim();
    if (!trimmed) {
      profileError = "Enter a profile name before creating.";
      return;
    }
    profileError = null;
    await launcher.addProfile(trimmed, newProfileDesc.trim());
    newProfileName = "";
    newProfileDesc = "";
    creatingProfile = false;
  }

  function triggerImport() {
    if (launcher.isDesktop) {
      launcher.importLocalMod();
    } else {
      fileInputEl?.click();
    }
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
          class="flex max-w-[440px] flex-col items-center rounded-[8px] border-2 border-dashed border-[var(--accent)] bg-[var(--bg-card)] px-8 py-7 text-center shadow-2xl"
        >
          <Upload size={26} class="text-[var(--accent)]" />
          <div class="mt-2.5 text-[15px] font-semibold text-[var(--fg-primary)]">
            Drop GW1 Mod Archive to Auto-Import
          </div>
          <p class="mt-1 text-[12px] text-[var(--fg-secondary)]">
            Supports <code class="mono">.fbmod</code>, <code class="mono">.zip</code>,
            <code class="mono">.rar</code>, and <code class="mono">.7z</code>. Curated Nexus/GameBanana
            downloads automatically match their card.
          </p>
        </div>
      </div>
    {/if}

    <!-- Top Toolbar: Profile Selector + Scan Downloads + Import + New Profile -->
    <section
      aria-label="Profile and mod library controls"
      class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)] p-4"
    >
      <div class="flex flex-wrap items-end justify-between gap-3">
        <div class="flex min-w-[240px] flex-1 flex-wrap items-end gap-2.5">
          <div class="min-w-[220px] flex-1 max-w-[340px]">
            <label
              for="mods-profile-select"
              class="block text-[12px] font-medium text-[var(--fg-secondary)]"
            >
              Editing Profile ({launcher.formatMode(launcher.activeMode)})
            </label>
            <select
              id="mods-profile-select"
              value={launcher.activeProfileId}
              onchange={(e) => launcher.bindProfileToCurrentMode(e.currentTarget.value)}
              class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-3 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
            >
              {#each launcher.bootstrap.profiles as profile (profile.id)}
                <option value={profile.id}>
                  {profile.name} ({profile.mods.filter((m) => m.enabled).length} enabled)
                </option>
              {/each}
            </select>
          </div>

          <button
            type="button"
            onclick={() => {
              creatingProfile = !creatingProfile;
              profileError = null;
            }}
            class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[13px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
          >
            <FolderPlus size={14} />
            New Profile
          </button>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={launcher.scanningDownloads}
            onclick={() => launcher.scanDownloads()}
            class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[13px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)] disabled:opacity-50"
          >
            <FolderSearch size={14} />
            {launcher.scanningDownloads ? "Scanning..." : "Scan Downloads"}
          </button>

          <button
            type="button"
            onclick={triggerImport}
            class="inline-flex items-center gap-1.5 rounded-[4px] bg-[var(--accent)] px-3.5 py-1.5 text-[13px] font-semibold text-[var(--accent-fg)] hover:opacity-90"
          >
            <Upload size={14} />
            Import Mod
          </button>
        </div>
      </div>

      {#if creatingProfile}
        <form
          onsubmit={handleCreateProfile}
          class="mt-3.5 flex flex-wrap items-end gap-2.5 border-t border-[var(--border-control)] pt-3.5"
        >
          <div class="min-w-[180px] flex-1">
            <label for="new-profile-name" class="block text-[12px] text-[var(--fg-secondary)]">
              Profile Name
            </label>
            <input
              id="new-profile-name"
              type="text"
              bind:value={newProfileName}
              placeholder="e.g. Night Ops Visuals"
              class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
            />
          </div>
          <div class="min-w-[220px] flex-[1.5]">
            <label for="new-profile-desc" class="block text-[12px] text-[var(--fg-secondary)]">
              Notes (optional)
            </label>
            <input
              id="new-profile-desc"
              type="text"
              bind:value={newProfileDesc}
              placeholder="Short description of this load order"
              class="mt-1 w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] px-2.5 py-1.5 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
            />
          </div>
          <div class="flex items-center gap-2">
            <button
              type="submit"
              class="inline-flex items-center gap-1 rounded-[4px] bg-[var(--accent)] px-3 py-1.5 text-[13px] font-semibold text-[var(--accent-fg)] hover:opacity-90"
            >
              <Plus size={14} />
              Create
            </button>
            <button
              type="button"
              onclick={() => (creatingProfile = false)}
              class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-3 py-1.5 text-[13px] text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
            >
              Cancel
            </button>
          </div>
          {#if profileError}
            <p class="w-full text-[12px] text-[var(--status-critical)]">{profileError}</p>
          {/if}
        </form>
      {/if}

      <!-- Search & Filter Bar -->
      <div class="mt-3.5 flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-control)] pt-3.5">
        <div
          role="tablist"
          aria-label="Filter mods by tier"
          class="inline-flex flex-wrap gap-1 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] p-0.5"
        >
          {#each FILTER_TABS as tab (tab.id)}
            <button
              type="button"
              role="tab"
              aria-selected={filterTab === tab.id}
              onclick={() => (filterTab = tab.id)}
              class="rounded-[3px] px-2.5 py-1 text-[12px] font-medium transition-colors {filterTab ===
              tab.id
                ? 'bg-[var(--accent)] font-semibold text-[var(--accent-fg)]'
                : 'text-[var(--fg-secondary)] hover:text-[var(--fg-primary)]'}"
            >
              {tab.label}
            </button>
          {/each}
        </div>

        <div class="relative min-w-[220px] flex-1 max-w-[320px]">
          <Search
            size={14}
            class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--fg-secondary)]"
          />
          <label for="mod-search-input" class="sr-only">Search mods</label>
          <input
            id="mod-search-input"
            type="search"
            bind:value={searchQuery}
            placeholder="Filter by name, category, or ID..."
            class="w-full rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-panel)] py-1.5 pl-8 pr-3 text-[13px] text-[var(--fg-primary)] focus:border-[var(--accent)] focus:outline-none"
          />
        </div>
      </div>
    </section>

    <!-- Single-Table High-Density Mod Library -->
    <section
      aria-label="Curated and local GW1 mods"
      class="overflow-hidden rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-card)]"
    >
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-control)] bg-[var(--bg-panel)] px-4 py-2 text-[12px] text-[var(--fg-secondary)]">
        <span class="tabular">
          Showing {rows.length} of {launcher.bootstrap.mods.length} mods ·
          {launcher.enabledModsInActiveProfile.length} enabled in {launcher.activeProfile?.name ?? "profile"}
        </span>
        <span>Drop .fbmod / .zip / .rar / .7z anywhere here to auto-match curated cards</span>
      </div>

      {#if rows.length === 0}
        <div class="px-6 py-10 text-center text-[13px] text-[var(--fg-secondary)]">
          No mods match the current filter. Clear the search box or import a local
          <code class="mono text-[12px]">.fbmod</code> / archive.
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
            <li class="px-4 py-3 transition-colors hover:bg-[var(--hover-subtle)]">
              <div class="flex items-center justify-between gap-4">
                <!-- Left: Toggle + Metadata -->
                <div class="flex min-w-0 flex-1 items-start gap-3">
                  <button
                    type="button"
                    role="switch"
                    aria-checked={row.enabled}
                    aria-label="Toggle {row.mod.name}"
                    disabled={Boolean(dl)}
                    onclick={() => launcher.toggleMod(row.mod, !row.enabled)}
                    class="relative mt-0.5 inline-flex h-[20px] w-[38px] shrink-0 cursor-pointer items-center rounded-full border transition-colors disabled:opacity-50 {row.enabled
                      ? 'border-[var(--accent)] bg-[var(--accent)]'
                      : 'border-[var(--border-control)] bg-[var(--bg-panel)]'}"
                  >
                    <span
                      class="inline-block h-[14px] w-[14px] rounded-full transition-transform {row.enabled
                        ? 'translate-x-[20px] bg-[var(--accent-fg)]'
                        : 'translate-x-[2px] bg-[var(--fg-secondary)]'}"
                    ></span>
                  </button>

                  <div class="min-w-0 flex-1">
                    <div class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                      {#if row.enabled}
                        <span class="mono text-[11px] font-semibold text-[var(--accent)]">
                          #{row.enabledIndex + 1}
                        </span>
                      {/if}
                      <span class="text-[13px] font-semibold text-[var(--fg-primary)]">
                        {row.mod.name}
                      </span>
                      <span class="tabular text-[12px] text-[var(--fg-secondary)]">
                        v{row.mod.version} · {formatBytes(row.mod.size_bytes)} ·
                        {formatCategoryLabel(row.mod.category)} ·
                        {row.mod.fbmod_version ? `.fbmod v${row.mod.fbmod_version}` : row.mod.format}
                      </span>
                    </div>

                    <p class="mt-0.5 text-[12px] leading-snug text-[var(--fg-secondary)]">
                      {row.mod.description}
                    </p>

                    <div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px]">
                      {#if row.mod.installed}
                        <span class="inline-flex items-center gap-1 text-[var(--status-nominal)]">
                          <CheckCircle2 size={11} />
                          {row.mod.download_policy === "bundled" ? "Bundled · Installed" : "Installed"}
                        </span>
                      {:else if externalHeavy}
                        <span class="inline-flex items-center gap-1 text-[var(--accent)]">
                          <ExternalLink size={11} />
                          &gt; 100 MB · Download from {sourceLabel} (auto-matched)
                        </span>
                      {:else if row.mod.download_policy === "bundled"}
                        <span class="inline-flex items-center gap-1 text-[var(--fg-secondary)]">
                          <Download size={11} />
                          Not in mods/core/ yet · Auto-matched on import
                        </span>
                      {:else}
                        <span class="inline-flex items-center gap-1 text-[var(--accent)]">
                          <Download size={11} />
                          Downloads on enable
                        </span>
                      {/if}

                      <span class="mono text-[var(--fg-secondary)]">
                        SHA-256: {formatShortSha(row.mod.sha256)}
                      </span>

                      {#if row.mod.opt_in_mutator}
                        <span class="inline-flex items-center gap-1 text-[var(--status-warning)]">
                          <AlertTriangle size={11} />
                          Opt-in mutator
                        </span>
                      {/if}

                      {#if row.mod.guardrails.warn_in_modes.includes("official_ea")}
                        <span class="inline-flex items-center gap-1 text-[var(--status-warning)]">
                          <AlertTriangle size={11} />
                          Offline / Private recommended
                        </span>
                      {/if}

                      {#if row.mod.guardrails.conflicts_with.length > 0}
                        <span class="text-[var(--fg-secondary)]">
                          Conflicts with: {row.mod.guardrails.conflicts_with.join(", ")}
                        </span>
                      {/if}
                    </div>
                  </div>
                </div>

                <!-- Right: External Download Action or Load Order Controls -->
                <div class="flex shrink-0 items-center gap-1.5">
                  {#if !row.mod.installed && row.mod.external_url}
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
                      class="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] px-2.5 py-1 text-[12px] font-medium text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)]"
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
                      class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] p-1 text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)] disabled:opacity-35"
                    >
                      <ArrowUp size={13} />
                    </button>
                    <button
                      type="button"
                      disabled={row.enabledIndex >= row.totalEnabled - 1}
                      onclick={() => launcher.moveModOrder(row.mod.id, 1)}
                      aria-label="Move {row.mod.name} down"
                      class="rounded-[4px] border border-[var(--border-control)] bg-[var(--bg-control)] p-1 text-[var(--fg-primary)] hover:bg-[var(--hover-subtle)] disabled:opacity-35"
                    >
                      <ArrowDown size={13} />
                    </button>
                  {/if}
                </div>
              </div>

              {#if dl}
                <div class="mt-2.5 pl-[50px]">
                  <div class="flex items-center justify-between text-[11px] text-[var(--fg-secondary)]">
                    <span>
                      Downloading {dl.filename} ({formatBytes(dl.bytes_downloaded)} /
                      {formatBytes(dl.total_bytes)})
                    </span>
                    <span class="mono">{dlPct}%</span>
                  </div>
                  <div class="mt-1 h-[3px] w-full overflow-hidden rounded-full bg-[var(--border-control)]">
                    <div
                      class="h-full bg-[var(--accent)] transition-all duration-150"
                      style="width: {dlPct}%"
                    ></div>
                  </div>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  </div>
{/if}
