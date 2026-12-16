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
   - Seed **2 default presets** idempotently only when `profile_mods` has 0 rows (and migrate legacy `offline-ai` / `gardengate-coop` / `cypress-host` profiles into `private`): `official-safe` (**Official**, 25 client-safe defaults from `OFFICIAL_SAFE_DEFAULT_MODS`) and `private` (**Private**, shared across Offline AI, GardenGate, and Cypress, 29 conflict-free defaults from `PRIVATE_MODE_DEFAULT_MODS`), with `performance-lighting` / `pvz-gw1-night-maps` sorted ahead of `fresh-bloom`, `ui-remastered` ahead of addons, and `audio` after `fresh-bloom`. Keep conflicting mods (`gw2-abilities-in-gw1`, `pvz-gw1-graveyard-ops`, `gw1-character-pack`, `ops-kaizo`, `acorn-and-oak-gw1`, `cheetos-hat`, `69-fov-mod`, `change-fov-ops`) off by default with symmetric `conflicts_with` against `gw1-privateplay-ai`.
   - For `Offline AI`, restrict cold-launch presets (`verified_offline_presets()`) to the 8 safe Garden Ops (`Coop0`/`Coop1`) maps, defaulting to `_pvz/Levels/Mainstreet/Level_COOP_Mainstreet/Level_COOP_Mainstreet -Game.DefaultLayerInclusion GameMode=Coop0`, and show the `INSERT` Map Loader + 24v24 AI Bots guidance.
   - For `GardenGate`, Listen Host (`Host & Play`) runs `-server -listen 0.0.0.0:<port> -Network.ServerPort <port> -Network.MaxClientCount <2..=24>` with `verified_server_map_presets()` (`GameMode=TeamDeathMatch0` casing), while Join Client (`Local` / `Direct IP`) emits `-name <player>` + `-Client.ServerIp <ip>:<port>` (`127.0.0.1:<port>` on `Local`).
   - For `Cypress`, managed background dedicated servers (`start_cypress_server` / `stop_cypress_server`, cleaned up on app exit) omit client-only overlay DLLs, pass `-Network.MaxClientCount <2..=24>` and `CYPRESS_EMBEDDED=1`, and capture stdout/stderr to `<AppRoot>\data\logs\cypress-server.log`; Join Client emits `-playerName <player>` + `-Client.ServerIp <ip>:<port>` and preserves staged `dinput8.dll` while the managed server stays alive.
   - Skip overwriting `<GameDir>\dinput8.dll` when its SHA-256 already matches `tools\dinput8.dll` to avoid `ERROR_SHARING_VIOLATION` when a previous exited/zombie process handle still maps the identical DLL.
3. **Proxy Chain-Loader (`crates/gw1-dinput8-proxy`)**:
   - Export all 6 symbols in `dinput8.def` (`DirectInput8Create`, `DllCanUnloadNow`, `DllGetClassObject`, `DllRegisterServer`, `DllUnregisterServer`, `GetdfDIJoystick`) and forward them lazily to `%SystemRoot%\System32\dinput8.dll` OUTSIDE `DllMain` (never call `LoadLibraryW` or file I/O under the Win32 loader lock).
   - Read `<GameDir>\launch_manifest.json`, verify manifest-pinned per-DLL SHA-256 digests before `LoadLibraryW`, enforce `GardenGate` XOR `Cypress` mutual exclusion, load companions (`PvZ-GW-Map-Loader.dll`, `GW1-CameraTools.dll`) with configured timing, and write diagnostics to `<AppRoot>\data\logs\dinput8-proxy.log`.
4. **Verify**:
   - Run unit/integration tests validating mutual-exclusion rejection, SHA-256 mismatch rejection, and `session_guard.json` crash recovery.
