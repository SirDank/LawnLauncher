# LawnLauncher Plugin Rules

## Rust Workspace (`crates/*`, `apps/desktop/src-tauri/*`)
- Use `thiserror` for typed library errors; reserve `anyhow` for `crates/xtask` and app entrypoints.
- Wrap Win32 / `windows-rs` unsafe calls behind safe RAII abstractions (`JobObject`, `SessionGuard`, `Junction`).
- Never mutate global/HKCU `GAME_DATA_DIR` outside `SessionGuard` in Official EA Modded mode; never use `CreateSymbolicLink` (always NTFS Directory Junctions).
- Keep `tauri-plugin-mcp-bridge` strictly gated behind `#[cfg(debug_assertions)]`.

## Svelte 5 Frontend (`apps/desktop/src/*`)
- Use Svelte 5 runes (`$state`, `$derived`, `$effect`, `$props`) in `.svelte` and `.svelte.ts` modules; always return `unlisten` cleanup callbacks from `$effect` listeners.
- Use Tailwind CSS v4 utilities paired with Fluent 2 CSS variables (`Common_themeresources_any.xaml` palette) and `Segoe UI Variable` only.
- Enforce desktop ergonomics: block browser reload/print shortcuts and default right-click menus outside inputs.
- Preserve the 4-tab sidebar (`Play`, `Mods`, `Diagnostics`, `Settings`) and per-mode bound profile behavior.

## Frosty Sidecar (`sidecars/gw1-frosty-worker/*`)
- Target `.NET Framework 4.8` (`net48`) exclusively so stock Windows 10/11 requires zero runtime downloads.
- Emit structured line-delimited JSON (NDJSON) progress on stdout for `gw1-frosty-bridge`.
- Preserve all upstream FrostyToolsuite / FrostyToolsuiteGW1Linux GPL-3.0 copyright notices.
