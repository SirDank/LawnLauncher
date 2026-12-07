---
name: dinput8-proxy-win32
description: >-
  Guides the x64 Rust dinput8.dll proxy chain-loader (crates/gw1-dinput8-proxy), launch_manifest.json SHA-256 verification, GardenGate/Cypress mutual exclusion, and Official EA RAII GAME_DATA_DIR session guards (crates/gw1-launcher). Use when modifying DLL hooking, launch arguments, Offline AI map presets, or EA App environment guards. Don't use for .fbmod parsing or Svelte CSS styling.
---

# Win32 `dinput8.dll` Proxy & Launch Orchestration

## Execution Rules
1. **Official EA Safety**:
   - In `Official EA` mode, remove `dinput8.dll` and `launch_manifest.json` from `<GameDir>` completely before launch.
   - Vanilla Official EA stays **0-UAC** with no `GAME_DATA_DIR`.
   - Modded Official EA attempts unprivileged `HKCU\Environment\GAME_DATA_DIR` + `EADesktop.exe` restart first; request UAC **on-demand only** if `EABackgroundService` restart is needed. Always wrap with `data/session_guard.json` so crashes clean up on exit or next boot.
2. **Private & Offline Direct Spawn (0-UAC)**:
   - Spawn `PVZ.Main_Win64_Retail.exe` directly with `-dataPath` and process-local `GAME_DATA_DIR`.
   - Seed default presets idempotently only when `profile_mods` has 0 rows: `did-my-mods-load` + `gw1-faster-loading` on all 4 locked presets (`official-safe`, `offline-ai`, `gardengate-coop`, `cypress-host`), plus `global-matchmaking` on `official-safe` and `gw1-privateplay-ai` on `offline-ai` (with layer-priority auto-sort; `gw1-scuffed-ai` removed/pruned).
   - For `Offline AI`, default to `_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet -Game.DefaultLayerInclusion GameMode=Coop0` plus verified presets extracted from `natv1337/PvZ-GW-Map-Loader`, and show the `INSERT` / Garden Ops lobby tip.
   - Skip overwriting `<GameDir>\dinput8.dll` when its SHA-256 already matches `tools\dinput8.dll` to avoid `ERROR_SHARING_VIOLATION` when a previous exited/zombie process handle still maps the identical DLL.
3. **Proxy Chain-Loader (`crates/gw1-dinput8-proxy`)**:
   - Export all 6 symbols in `dinput8.def` (`DirectInput8Create`, `DllCanUnloadNow`, `DllGetClassObject`, `DllRegisterServer`, `DllUnregisterServer`, `GetdfDIJoystick`) and forward them lazily to `%SystemRoot%\System32\dinput8.dll` OUTSIDE `DllMain` (never call `LoadLibraryW` or file I/O under the Win32 loader lock).
   - Read `<GameDir>\launch_manifest.json`, verify manifest-pinned per-DLL SHA-256 digests before `LoadLibraryW`, enforce `GardenGate` XOR `Cypress` mutual exclusion, load companions (`PvZ-GW-Map-Loader.dll`, `GW1-CameraTools.dll`) with configured timing, and write diagnostics to `<AppRoot>\data\logs\dinput8-proxy.log`.
4. **Verify**:
   - Run unit/integration tests validating mutual-exclusion rejection, SHA-256 mismatch rejection, and `session_guard.json` crash recovery.
