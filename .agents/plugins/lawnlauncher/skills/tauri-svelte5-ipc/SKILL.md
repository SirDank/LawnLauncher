---
name: tauri-svelte5-ipc
description: >-
  Guides Tauri v2 (>= 2.13) + Svelte 5 UI implementation, Windows 11 Mica and Fluent 2 theming, WebView2 data isolation, and taskbar window lifecycle in apps/desktop. Use when editing Svelte 5 views, Tauri commands/events, window-vibrancy, or WebView2 startup. Don't use for Rust binary mod parsing or Win32 DLL proxying.
---

# Tauri v2 + Svelte 5 IPC & Fluent Shell

## Checklist
1. **Verify Portability First**:
   - Confirm `tauri.conf.json` locks `"bundle": { "active": false }`.
   - Pass `<AppRoot>\data\webview\` to `WebviewWindowBuilder::data_directory(...)` on window creation.
   - Check `<AppRoot>\runtime\webview2\` (`WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`) before WebView initialization; if neither Fixed Version nor Evergreen WebView2 exists, show a Win32 `MessageBoxW` offering `winget install -e --id Microsoft.EdgeWebView2Runtime`.
2. **Svelte 5 Runes & IPC Safety**:
   - Keep reactive stores in `*.svelte.ts` using `$state` and `$derived`.
   - Keep `editingProfileId` / `editingProfile` on `ModsView` decoupled from `activeMode` on `PlayView` so browsing the 2 presets (`Official`, `Private`) never switches the active launch mode; label the curated filter tab `Curated`, keep mod cards free of raw `SHA-256` footers, redundant `"Bundled"` row tags, or `"Download from ..."` text, check missing `manual`/`external_nexus` installation before opening opt-in mutator confirmation (`resolveModToggleAction`), expose **Sync Mods** + per-preset `Reset to Defaults` (`reset_profile_mods_to_defaults`), automatically sync missing `auto_on_setup` enabled mods before compiling on Launch / Cypress Server start, and check GitHub Releases automatically on startup (banner + Settings badge; zero `*.bak` app rollback).
   - Register Tauri `listen(...)` subscriptions inside `$effect(() => { ... return () => unlisten(); })` so view transitions never leak listeners.
3. **Win11 Fluent 2 & Live OS Sync**:
   - Apply `window_vibrancy::apply_mica(&window, None)` on Windows 11; use solid Fluent surface tokens (`#F3F3F3` / `#202020`) behind dense tables/lists.
   - Read `AppsUseLightTheme` and `DWM\AccentColor` (`0xAABBGGRR` -> `#RRGGBB`) and emit `theme://changed`.
4. **Taskbar Window Lifecycle & Managed Server Cleanup**:
   - Keep `main_window` as a normal taskbar window during game launch (no tray-destroy memory drop or `RunEvent::ExitRequested` override).
   - Hook `RunEvent::Exit` to shut down any running managed Cypress Dedicated Server (`shutdown_managed_cypress_server`) cleanly.
5. **Verify Live**:
   - Gate `tauri-plugin-mcp-bridge` strictly behind `#[cfg(debug_assertions)]` and inspect live DOM, console, and IPC calls via `@hypothesi/tauri-mcp-server`.
   - Run `npm run format:check`, `npm run lint` (`eslint` + `svelte-check`), `npm test`, and `npm run build` inside `apps/desktop`.
