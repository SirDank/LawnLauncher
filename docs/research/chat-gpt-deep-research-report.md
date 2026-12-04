# LawnLauncher Engineering Blueprint

## Identity and Licensing  
Name and binary: **LawnLauncher** (`lawnlauncher.exe`). Licensed under **GPL-3.0** (retain upstream GPL notices from reused code). No other licenses (MIT or Copilot instructions) apply. Host code in a public GitHub repo named “lawnlauncher” with GPL-3.0 compliance.

## UI (Frontend)  
- Use **Tauri v2 (≥2.13)** with **Svelte 5** and **TypeScript** for the UI. Do **not** use NWG, WinUI 3, React/Fluent UI, Slint, Qt, etc. Make the window OS-decorated.  
- **Appearance:** Apply Windows 11 Mica effect via the [`window-vibrancy` crate](https://docs.rs/window-vibrancy/latest/window_vibrancy/fn.apply_mica.html) (`apply_mica` on Win11 only). Use Fluent 2 design CSS tokens and **Segoe UI Variable** font (Microsoft’s recommended system font). Sync the window’s accent color and light/dark theme live from Windows.  
- **WebView2:** Tauri uses Edge WebView2 on Windows. Require WebView2 runtime on Win10+ (on Win11 it is preinstalled). Set `webview.dataDirectory` to a portable subfolder (`data/webview/`). Support optional Fixed Version WebView2 by allowing `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`. If no WebView2 is found on Win10, show a native Win32 MessageBoxW prompting a one-click `winget install -e --id Microsoft.EdgeWebView2Runtime`. All state (webview cache, app config) must be under the app folder (`%ProgramFiles%/LawnLauncher` or portable dir), never under `%APPDATA%/%LOCALAPPDATA%`.  
- **Behavior:** Minimize to tray icon. Suppress default context menu and browser-only shortcuts. On launching a game, **destroy or detach** the WebView2 instance immediately to free memory (<10 MB target). (This must be measured in QA; log memory usage.)

## Core System (Rust Backend)  
- **Rust Workspace:** Windows-only. Create a Cargo workspace with these crates:  
  - **`gw1-fbmod`** (Rust library): Inspect `.fbmod` files (mod metadata, version, dependencies, conflict tags) for preflight checks.  
  - **`gw1-dinput8-proxy`** (Rust dylib): Build a 64-bit `dinput8.dll` proxy. On load (game start), it forwards standard DirectInput exports to the system’s `dinput8.dll`. It reads a per-launch `launch_manifest.json` (see schema below) to decide behavior. In *modded/private* mode, it dynamically loads at most one private-server backend (GardenGate or Cypress) and optional companions (e.g. `PvZ-GW-Map-Loader.dll`, `GW1-CameraTools.dll`). In *official* mode, do not load any hooks (see below).  
  - **`.NET Frosty Worker`:** Use the FrostyToolsuite sources to build a **headless .NET Framework 4.8** worker (`gw1-frosty-worker.exe`). This worker compiles `.fbmod` archives into GW1 moddata. (Official Windows 10/11 have .NET 4.8 runtime by default; require it.) The worker uses a **writable community GW1 profile** (the official profile is read-only). No administrative privileges are needed.  
- **NTFS Junctions:** For any “portable” folder junction, use NTFS *Directory Junctions* (mklink /J) instead of symlinks. Junction creation requires no admin, whereas symlinks do, avoiding UAC prompts.  
- **GAME_DATA_DIR:** On any modded/EA App launch, set the `GAME_DATA_DIR` environment variable in RAII style. This isolates saved data (unlockers, profiles, Frosty mod manager files) into a subfolder of the launcher directory (e.g. `LawnLauncher/data/gamedata/`). Block or clean the official directory.  
- **EA Background Service Guard:** When launching through the EA App (Origin-style), stop the `EABackgroundService.exe` process for the session (to prevent it from resetting game files or blocking patched data). On normal exit or next run, restore any needed state. Show a persistent recovery sentinel if the service restarts unexpectedly. (This will require testing on a Windows PC with EA App; treat as a pre-release verification item.)

## Server Integration and Launch Modes  
Strictly **GW1 only** (no GW2/BfN support, none of their plugins or multi-instance hacks). Do **not** ship any UI for server browsers or NAT traversal. Remove Cypress master-server and relay features. Instead, LawnLauncher manages **local** connections:  
- **GardenGate:** Use GardenGate for LAN/direct-IP private servers. Load `GardenGate.dll` via the proxy when a GardenGate profile is chosen. (GardenGate is GPL-3.0.)  
- **Cypress:** Optionally use `cypress_GW1.dll` (from PvZ-Cypress) for local dedicated servers. Chain-load it similarly. (Cypress license is GPL-3.0.)  
- **Mutual Exclusion:** Only one of GardenGate or Cypress may be active per launch. `launch_manifest.json` will have a field (e.g. `"backend": "GardenGate"` or `"Cypress"`) to select which, or `"None"` for official mode.  
- **Offline/PrivatePlay (AI):** For offline or private AI play, automatically inject `PvZ-GW-Map-Loader.dll` and add the required launch arguments (for example `-level <map>` and `-Game.DefaultLayerInclusion <layers>`). Present a mandatory warning: “You must first enter a Garden Ops lobby before loading other modes” (per mod author instructions). Turn on AI teams 24v24 as default. Note: *PrivatePlay* conflicts with *Scuffed AI* (see mods). Always allow user to override any warning with a “Launch anyway” button. Never block launch.  
- **Official EA Launch:** If no private mode is selected, launch the game’s original `PVZ.Main_Win64_Retail.exe` directly with no `dinput8.dll` proxy. Add no command-line flags except `-dataPath` if enabling mods in the EA context. Enforce the `GAME_DATA_DIR` and EA service guard in this case as well.

## Architecture Diagram  
```mermaid
flowchart LR
  subgraph Frontend
    UI[Tauri UI<br/>(Svelte+TS)] 
  end
  subgraph Backend
    Core[Launcher Core (Rust)]
    FB[gw1-fbmod inspector]
    DInput[dinput8.dll Proxy (Rust)]
    FrostyWorker[gw1-frosty-worker.exe (.NET)]
  end
  UI -->|IPC commands| Core
  Core --> FB
  Core --> FrostyWorker
  DInput ---|optionally loads| GardenGateDLL[GardenGate.dll]
  DInput ---|optionally loads| CypressDLL[cypress_GW1.dll]
  DInput ---|optionally loads| MapLoaderDLL[PvZ-GW-Map-Loader.dll]
  DInput ---|optionally loads| CameraToolsDLL[GW1-CameraTools.dll]
  DInput -->|forwards inputs| Game[PVZ.Game Exec]
```

## Folder Layout (Portable Mode)  
```
LawnLauncher/
├─ lawnlauncher.exe           # main binary (Tauri+Rust backend), 15–20 MB
├─ mods-manifest.json        # curated and imported mod metadata
├─ mod-assets/               # downloaded mod archives and DLL tools (Core Pack & Tier-2 heavy mods)
│   ├─ GardenGate.dll        # from nocss42/GardenGate (GPL-3.0)
│   ├─ cypress_GW1.dll       # from PvZ-Cypress (GPL-3.0)
│   ├─ PvZ-GW-Map-Loader.dll # from natv1337 repo
│   ├─ GW1-CameraTools.dll   # Cinematic Tools mod
│   ├─ ...                   # Core Pack mods (.fbmod/.zip) on first use
│   └─ ...                   # Heavy mods (download on demand)
├─ data/
│   ├─ webview/              # WebView2 user data (cache, settings)
│   ├─ update-staging/       # staged update files during self-update
│   └─ diagnostics/          # logs, crash dumps, etc.
└─ GAME_DATA_DIR/            # (created via junction) game data isolation
    ├─ profile/             # Frosty mod manager profile
    ├─ mods/                # extracted mod data
    └─ ...                 # game save/profile data
```

## Launch Manifest Schema  
Use `launch_manifest.json` (sidecar next to `lawnlauncher.exe`) to configure each launch. Example fields (JSON):  
```jsonc
{
  "mode": "Official",             // "Official", "GardenGate", "Cypress", or "Offline"
  "backend": null,                // "GardenGate" or "Cypress" (null if Official)
  "enableMapLoader": false,       // inject PvZ-GW-Map-Loader.dll
  "enableCameraTools": false,     // inject GW1-CameraTools.dll
  "args": [],                     // extra game args (e.g. ["-level","MansionE1","-Game.DefaultLayerInclusion","3,5"])
  "notes": ""                     // user annotation (ignored by loader)
}
```  
- **Mode:** Enum of launch mode.  
- **Backend:** Only one of `"GardenGate"` or `"Cypress"`.  
- **enableMapLoader/cameraTools:** Booleans to chain-load those DLLs.  
- **args:** List of valid command-line tokens (no absolute paths, no `../`; restrict to known safe flags).  
On **Official** mode, the launcher does not place any proxy DLL; it calls the game exec directly. On other modes, the launcher first ensures the proxy `dinput8.dll` is in place.

## Mod Management  
- **Local Mod List:** Maintain a simple JSON file (`mods-manifest.json`) with curated mod entries (ID, name, version, file format, size, hash, dependencies/conflicts). Do **not** use remote APIs (Nexus or GameBanana). No `nxm://` handler. No in-app mod discovery.  
- **Mod Assets Release:** Publish a GitHub Release (`mod-assets`) bundling all mod archives and tools. This release contains:  
  - **Core Pack (~21.6 MB total):** essential small mods (e.g. Faster Loading, Gestures, Night Maps, Performance Lighting, Debug Menu (default off), Unlock All Achievements (default off), etc.).  
  - **Third-Party Tools:** GardenGate.dll, cypress_GW1.dll, PvZ-GW-Map-Loader.dll, GW1-CameraTools.dll (only once per install).  
  - **Heavy Mods (Tier 2):** Graveyard Ops (~905 MB), UI Remastered (~230 MB), Fresh-Bloom (~137 MB + optional ~44 MB). Download these only when the user enables them. (If copyright/permission issues exist, host the release without the file and mark “local import only”.)  
  - No mods or assets in the app’s own repository; users enable mods via this manifest.  
- **Operations:** The launcher reads `mods-manifest.json` to populate a UI list. Users can import a local `.fbmod` or `.zip`, set enable/disable, and adjust load order. Show conflict warnings (e.g. *Performance Lighting* vs *Night Maps*). All conflicts are **warn-only**; user may still launch. Provide simple toggle and reorder in UI.  
- **Update Mechanism:** Use Tauri’s Updater in **app-only detached mode**. On launch or via menu, check GitHub Releases. If a new version exists, download `SHA256SUMS.txt` and binaries zip. Verify checksums. Unzip to `data/update-staging/` and then atomically replace the executables (`lawnlauncher.exe`, `dinput8.dll`, `gw1-frosty-worker.exe`) on next restart. Keep user data (`GAME_DATA_DIR`, `mod-assets`, `mods-manifest.json`) untouched. If the game crashes or updates fail, provide a “Roll back to previous version” button that restores old binaries.

## Mods Inventory (Select Entries)  
All mod IDs and names match Nexus/GameBanana records. Example manifest entries (non-fabricated IDs, sizes):  
```jsonc
{
  "mods": [
    {
      "id": 1,
      "name": "GW1 Faster Loading Times",
      "version": "1.0",
      "format": ".fbmod",
      "size": 39912,
      "sha256": "..."
    },
    {
      "id": 19,
      "name": "GW1 PrivatePlay (AI)",
      "version": "1.1",
      "format": ".fbmod",
      "size": 1100000,
      "sha256": "..."
    },
    {
      "id": 25,
      "name": "GW1 Cinematic Tools (CameraTools.dll)",
      "version": "1.3",
      "format": ".dll",
      "size": 8100000,
      "sha256": "..."
    }
    // ... other mod entries ...
  ]
}
```  
*Note:* Each entry lists official mod page ID, file format, byte size, SHA-256, and any conflict IDs or dependencies. For example, PrivatePlay warns: *requires MapLoader, conflict with Scuffed AI*. 

## CI, Testing, and QA  
- **GitHub Actions (Windows-latest only):** Use a pinned `rust-toolchain.toml`. Steps:  
  - `cargo fmt -- --check` and `cargo clippy -D warnings` on all crates.  
  - `cargo test` and `cargo nextest`.  
  - `cargo-deny` to catch unsafe licenses or vulnerabilities.  
  - **Package build:** `cargo xtask ci` to build all binaries in release mode. Zip the portable app. Ensure no installer is produced.  
  - **Isolation smoke test:** Use [tauri-driver](https://github.com/tauri-apps/tauri-driver) + WebDriverIO (or wdio-tauri plugin) to launch the built app. Smoke-check: UI loads, main window appears, and assert that no files are written under `%APPDATA%` or `%LOCALAPPDATA%`. (Any write should fail the test.)  
- **Linting/Formatting:** Include `.vscode/` workspace settings (recommended Rust + Tauri debugging, tasks). No Linux devcontainer.  
- **Dependency Control:** Dependabot on `rust` and `tauri` crates; review locked dependencies (`cargo-deny`). Do not include GitHub Copilot instructions or Nexus/Ghidra MCP files.  
- **End-to-End:** Manual tests on Windows 10/11. Verify: UI theme sync, WebView2 behavior, Frosty mod injection, GardenGate/Cypress launch, offline AI mode, and full update cycle (download, apply, rollback). 

## Signing and Distribution  
- **Code Signing:** Aim for SignPath Foundation signing of binaries. Submit final releases through Microsoft’s Windows Developer Submission Interface. Include a signed `SHA256SUMS.txt` (detached signature file) with each release.  
- **Updates:** Use the built-in Tauri updater (GitHub Releases) with these steps.  

## Agent & Developer Tooling  
- Include `AGENTS.md` and `GEMINI.md` as top-level docs. Provide a `.agents/` folder with rules (`.agents/rules/*.md`) and skills (`.agents/skills/*/SKILL.md`) per SignPath/Antigravity guidelines.  
- Use `rust-analyzer-mcp` and `@hypothesi/tauri-mcp-server` in development (behind `#[cfg(debug_assertions)]`). Add `mcp_config.json` referring to Google Antigravity (not Copilot). Include `Context7` and Microsoft Learn references.  
- **Editor configs:** Supply `.vscode/settings.json` and `.vscode/tasks.json` for workspace compilation and debugging ease. Do not rely on VS Code specific features for core functionality.  

## Release Pipeline  
1. **Tagging:** On release, create a GitHub Release. Attach signed `SHA256SUMS.txt` and portable ZIP. In release notes, list the versions of GardenGate, Cypress, MapLoader, and all mods (with nexus IDs).  
2. **Testing:** Use Windows 10 & 11 VMs. Ensure launcher functions without external internet (except updates).  
3. **Distribution:** Primary distribution is the portable ZIP. (No installer, no store package.) Document manual installation steps: unzip anywhere (e.g. `C:\LawnLauncher\`) and run.  

## Roadmap and Milestones  
- **Milestone Alpha (v0.1.0):** Basic launcher skeleton. Integrate Tauri+Svelte UI. Rust backend with `gw1-fbmod` and dummy proxy. Basic mod-manifest view.  
- **Milestone Beta (v0.5.0):** Implement full Frosty pipeline: build `gw1-frosty-worker.exe`. Implement the `dinput8.dll` proxy chain loader with GardenGate/Cypress load (no UI selection yet). Offline mode with Map Loader.  
- **Milestone RC (v0.9.0):** UI polish, tray icon, theming, Fluent tokens. Full mod management UI (enable/disable, import). Logging, diagnostics, vanilla rollback.  
- **Milestone 1.0:** Final testing, bugfixing, signing. Publish GPL source.  

## Risk Register & Pre-Implementation Verification  
- **Fresh-Bloom Format:** The Fresh-Bloom mod is ~136 MB `.zip` with an optional 44 MB folder. Verify whether it’s a valid Frosty `.fbmod` or requires special packaging. Do *not* assume it can be auto-downloaded; treat as require manual import if format is unknown.  
- **GardenGate/Cypress Rights:** Confirm that redistributing GardenGate and Cypress DLLs in `mod-assets` complies with their licenses. If uncertain, only prompt user to download, or ship small bootstrap that downloads them.  
- **EA App Interaction:** Test that stopping `EABackgroundService.exe` does not break the EA App or game launch (service ACLs may require elevation). If it does, document a fallback warning.  
- **DInput Proxy Exports:** Validate that the Rust `dinput8.dll` proxy correctly forwards all required DirectInput functions. Use dependency walker to confirm no missing exports.  
- **Launch Flow:** Verify game launch sequences: Official mode (no proxy), GardenGate/Cypress mode, offline mode. Check logs to ensure the correct DLLs are injected per `launch_manifest.json`.  
- **WebView2 Directory:** Confirm that `webview.dataDirectory` indeed isolates cache to the app folder. (Test cleanup: delete data directory, verify recreation.)  
- **Memory Target:** Measure post-launch memory of WebView2 (~should be <10 MB).  
- **Tauri Version:** Ensure all used plugins and APIs work with Tauri ≥2.13. If a plugin lags, update or patch it.  
- **Agent Integration:** Verify that MCP tooling (rust-analyzer-mcp, tauri-mcp-server) do not expose secrets and are development-only.  
- **CI Environment:** Run full workflow on the `windows-latest` VM image to catch any platform-specific issues (e.g. missing runtimes, default fonts).  

No other designs (NWG, network browser, mod APIs, Linux support) remain in scope. Implementation must faithfully follow this blueprint.

**Sources:** Verified from official repos/docs and Nexus mod pages as cited. Unverified claims are flagged above as “verify” items.