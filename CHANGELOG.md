# Changelog

All notable changes to **LawnLauncher** are documented in this file.

## [1.0.4] - 2026-12-26

### Mod Management, Custom Presets, GardenGate Crash Fixes & Maintenance
- **Exact-Only Local Mod Matching & Collision-Safe Imports (Issue #16)**: Local `.fbmod` / archive imports match curated catalog cards strictly by exact SHA-256 or exact canonical/legacy filename stem (`LEGACY_CORE_MOD_RENAMES`), preventing similarly named custom mods (such as a personal `UnlockAll.fbmod`) from overwriting curated entries, and stage updated local mods with colliding filenames cleanly to `<stem>_<sha8>.fbmod`.
- **Mod Uninstall / Remove (Issue #16)**: Added validated file removal (`uninstall_mod`) with a focus-managed confirmation dialog; curated mods keep their catalog row (`installed = false`, disabled across presets) while local imports remove both the file (when present) and SQLite row and invalidate cached `ModData` fingerprints.
- **Custom Frosty-Style Presets (Issue #16)**: Added create, duplicate, rename, delete, and per-mode assignment for custom presets alongside the protected built-in **Official** (`official-safe`) and **Private** (`private`) presets, falling back safely to built-in defaults if a bound custom preset is removed.
- **GardenGate `0xC0000005` Hardening & Diagnostics**: Removed `THREAD_PRIORITY_HIGHEST` and added a re-entrancy guard in `gw1-dinput8-proxy`, added **Direct GardenGate mode** (`direct_proxy_mode`) to stage `GardenGate_GW1.dll` directly as `dinput8.dll` with a one-click **Retry Direct GardenGate** recovery action (preserving `Host & Play` vs `Join` role) on early access-violation exits, captured `<GameDir>\GardenGate.log` into `data/logs/gardengate.log` (tabbed and exported in diagnostics), checked `vcruntime140_1.dll` in the VC++ check, and decoded NTSTATUS crash codes (`-1073741819` -> `0xC0000005 Access Violation`).
- **Dependency & Workflow Maintenance (PRs #17–#29)**: Updated bundled `GardenGate_GW1.dll` to upstream `1.2.4` (`46fad5c`), bumped `tauri-build` (`2.8.1`), `tauri` (`2.13.1`), `tokio` (`1.55.0`), `tracing` (`0.1.45`), `tracing-subscriber` (`0.3.24`), `zip` (`9.10.1`), `svelte` (`5.61.1`), `@lucide/svelte` (`1.94.0`), `eslint` (`10.17.0`), `tsx` (`4.23.16`), `typescript-eslint` (`8.76.0`), `prettier` (`3.10.3`), and `svelte-check` (`4.8.1`), aligned workspace/lockfile versions to `1.0.4`, and switched Dependabot schedules to `monthly`.

## [1.0.3] - 2026-12-15

### Security & Stock Game Safety
- **Recursive `ModData` Catalog Protection**: `dir_contains_mutable_catalogs` now scans subdirectories recursively (skipping symlinks/reparse points) so nested DLC folders containing `layout.toc` / `cas.cat` / `initfs_Win32` are never junctioned into stock EA game files.
- **Hardened Networking, IPC & Diagnostics**: Enforced HTTPS-only download clients with connect/read timeouts and maximum release asset size caps, rejected explicit URL ports in external link validation, bounded diagnostic log tailing to 64 KiB EOF reads, and refined short-username redaction so paths are scrubbed without corrupting JSON keys.
- **Atomic Config & Crash-Guard Recovery**: Added unique temporary-file atomic writes with Windows rename retries for `config.toml`, `session_guard.json`, `launch_manifest.json`, and `mods-manifest.json`; corrupt config or session-guard files are quarantined to `*.corrupt` instead of blocking startup, and `ActiveSessionGuard` arms before proxy staging or `HKCU` mutations.

### Backend, Worker & Self-Updater Reliability
- **SQLite & Concurrency Guards**: Added `busy_timeout(5s)` and `BEGIN IMMEDIATE` transactions across migrations, load-order updates, and FK-safe LKG rollbacks; prevented overlapping launches, Cypress server starts, and self-updates while moving blocking updater/diagnostics/reset work onto `spawn_blocking` and cleanly stopping the Windows theme watcher on exit.
- **Frosty Worker & Proxy Hardening**: Drained worker `stderr` to EOF without pipe deadlocks, cleaned up temporary worker JSON files via RAII, validated profile names and missing `--mods-json` paths, escaped all ASCII control characters in NDJSON, cached reflection properties, serialized `dinput8.dll` proxy log rotation with `GetLastError()` reporting, and enabled 45s LKG qualification after EA App DRM relaunches.
- **Faster Imports & Resilient Updater**: Single-pass `.fbmod` inspection+hashing, deduplicated archive extraction filenames, pre-validated update artifact URLs, top-level release folder stripping, bounded swapper waits with copy retries, and deterministic sorted ZIP entries in `xtask`.

### Frontend State, Accessibility & Tests
- **Debounced Serialized Config Saves & Clean Load Order**: Added a debounced, serialized `ConfigSaveQueue` so rapid input edits never flood IPC or clobber newer optimistic state, fixed Up/Down load-order movement across interleaved disabled mods, deduplicated post-launch refreshes, and guarded Update actions while a launch or Cypress server is active.
- **Keyboard Accessibility & Test Coverage**: Added `Tab` / `Shift+Tab` focus trapping inside `GuardrailModal` dialogs, scoped roving tabindex queries to direct children, synced workspace versions across Rust/Tauri/Node/`.NET 4.8` to `1.0.3`, added pure `resolveModToggleAction` gating and manifest integrity unit tests, and expanded test coverage across Rust and TypeScript.

### Curated Mod Library & Manual Download Gating
- **Expanded 87-Mod Curated Pack (`mod-assets`)**: Expanded [`mods-manifest.json`](mods-manifest.json) from 13 to 87 static-named `.fbmod` mods (`25` Official default-ON, `29` Private default-ON, and `55` `manual` default-OFF alternatives spanning UI overhauls, lighting presets, audio packs, FOV/camera tweaks, Ops mutators, and character conversions), backed by SHA-256 verification, complete `redistribution` metadata, and symmetric `conflicts_with` guardrails.
- **Explicit Download Gating & Warm Launch Deduplication**: Prevented `auto_on_setup` / background sync from fetching `manual` mods until the user clicks **Download**, gated uninstalled `manual` opt-in mutators before opening confirmation dialogs (`resolveModToggleAction`), skipped redundant warm-launch SQLite queries when enabled mods are already synced, raised `MAX_BUNDLED_MOD_BYTES` to `750 MiB` (`579.2 MB` Jukebox support), updated Auto-Sort so `audio` and downstream UI/character overrides load after `Fresh-Bloom Remastered`, refined curated UI/log copy, and updated repository documentation.

## [1.0.2] - 2026-12-09

### Mod Delivery, App Updates & CI Improvements
- **Auto-Sync Missing Mods on Launch**: `launch_gw1` and `start_cypress_server` automatically download missing `auto_on_setup` Core Pack mods from `mod-assets` (SHA-256 verified) before compiling `ModData`, rather than failing or skipping missing mods.
- **Automatic Startup App Update Check & Cleaner Swapper**: LawnLauncher checks GitHub Releases silently on startup and shows a dismissible update banner and Settings badge when a newer release is available; removed unused `*.bak` app binary rollback while preserving 45s LKG mod-preset rollback.
- **Zero `.fbmod` Binaries / Zero Git LFS in Repo**: Removed the 13 Core Pack `.fbmod` files and Git LFS tracking from the git repository now that `mod-assets` is live (retained `cargo xtask stage-mod-assets` for staging local updates via `gh release upload`).
- **CI Caching & Windows Fixes**: Switched Dependabot to `weekly`, added shared `rust-cache` across CI and release workflows plus NuGet, `actionlint`, `msedgedriver`, and `_npx` caching, added `--skip-sidecars` for CI smoke packaging, rejected unrooted Windows drive prefixes in `sanitize_filename`, and resolved Clippy `permissions_set_readonly_false` and WebView2 title-timing checks.

## [1.0.1] - 2026-12-08

### Security & Reliability
- **Hardened Self-Updater**: Enforced strict HTTPS GitHub Release asset URL validation (preventing SSRF/host spoofing), streaming ZIP downloads directly to disk with a 1 GiB archive cap, 2x free-disk-space preflight check, 128 MiB per-entry cap, ZIP header consistency validation (`validate_header_consistency`), and control-character rejection in PowerShell swapper path escaping.
- **Privacy-Safe Diagnostics Export**: Redacted Windows profile paths/usernames and configured private server passwords (`--password`, `server_password`, `password`) before writing exported diagnostics ZIP archives.
- **Strict External URL & Path Validation**: Tightened URL allowlists across backend commands and manifest checks, and validated mod archive filenames and staging paths against traversal.

### UI & Usability
- **Fluent 2 Interface Polish**: Refined typography hierarchy, surface elevation, spacing, and alignment across Play, Mods, Diagnostics, and Settings in both Dark and Light themes (with Lawn Green default and optional live Windows accent sync).
- **Clearer Mode Controls**: Tightened mode cards, status indicators, and primary actions across Official EA, Offline AI, GardenGate Listen Host/Join, and Cypress Managed Server/Join without cluttering the viewport.
- **Accessibility**: Added roving arrow-key navigation for tabs and radio groups, proper ARIA roles/labels, and focus management across modals.
- **Refreshed Documentation & Screenshots**: Updated README screenshots, button labels, and preset summaries to match the 2-preset (**Official** / **Private**) architecture and 13 bundled Core Pack mods.

### Mod Delivery & Lightweight Portable Releases
- **Decoupled Rolling `mod-assets` Release**: Portable release ZIPs and CI build artifacts no longer bundle `.fbmod` files (`<= 150 MiB` cap enforced in `xtask`), keeping app updates lightweight and preserving local `mods/` across updates.
- **Static Filenames & SHA-256 Delta Auto-Sync**: Standardized all 13 Core Pack mods onto static, version-free filenames (`gw2-abilities-in-gw1.fbmod`, `pvz-gw1-graveyard-ops.fbmod`, etc.) hosted individually (unpacked) on the standing `mod-assets` release alongside `mods-manifest.json`. LawnLauncher checks local SHA-256 digests on startup and via the new **Sync Mods** button, downloading only missing or outdated mods and migrating legacy filenames in-place.
- **Publishing Tooling**: Added `cargo xtask stage-mod-assets` (with Git LFS pointer detection and legacy filename mapping) and updated the `Publish Mod Assets` workflow to upload unpacked static-named `.fbmod` files and `mods-manifest.json`.

### Build & Tooling
- **Version Sync**: Aligned workspace Rust crates, `Cargo.lock`, Tauri config, desktop frontend, and `.NET 4.8` Frosty worker metadata to `1.0.1`.
- **Engineering Skills**: Added focused repository skills under `.agents/plugins/lawnlauncher/skills/` covering Rust/Tauri/Windows security audits, Fluent 2 UI craft, and release quality gates.

## [1.0.0] - 2026-12-06

### Initial Portable Release
- Portable Windows 10/11 launcher (`lawnlauncher.exe`) built on Tauri v2, Svelte 5, Tailwind CSS v4, and a `.NET Framework 4.8` Frosty `ModData` worker (`gw1-frosty-worker.exe`).
- Four GW1 launch modes (**Official EA**, **Offline AI**, **GardenGate**, **Cypress**) with automatic `dinput8.dll` proxy isolation, 2 streamlined mod presets (**Official** and **Private**), and 13 bundled Core Pack `.fbmod` mods.
- Unprivileged NTFS hardlinks and leaf-only directory junctions to protect stock EA game catalogs, warn-only launch guardrails, and automatic 45-second Last Known Good (LKG) rollback.
