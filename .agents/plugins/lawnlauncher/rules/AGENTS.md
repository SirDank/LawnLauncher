# LawnLauncher Plugin Rules

## Rust Workspace (`crates/*`, `apps/desktop/src-tauri/*`)
- Use `thiserror` for typed library errors; reserve `anyhow` for `crates/xtask` and app entrypoints.
- Wrap Win32 / `windows-rs` / `windows-sys` unsafe calls behind safe RAII abstractions (`SessionGuard`, `prepare_safe_moddata_tree`, `remove_junction_safe`).
- Never mutate global/HKCU `GAME_DATA_DIR` outside `SessionGuard` in Official EA Modded mode; never use `CreateSymbolicLink` (use unprivileged NTFS Directory Junctions on read-only leaf subdirs + hardlinks on immutable archives — NEVER junction top-level `ModData\<Profile>\Data` directly to `<GameDir>\Data`).
- Never call `LoadLibraryW` or file I/O inside `DllMain` (Win32 loader lock); export all 6 symbols in `dinput8.def`.
- Never hold `std::sync::MutexGuard` across `.await` inside async Tauri commands.
- Parse and allowlist all external/updater URLs via `reqwest::Url::parse` (HTTPS only, no credentials/control chars), stream update ZIPs to disk with size/free-space caps, guard archive extraction against symlinks/zip-slip/bombs/Windows reserved names, and redact OS usernames (case-insensitively) plus server passwords in exported diagnostics.
- Keep `tauri-plugin-mcp-bridge` strictly gated behind `#[cfg(debug_assertions)]`.

## Svelte 5 Frontend (`apps/desktop/src/*`)
- Use Svelte 5 runes (`$state`, `$derived`, `$effect`, `$props`) in `.svelte` and `.svelte.ts` modules; always return `unlisten` cleanup callbacks from `$effect` listeners.
- Use Tailwind CSS v4 utilities paired with Fluent 2 CSS variables (`Common_themeresources_any.xaml` palette, Lawn Green default accent with optional Windows System accent sync) and `Segoe UI Variable` only; allow transparent root canvas under `html[data-tauri="true"]` for Windows 11 Mica.
- Enforce desktop ergonomics and keyboard accessibility: block browser reload/print shortcuts and default right-click menus outside inputs, provide `:focus-visible` outlines, `prefers-reduced-motion` rules, focus-managed dialogs, and roving arrow-key navigation (`src/lib/a11y.ts`) across all `tablist` and `radiogroup` controls.
- Preserve the 4-tab sidebar (`Play`, `Mods`, `Diagnostics`, `Settings`), modular `components/play/` workbench, standard taskbar window lifecycle (no tray-destroy memory drop), and 2 streamlined presets (`Official` / `official-safe` and `Private` / `private` shared by Offline AI, GardenGate, and Cypress; `editingProfileId` on Mods must not mutate Play's `activeMode`).
- Keep `mods-manifest.json` and `ModsView` rows free of raw `SHA-256` footers, redundant `"Bundled"` row badges, and `"Download from ..."` prose; label the curated tier filter `Curated`, hide `External` when no external-only mods exist, gate uninstalled `manual`/`external_nexus` mods before opt-in mutator confirmation (`resolveModToggleAction`), support one-click **Reset to Defaults**, **Sync Mods**, and auto-sort enabled mods by layer priority (`performance-lighting` / `pvz-gw1-night-maps` ahead of `fresh-bloom`, `ui-remastered` ahead of addons, `audio` after `fresh-bloom`).

## Frosty Sidecar & Mod Manifest (`sidecars/*`, `mods-manifest.json`)
- Target `.NET Framework 4.8` (`net48`) exclusively so stock Windows 10/11 requires zero runtime downloads.
- Emit structured line-delimited JSON (NDJSON) progress on stdout for `gw1-frosty-bridge`, prefer `FrostyModExecutor.Install(...)` over `Run(...)` to avoid double-launching GW1, and return non-zero exit codes whenever compilation cannot execute (never fake success).
- Keep root runtime ignores in `.gitignore` anchored (`/profiles/`, etc.) whenever checked-in sidecars share folder names (`sidecars/gw1-frosty-worker/lib/Profiles/PVZ1SDK.dll`).
- Preserve all upstream FrostyToolsuite / FrostyToolsuiteGW1Linux / GardenGate / Cypress GPL-3.0 copyright notices.
- Keep `.fbmod` binaries and Git LFS tracking out of the repository (all 87 curated `.fbmod` files live on the standing `mod-assets` release; use `cargo xtask stage-mod-assets --source-dir <dir>` + `gh release upload mod-assets ... --clobber` for manual updates) and keep lightweight portable ZIPs `<= 150 MiB` with zero `.fbmod` files or `assets/screenshots/` included.
