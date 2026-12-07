# LawnLauncher Plugin Rules

## Rust Workspace (`crates/*`, `apps/desktop/src-tauri/*`)
- Use `thiserror` for typed library errors; reserve `anyhow` for `crates/xtask` and app entrypoints.
- Wrap Win32 / `windows-rs` / `windows-sys` unsafe calls behind safe RAII abstractions (`SessionGuard`, `prepare_safe_moddata_tree`, `remove_junction_safe`).
- Never mutate global/HKCU `GAME_DATA_DIR` outside `SessionGuard` in Official EA Modded mode; never use `CreateSymbolicLink` (use unprivileged NTFS Directory Junctions on read-only leaf subdirs + hardlinks on immutable archives — NEVER junction top-level `ModData\<Profile>\Data` directly to `<GameDir>\Data`).
- Never call `LoadLibraryW` or file I/O inside `DllMain` (Win32 loader lock); export all 6 symbols in `dinput8.def`.
- Never hold `std::sync::MutexGuard` across `.await` inside async Tauri commands.
- Keep `tauri-plugin-mcp-bridge` strictly gated behind `#[cfg(debug_assertions)]`.

## Svelte 5 Frontend (`apps/desktop/src/*`)
- Use Svelte 5 runes (`$state`, `$derived`, `$effect`, `$props`) in `.svelte` and `.svelte.ts` modules; always return `unlisten` cleanup callbacks from `$effect` listeners.
- Use Tailwind CSS v4 utilities paired with Fluent 2 CSS variables (`Common_themeresources_any.xaml` palette) and `Segoe UI Variable` only; allow transparent root canvas under `html[data-tauri="true"]` for Windows 11 Mica.
- Enforce desktop ergonomics: block browser reload/print shortcuts and default right-click menus outside inputs.
- Preserve the 4-tab sidebar (`Play`, `Mods`, `Diagnostics`, `Settings`), standard taskbar window lifecycle (no tray-destroy memory drop), and 1:1 mode-locked presets (`editingProfileId` on Mods must not mutate Play's `activeMode`).
- Keep `mods-manifest.json` and `ModsView` rows free of `SHA-256` footers, `"Download from ..."` prose, and duplicate `> 100 MB` badges when an external button is present; auto-sort enabled mods by layer priority on enable.

## Frosty Sidecar & Bundling (`sidecars/*`, `assets/mods/core/*`)
- Target `.NET Framework 4.8` (`net48`) exclusively so stock Windows 10/11 requires zero runtime downloads.
- Emit structured line-delimited JSON (NDJSON) progress on stdout for `gw1-frosty-bridge`, prefer `FrostyModExecutor.Install(...)` over `Run(...)` to avoid double-launching GW1, and return non-zero exit codes whenever compilation cannot execute (never fake success).
- Keep root runtime ignores in `.gitignore` anchored (`/profiles/`, etc.) whenever checked-in sidecars share folder names (`sidecars/gw1-frosty-worker/lib/Profiles/PVZ1SDK.dll`).
- Preserve all upstream FrostyToolsuite / FrostyToolsuiteGW1Linux / GardenGate / Cypress GPL-3.0 copyright notices.
- Keep `assets/mods/core/` strictly `< 100 MiB` per `.fbmod`; heavy mods (`>= 100 MiB`) stay external (`external_nexus`) and auto-match on import or Downloads scan.
