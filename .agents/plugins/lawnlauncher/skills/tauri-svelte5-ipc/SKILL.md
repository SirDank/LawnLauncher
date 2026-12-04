---
name: tauri-svelte5-ipc
description: >-
  Guides Tauri v2 (>= 2.13) + Svelte 5 UI implementation, Windows 11 Mica and Fluent 2 theming, WebView2 data isolation, and tray memory-drop lifecycle in apps/desktop. Use when editing Svelte 5 views, Tauri commands/events, window-vibrancy, or WebView2 startup. Don't use for Rust binary mod parsing or Win32 DLL proxying.
---

# Tauri v2 + Svelte 5 IPC & Fluent Shell

## Checklist
1. **Verify Portability First**:
   - Confirm `tauri.conf.json` locks `"bundle": { "active": false }`.
   - Pass `<AppRoot>\data\webview\` to `WebviewWindowBuilder::data_directory(...)` on every window creation (including tray restore).
   - Check `<AppRoot>\runtime\webview2\` (`WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`) before WebView initialization; if neither Fixed Version nor Evergreen WebView2 exists, show a Win32 `MessageBoxW` offering `winget install -e --id Microsoft.EdgeWebView2Runtime`.
2. **Svelte 5 Runes & IPC Safety**:
   - Keep reactive stores in `*.svelte.ts` using `$state` and `$derived`.
   - Register Tauri `listen(...)` subscriptions inside `$effect(() => { ... return () => unlisten(); })` so view transitions never leak listeners.
3. **Win11 Fluent 2 & Live OS Sync**:
   - Apply `window_vibrancy::apply_mica(&window, None)` on Windows 11; use solid Fluent surface tokens (`#F3F3F3` / `#202020`) behind dense tables/lists.
   - Read `AppsUseLightTheme` and `DWM\AccentColor` (`0xAABBGGRR` -> `#RRGGBB`) and emit `theme://changed`.
4. **Tray Destroy-to-Memory-Drop**:
   - On game launch, save state in `gw1-core`, show system tray status, and call `main_window.destroy()` (`code.is_none()` prevents app exit in `RunEvent::ExitRequested`) so resident working set stays `< 10 MB`.
5. **Verify Live**:
   - Gate `tauri-plugin-mcp-bridge` strictly behind `#[cfg(debug_assertions)]` and inspect live DOM, console, and IPC calls via `@hypothesi/tauri-mcp-server`.
   - Run `npm run check` (`svelte-check`) inside `apps/desktop`.
