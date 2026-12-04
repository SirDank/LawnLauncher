# LawnLauncher — Architecture & Design Decisions

Locked-in decisions synthesized from `docs/research/chat-gpt-deep-research-report.md` and `docs/research/gemini-neon-deep-research.txt`.

## 1. Identity, Licensing & Distribution
- **Project Name**: `LawnLauncher` (keep repo, branding, and binary name `lawnlauncher.exe` / `lawnlauncher`).
- **Repository License**: `GPL-3.0` (replacing current `MIT` `LICENSE` — aligns cleanly with FrostyToolsuite, GardenGate, and Cypress GPL-3.0 code/sidecars, avoids "combined work" license friction when shipping in one portable ZIP, and satisfies SignPath Foundation OSS signing rules; upstream copyright notices must remain intact).
- **Mod Packaging & Hosting**: **Zero mod binaries in Git repo** (no Git LFS). Maintain `mods-manifest.json` (metadata, SHA-256 hashes, guardrails, release URLs) pointing to a standing **`mod-assets` GitHub Release** (up to 2 GB/asset). App release ZIP stays tiny (~15–20 MB) and never re-bundles 1.3 GB of mods. *(Bonus: keeps the signed app release free of 3rd-party mod assets for SignPath compatibility).*

## 2. UI Stack & Portable Windows Experience
- **UI Framework**: `Tauri v2 (>= 2.13)` + `Svelte 5` + `TypeScript` (leaner JS bundle & lower heap than React; avoids `wry` COM drag-and-drop leak fixed in `>= 2.13`).
- **UI Navigation & Profile Binding**: 4-tab Fluent sidebar (`Play`, `Mods`, `Diagnostics`, `Settings`) with **Per-Mode Default Profile binding** (switching between `Official EA`, `Offline AI`, `GardenGate`, and `Cypress` auto-selects that mode's last-used profile while remaining manually overridable).
- **Native Windows 11 Look**: OS-decorated window with `window-vibrancy` Mica (`apply_mica()`), **Tailwind CSS v4 + Fluent 2 CSS design tokens** (`Common_themeresources_any.xaml` colors), `Segoe UI Variable` font (no external webfonts), live Windows accent/dark-light theme sync via `windows-rs`, native Win32 dialogs (`tauri-plugin-dialog`), and browser shortcut/context-menu suppression.
- **Game-Launch Memory Policy**: Minimize to system tray on game launch and destroy/low-memory-drop the WebView2 window so background RAM stays `< 10 MB` during gameplay.
- **WebView2 & Data Isolation**: Pass `portable_root/data/webview/` to `WebviewWindowBuilder::data_directory(...)` (zero `%LOCALAPPDATA%` writes); check optional sibling `runtime/webview2/` (`WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`) for air-gapped Fixed-Version support; if Evergreen WebView2 is absent on Windows 10, show a Win32 `MessageBoxW` offering 1-click `winget install -e --id Microsoft.EdgeWebView2Runtime`.

## 3. Core Architecture, Frosty & Launch Pipeline
- **Frosty Mod Pipeline**: Hybrid — use a fast native Rust `.fbmod` header/metadata/conflict inspector (`crates/gw1-fbmod`, supporting **both `.fbmod` format v4 and v5** headers targeting `PVZ.Main_Win64_Retail`) for UI & pre-launch checks, paired with a stripped headless `.NET Framework 4.8` sidecar (`gw1-frosty-worker.exe` using FrostyToolsuite + the writable community GW1 profile) for reliable Day-1 `ModData` compilation (zero runtime install on Win10/11; skips risky full Frostbite compiler rewrite).
- **DLL Injection & Collision Resolution**: Build a custom Rust `dinput8.dll` proxy chain-loader (`crates/gw1-dinput8-proxy`) forwarding `DirectInput8Create` to `System32\dinput8.dll` and reading a per-launch `launch_manifest.json` to deterministically chain-load the active server DLL (`Cypress` or `GardenGate`, mutually exclusive) alongside companion DLLs (`PvZ-GW-Map-Loader.dll`, `GW1-CameraTools.dll`). Staged out completely on Official EA launches.
- **EA App & ModData Deployment (No FrostyFix / Minimal UAC)**:
  - *Private / Offline launches*: spawn `PVZ.Main_Win64_Retail.exe` directly with `-dataPath` and process-local `GAME_DATA_DIR` (**0-UAC**, never touches `EABackgroundService`).
  - *Official EA Vanilla launches*: direct EA App launch (**0-UAC**, zero hooks, zero `GAME_DATA_DIR`).
  - *Official EA Modded launches*: launcher always runs unprivileged; try unprivileged `HKCU` `GAME_DATA_DIR` + `EADesktop.exe` cycle first, and prompt UAC **on-demand only** if `EABackgroundService` needs restarting. Write `data/session_guard.json` crash-recovery sentinel and clean up immediately on exit or next boot.
  - *Directory mirroring*: use unprivileged **NTFS Directory Junctions** (never `CreateSymbolicLink` requiring UAC/Dev Mode); compiled `ModData` lives at `<GameDir>\ModData\<Profile>` (Frosty standard; cleaned by Panic Vanilla Reset).
  - *Game Discovery*: EA App / Origin Registry + custom path picker + VC++ Redistributable preflight check (note: GW1 never released on Steam).
  - *Portable Folder Layout & Guard*: Use `tools/` (proxy, Frosty worker, downloaded DLLs), `mods/{core,heavy,local}/`, `profiles/`, `data/{app.db,config.toml,session_guard.json,webview,update-staging,logs}/`, and optional `runtime/webview2/`. Warn/forbid placing LawnLauncher inside read-only UAC-protected directories like `%ProgramFiles%`.

## 4. Game Modes, Private Servers & Guardrails
- **Safety Guardrails**: **Warn-only with explicit confirmation modal ("Launch anyway")** — detect and clearly warn on asset/lighting conflicts, known mod bugs (e.g. `OPS_EXPANDED_NEXUS` Golden Garden crash), and Official EA risk/MP-lock mods (`GW2 Abilities`, `PrivatePlay`, `Scuffed AI`, DLL tools), while letting power users override.
- **Private Servers & Offline Modes**:
  - **No Server Browser / Master / Relay / SideChannel**: Drop all server-list UI, master-server polling, NAT-bypass relay clients, and Cypress SideChannel TCP console integration (`gw1-servers` reduced to local launch/config only).
  - **Supported DLL Backends (via Rust `dinput8.dll` proxy)**: Support **both `GardenGate` and `Cypress` DLLs** (mutually exclusive) for local/host/direct-IP launch, plus companion DLLs (`PvZ-GW-Map-Loader.dll`, `GW1-CameraTools.dll`). Provide a clean Role + Direct-IP/Port launcher card synced strictly to GardenGate/Cypress's verified upstream config/CLI formats, leaving advanced playlist tuning to their built-in in-game overlays.
  - **Offline PrivatePlay (AI)**: Automate `PvZ-GW-Map-Loader.dll` injection, `-level` / `-Game.DefaultLayerInclusion` launch args (defaulting to verified `Levels/Level_FE_Hub/Level_FE_Hub` + `GameMode`, plus an in-launcher Map & Mode preset dropdown populated strictly from verified IDs in `natv1337/PvZ-GW-Map-Loader`), and surface a concise `INSERT` / "enter Garden Ops lobby first" reminder.

## 5. Mod Management UX, Hosting & Self-Updater
- **No Mod Browser / External Downloader**: Drop GameBanana API v11, Nexus Mods API, and `nxm://` URI handler (`gw1-catalog` replaced by a local-first mod manager + asset manifest fetcher).
- **Simple Local Mod List & Import**: Display curated + user-imported mods in one clean list with enable/disable toggles, profiles, load order, and conflict/bug warnings. Support `.fbmod` and `.zip` natively in Rust, with best-effort Windows `tar.exe` extraction fallback for local `.rar`/`.7z` archives (while `mod-assets` hosts unpacked `.fbmod`/`.zip` only).
- **Auto-Download Once If Missing (`SirDank/LawnLauncher` `mod-assets`)**: Non-blocking first-run fetch — UI opens immediately, auto-downloads Core Pack (~21.6 MB) + 3rd-party DLL tools (`GardenGate`, `Cypress`, `PvZ-GW-Map-Loader`, `GW1-CameraTools`) once in a background Fluent progress banner with SHA-256 verification and retry (never blocking Official EA or local-import use when offline); Tier 2 heavy mods (`Graveyard Ops` 905 MB, `UI Remastered` 268 MB unpacked / ~231 MB archived, `Fresh-Bloom` 177.6 MB unpacked `.fbmod` / ~136.7 MB `.rar`) download once on user enable.
- **Atomic App-Only Self-Updater & Rollback**: Pure-Rust `gw1-assets` updater (do **not** use `tauri-plugin-updater`) querying `v*.*.*` GitHub Releases, verifying `SHA256SUMS.txt`, staging the tiny app ZIP in `data/update-staging/`, backing up previous App-Owned binaries (`*.bak`) for 1-click app-version rollback, and running a detached swapper that updates `lawnlauncher.exe`, `dinput8.dll`, `gw1-frosty-worker.exe`, and `mods-manifest.json` while preserving `mods/`, `profiles/`, and `data/`.

## 6. Code Signing & SmartScreen Mitigation
- **Primary Signing Path**: Target **SignPath Foundation** (free OSS HSM-backed OV signing inside GitHub Actions; requires public repo, release history, Code of Conduct, and keeping 3rd-party game-hooking DLLs & mods in `mod-assets` outside the signed app ZIP).
- **Mandatory Companion**: Proactive **Microsoft WDSI** developer portal submission on every release + `SHA256SUMS.txt` alongside release assets.

## 7. Agentic Dev Workflow, CI & Testing
- **Target AI Tools**: **Google Antigravity** + **Google AI Studio** (drop VS Code Copilot-only `.github/copilot-instructions.md` and `.vscode/mcp.json` assumptions). Use Antigravity-native workspace discovery: `AGENTS.md` / `GEMINI.md`, `.agents/rules/*.md`, `.agents/skills/*/SKILL.md`, and `.agents/mcp_config.json`.
- **MCP Stack**: `rust-analyzer-mcp`, `@hypothesi/tauri-mcp-server` (strictly `#[cfg(debug_assertions)]` dev-only), `context7`, and `microsoftLearn` (drop `nexus-mods-mcp` and `GhidraMCP`).
- **CI, Verification & Tooling**: `windows-latest` runner only (skip Linux `devcontainer.json`), orchestrated by `crates/xtask` (`ci`, `package-portable`, `verify-portable-isolation`), enforcing `rust-toolchain.toml`, `cargo fmt --check`, `cargo clippy -D warnings`, `cargo nextest`, `cargo-deny`, and a **WebdriverIO + `tauri-driver` smoke test** asserting zero `%APPDATA%`/`%LOCALAPPDATA%` writes. Include `.vscode/` debug launch/task configs as optional editor conveniences.

## 8. Scope Boundaries, Diagnostics & Roadmap
- **Strict GW1-Only Scope**: No speculative GW2/BfN game-plugin abstraction and no multi-instance P2P launcher hacks (YAGNI).
- **Curated Mod Seed Scope**: Prioritize **gameplay-impacting & essential QoL/diagnostic mods** (`Faster Loading Times`, `PrivatePlay with AI`, `PvZ-GW-Map-Loader`, `GW1 Cinematic Tools`, `Night Maps`, `Gestures Without Restriction`, `OPS_EXPANDED_NEXUS`, `Performance Lighting`, `Global Matchmaking`, `GW2 Abilities in GW1`, `GW1 Scuffed AI Mod`, `Graveyard Ops`, `UI Remastered`, `Fresh-Bloom` [verified `.fbmod` v5 — zero ReShade needed], and `Did My Mods Load` / essential QoL HUD fixes like `Ultrawide Hud Fix`). Keep cheat/save-mutator utilities (`Debug Menu`, `Unlock All Achievements`) strictly opt-in / Default OFF.
- **Diagnostics & Crash Rollback**: Include a Diagnostics/Health Check view (EA App/GW1 path validation, VC++ Redist check, clean `GAME_DATA_DIR` & `dinput8.dll` state check, copyable diagnostic logs, `Export Diagnostics ZIP`) plus automatic **LKG Crash Rollback** (45s stability snapshot) and **Panic Vanilla Reset**.

## 9. Verified Local Fixture Data (`tmp/`, gitignored)
Direct inspection of `D:\BigBoi\Github\LawnLauncher\tmp\` confirmed exact binary metadata (do not commit `tmp/`):
- `FreshBloom.fbmod` (from `Fresh-Bloom-13-1-0-4-1748881733.rar`): **valid Frosty `.fbmod` v5** (`FROSTY\x00\x01`, `PVZ.Main_Win64_Retail`), `186,272,419` bytes (`143,390,778` bytes `.rar`), SHA-256 `f6da334a9ddd0d30c9162c1b96688c179c3cd709e7495e76ae7ebf33d54b986f`. **ReShade staging is NOT needed.**
- `UI Remastered v1.0F.fbmod` (from `UI Remastered-46-1-0F-1772345137.zip`): **valid Frosty `.fbmod` v4** (`FROSTY\x00\x01`, `PVZ.Main_Win64_Retail`), `281,505,714` bytes (`242,004,393` bytes `.zip`), SHA-256 `42741b64b3cc71a1c6eca7612edb35a3f150343d726f9cb6c6e430a4ac96efb5`.
- `PrivatePlayGW1.fbmod` (from `GW1PrivatePlay 1.1-19-1-1-1750687584.zip`): **valid Frosty `.fbmod` v5**, `1,721,131` bytes (`1,165,009` bytes `.zip`), SHA-256 `e2a8b49890ac3f835da690978fc432aaced9c19f8499e1a4250f9cf63ec193e0`.
- `GW1_fasterloadingtimes.fbmod` (from `GW1 Faster Loading Times-1-1-0-1724708878.zip`): **valid Frosty `.fbmod` v5**, `43,541` bytes (`40,336` bytes `.zip`), SHA-256 `f8d8efcc0cf9123764360cf0ec4ebd8af5c554faef0a61335b90a2b5d5b82adf`.
- *Remaining pre-staging checks (not yet on disk in `tmp/`)*: `Performance Lighting` (`#20`), `GW2 Abilities in GW1` (`v3.0`), `GW1 Scuffed AI Mod` (`#33`), `OPS_EXPANDED_NEXUS` (`#70`), and upstream `GardenGate_GW1.dll` / `Cypress_GW1.dll` exact binaries & config schemas.

## 10. Canonical Handoff for Google AI Studio / Neon
When starting implementation, treat **`docs/DECISIONS.md` as authoritative** and **`docs/research/gemini-neon-deep-research.txt` as the primary structural blueprint** (`crates/*`, `sidecars/gw1-frosty-worker`, `apps/desktop`, `.agents/*`, CI workflows), applying these resolved overrides over both research drafts:
1. Ignore ChatGPT draft inaccuracies (`%ProgramFiles%` install path, `LawnLauncher/GAME_DATA_DIR/` folder layout, `tauri-plugin-updater`, keeping `EABackgroundService` stopped for an entire session, and guessed map args `"MansionE1"` / `"3,5"`).
2. `EABackgroundService` UAC rule: Private/Offline and Official Vanilla launches are **0-UAC**; Official EA Modded tries unprivileged `HKCU` `GAME_DATA_DIR` + `EADesktop.exe` restart first, escalating to on-demand UAC only if `EABackgroundService` restart is needed.
3. Compiled `ModData` lives at `<GameDir>\ModData\<Profile>`; launcher uses `tools/`, `mods/{core,heavy,local}/`, `profiles/`, `data/`.
4. `crates/gw1-fbmod` MUST parse both **`.fbmod` v4 and v5** headers; `gw1-assets` handles `.fbmod` + native `.zip` + optional Windows `tar.exe` fallback for local `.rar`/`.7z`.
5. `Offline AI` mode includes an in-launcher Map & Mode preset dropdown backed strictly by verified IDs extracted from `natv1337/PvZ-GW-Map-Loader`.
6. `GardenGate` & `Cypress` launcher cards emit strictly verified upstream config/CLI formats (verify upstream repos before adding config keys).
7. App self-updater keeps `*.bak` rollback alongside LKG 45s mod-profile rollback.
