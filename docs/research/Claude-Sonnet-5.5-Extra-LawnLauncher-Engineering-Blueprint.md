# LawnLauncher — Engineering Blueprint

| Field | Value |
|---|---|
| Product | LawnLauncher (`lawnlauncher.exe`) — Windows-only portable mod manager and launcher for Plants vs. Zombies: Garden Warfare 1 (`PVZ.Main_Win64_Retail.exe`) |
| Revision date | 2026-12-05 |
| Authority | `docs/DECISIONS.md` overrides this document on any conflict. This document replaces both earlier research drafts. |
| Repository | `SirDank/LawnLauncher`, GPL-3.0 |
| Audience | Google Antigravity agents, Google AI Studio (Neon), human maintainers |

Evidence labels used throughout:

| Label | Meaning |
|---|---|
| **[D]** | Locked in `docs/DECISIONS.md`. |
| **[F]** | Verified by direct inspection of a local fixture (`tmp/`, DECISIONS §9). |
| **[V]** | Verified against a primary source during the 2026-12-05 research pass. URL in §13. |
| **[R]** | Reported by an earlier research draft. Not independently verified. Treat as a claim to check. |
| **[U]** | Uncertain. No evidence either way. |

Units: every "MB" figure in the earlier drafts and in DECISIONS prose is **MiB** (1 MiB = 1,048,576 B). This document gives exact bytes and labels units.

---

## 0. Status and handoff

- Development has started. The Pre-M0 baseline is committed **[D]**: `README.md`, `LICENSE` (GPL-3.0), `CODE_OF_CONDUCT.md`, `.gitignore`, `.gitattributes`, `rust-toolchain.toml`, `.github/` templates (`CODEOWNERS`, `ISSUE_TEMPLATE/`, `PULL_REQUEST_TEMPLATE.md`), `AGENTS.md`, `.agents/plugins/lawnlauncher/`.
- State of the working tree beyond that baseline: **[U]**. First action for any agent: diff the working tree against the workspace map in §3.3 and the folder layout in §6.2. Do not recreate files that exist.
- Delete on sight if present in the tree: `crates/gw1-servers`, `crates/gw1-catalog`, any server-browser or master-server UI, any relay/NAT client, any Cypress SideChannel client, any GameBanana/Nexus client, any `nxm://` registry handler, any Git LFS configuration, any `tauri-plugin-updater` usage, any `.github/copilot-instructions.md`, any `.vscode/mcp.json`, any Linux `devcontainer.json`. Surviving functions of the first two crates move into `gw1-launcher` and `gw1-assets` respectively **[D]**.
- Milestone M0 starts on top of the baseline **[D]**. Milestone gates that depend on open verification items are listed in §12.

---

## 1. Product definition and locked scope

| Axis | Locked specification |
|---|---|
| Identity | `LawnLauncher`, binary `lawnlauncher.exe`. Strictly GW1. GW1 never shipped on Steam **[D]**. |
| License | GPL-3.0. Upstream copyright notices in any reused code stay intact **[D]**. |
| Shell | Tauri v2 (`>= 2.13`) + Svelte 5 + TypeScript. OS-decorated window. `window-vibrancy` Mica. Tailwind CSS v4 with Fluent 2 CSS tokens. `Segoe UI Variable`. Live accent and light/dark sync. |
| Portability | Portable ZIP only. `bundle.active = false`. No installers. Zero writes to `%APPDATA%` / `%LOCALAPPDATA%`. |
| Core | Rust Cargo workspace. |
| Mod compilation | Hybrid Frosty: native Rust `.fbmod` v4/v5 inspector plus headless `.NET Framework 4.8` sidecar `gw1-frosty-worker.exe` using a writable community GW1 profile. |
| Injection | Custom Rust `dinput8.dll` proxy chain-loader driven by `launch_manifest.json`. |
| Launch modes | Four: `Official EA`, `Offline AI`, `GardenGate`, `Cypress`. GardenGate and Cypress are mutually exclusive. |
| Removed | Server browser UI, master-server polling, NAT relay, Cypress SideChannel TCP console, GameBanana API, Nexus API, `nxm://` handler, Git LFS, mod browser, GW2/BfN abstractions, multi-instance P2P launch. |
| Mod delivery | `mods-manifest.json` plus one standing GitHub Release tag `mod-assets`, local `.fbmod`/`.zip` import. No mod binaries in Git. |
| Updates | Pure-Rust, app-only, atomic self-updater in `gw1-assets`. |
| Guardrails | Warn-only. Every warning offers "Launch anyway". Nothing hard-blocks a launch. |
| Signing | SignPath Foundation, Microsoft WDSI submission, `SHA256SUMS.txt`. |
| Agent tooling | Google Antigravity + Google AI Studio. Root `AGENTS.md` plus `.agents/plugins/lawnlauncher/`. |
| CI | `windows-latest` only, orchestrated by `crates/xtask`. |

---

## 2. Blocking findings

These contradict or endanger locked decisions. They do not change the architecture; they gate specific milestones. Owner decision required.

### B-1. FrostyToolsuite is not GPL-3.0

- DECISIONS §1 and research draft #2 state FrostyToolsuite is GPL-3.0. **Contradicted.** The upstream `CadeEvs/FrostyToolsuite` README license section states the content, name, code, and assets are licensed under **Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)** **[V]**. The project wiki carries the same notice **[V]**.
- Consequences:
  1. NoDerivatives: a "stripped headless" worker built from Frosty sources is a modified work. Distributing it is not permitted under the stated license without permission from the rights holders.
  2. NonCommercial: constrains any monetized redistribution.
  3. CC BY-NC-ND is not an OSI-approved license. SignPath Foundation requires an OSI-approved license for all components, no proprietary/non-OSS components, and signing of the project's own binaries only **[V]**. A Frosty-derived `gw1-frosty-worker.exe` inside the signed ZIP jeopardizes eligibility.
  4. It is not combinable into a single GPL-3.0 work.
- The newer `FrostyToolsuite/FrostyToolsuite` repository is a .NET 8 / Avalonia rewrite, "in early development", with no release **[V]**. It is not the .NET Framework 4.8 code base the worker targets. Its license is **[U]**.
- The writable community GW1 profile (`Twig6943/FrostyToolsuiteGW1Linux`, Discord-distributed tools) has an unverified license and provenance **[U]**; the repository could not be fetched during research. A third-party Frosty documentation mirror lists GW1 as read-only support **[R]** (the mirror is not the official project). The Nexus mod page text supplied by the project owner states that the PvZ FB modding Discord's custom Frosty tools are required to use GW1 mods **[V]**.
- Required before M2: written permission from the Frosty rights holders for the intended use, or a legal conclusion that a different packaging satisfies the license. Until then `gw1-fbmod` must be written clean-room from fixtures and observed file structure, not by transliterating Frosty source.
- The user's statement that agents may use sources without credit does not change third-party licenses.

### B-2. PvZ-GW-Map-Loader has no visible license

- The repository file listing shows no `LICENSE` file; the README lists only its dependencies (MinHook, Dear ImGui) **[V]**. Default copyright applies: no redistribution right is granted.
- `mod-assets` would redistribute `PvZ-GW-Map-Loader.dll` (293.0 KiB per draft **[R]**). Required before M4 publish: written permission from `natv1337`, or a source-build pipeline the maintainer permits.

### B-3. Mod redistribution rights are unverified

- `mod-assets` publicly redistributes Nexus Mods and GameBanana content. Nexus blocked automated access during research; permission terms per mod page are **[U]**.
- Required before M4 publish: record each mod's permission statement and evidence URL in the manifest (`redistribution` block, §8.4). A mod without recorded permission ships as "local import only" with no hosted asset.

### B-4. GardenGate and Cypress obligations

- Both are GPL-3.0 **[V]**. Redistributing their DLLs in `mod-assets` requires shipping the license text, preserving notices, and providing corresponding source (link to the exact upstream commit/tag).
- Cypress ships a `TOS.md` and EA-auth-based bans **[V]**. Read `TOS.md` before redistribution.

---

## 3. Architecture

### 3.1 Component diagram

```mermaid
flowchart TB
  subgraph UI["apps/desktop — Tauri v2 (>= 2.13) + Svelte 5 + TS"]
    SV["Svelte 5 runes UI<br/>Play · Mods · Diagnostics · Settings"]
    SH["Tauri shell + tray<br/>Mica · theme/accent sync<br/>WebView2 destroy/recreate<br/>data/webview isolation"]
    SV <-->|"IPC commands/events"| SH
  end

  subgraph CORE["crates/*"]
    GC["gw1-core<br/>SQLite · paths · profiles<br/>guardrails · LKG"]
    FB["gw1-fbmod<br/>.fbmod v4/v5 inspector"]
    FBR["gw1-frosty-bridge<br/>NDJSON runner · junctions<br/>build cache"]
    GL["gw1-launcher<br/>discovery · preflight · modes<br/>session guard · job object"]
    GA["gw1-assets<br/>manifest · mod-assets fetch<br/>import · self-updater"]
  end

  SH --> GC
  SH --> FB
  SH --> FBR
  SH --> GL
  SH --> GA

  subgraph RUN["Runtime targets"]
    FW["sidecars/gw1-frosty-worker<br/>.NET Framework 4.8"]
    PX["crates/gw1-dinput8-proxy<br/>x64 dinput8.dll"]
    GAME["PVZ.Main_Win64_Retail.exe"]
    EA["EADesktop.exe / EABackgroundService<br/>Official EA modded only"]
  end

  subgraph DLLS["Third-party DLLs (fetched from mod-assets)"]
    GG["GardenGate DLL (exclusive)"]
    CY["cypress_GW1.dll (exclusive)"]
    ML["PvZ-GW-Map-Loader.dll"]
    CT["GW1-CameraTools.dll"]
  end

  subgraph STORE["Portable root and GitHub"]
    ROOT["data/ · mods/ · tools/ · profiles/"]
    REL["Releases v*.*.*<br/>app ZIP + SHA256SUMS.txt"]
    MA["Release tag mod-assets<br/>Core Pack · heavy mods · DLLs"]
  end

  FBR -->|"stdin/stdout NDJSON"| FW
  FW -->|"ModData/&lt;Profile&gt;"| GAME
  GL -->|"stage dinput8.dll<br/>write launch_manifest.json"| PX
  GL -->|"cycle (modded Official EA)"| EA
  GL -->|"spawn + Job Object"| GAME
  PX --> GG
  PX --> CY
  PX --> ML
  PX --> CT
  PX -.->|"loaded by OS loader"| GAME
  GC <--> ROOT
  GA <--> ROOT
  GA <-->|"app update"| REL
  GA <-->|"Core auto · heavy on enable"| MA
```

### 3.2 Layering rules

1. `apps/desktop` contains no domain logic. It calls `crates/*` through typed Tauri commands.
2. `crates/*` compile and test headless on `windows-latest` against synthetic fixtures. No WebView2. No copyrighted GW1 files.
3. Dependency direction: `apps/desktop` → `gw1-launcher`, `gw1-assets`, `gw1-frosty-bridge`, `gw1-fbmod` → `gw1-core`. `gw1-core` depends on no other workspace crate. `gw1-dinput8-proxy` and `gw1-frosty-worker` depend on nothing in the workspace except a shared schema (`launch_manifest` types live in `gw1-core` and are mirrored by a minimal `no_std`-friendly copy inside the proxy; a test asserts schema equality).
4. No crate opens a network socket except `gw1-assets` (HTTPS to `github.com` / `api.github.com` only).
5. No crate writes outside `<AppRoot>` except: `<GameDir>` (staged `dinput8.dll`, `launch_manifest.json`, `ModData\`), and the temporary `GAME_DATA_DIR` value during Official EA modded sessions.

### 3.3 Workspace map

| Path | Target | Responsibility |
|---|---|---|
| `crates/gw1-core` | Rust lib | Shared domain types; SQLite persistence (`rusqlite`); executable-relative portable path resolver; profile and load-order model; warn-only guardrail engine; SHA-256 (`sha2`); LKG snapshots; `launch_manifest` and `mods-manifest` serde types. |
| `crates/gw1-fbmod` | Rust lib | Native `.fbmod` v4 and v5 header and metadata parser; embedded icon extraction; modified EBX/Res/Chunk asset enumeration; static asset-overlap conflict detection. |
| `crates/gw1-frosty-bridge` | Rust lib | Spawns `tools/gw1-frosty-worker.exe`; NDJSON protocol client; unprivileged NTFS Directory Junctions (`junction` crate); SHA-256 ModData build cache. |
| `crates/gw1-launcher` | Rust lib | GW1 discovery (EA App/Origin registry, picker); preflight (VC++ x64 redistributable, GW1 build version, foreign `dinput8.dll`); four launch modes; GardenGate/Cypress local/host/direct-IP configuration; Offline AI arguments; `launch_manifest.json` writer; RAII `GAME_DATA_DIR` + `EABackgroundService` session guard; Win32 Job Object watcher; Diagnostics; Crash Rollback; Panic Vanilla Reset. |
| `crates/gw1-assets` | Rust lib | `mods-manifest.json` loader; resumable HTTPS downloader with SHA-256; Core Pack and DLL auto-fetch; heavy-mod fetch on enable; local `.fbmod`/`.zip` import with Windows `tar.exe` fallback for local `.rar`/`.7z`; atomic app-only self-updater with `*.bak` rollback. |
| `crates/gw1-dinput8-proxy` | Rust cdylib, x64 | Builds `dinput8.dll`. Forwards DirectInput8 exports to `System32`. Reads `launch_manifest.json`. Verifies per-DLL SHA-256. Enforces GardenGate/Cypress exclusion. Chain-loads companions. |
| `crates/xtask` | Rust bin | `ci`, `build-sidecars`, `package-portable`, `verify-portable-isolation`, `gen-manifest`. |
| `sidecars/gw1-frosty-worker` | C# `net48` | Headless ModData compiler. Subject to gate B-1. |
| `apps/desktop` | Tauri v2 + Svelte 5 + TS | Presentation shell, tray controller, theme sync, WebView2 lifecycle. |
| `.agents/plugins/lawnlauncher/` | Antigravity plugin | `plugin.json`, `assets/logo.svg`, `mcp_config.json`, `rules/AGENTS.md`, `skills/*/SKILL.md` **[D]**. |

External crates (all to be confirmed at M0 against current releases, **[U]** for versions): `tauri` (`>= 2.13`), `tauri-plugin-dialog`, `window-vibrancy`, `windows` (windows-rs), `rusqlite` (bundled), `sha2`, `serde`, `serde_json`, `toml`, `thiserror`, `tracing`, `reqwest` (rustls) + `tokio`, `zip`, `junction`, `semver`.

### 3.4 Trust and integrity model

- `mods-manifest.json` ships inside the signed app ZIP. Its hashes are the trust anchor for everything fetched from `mod-assets`.
- The proxy's SHA-256 check of target DLLs guards against corruption and accidental file swaps. It is an integrity check, not a security boundary: any process with the user's privileges can rewrite both the manifest and the DLLs.
- Third-party DLLs and mods are never part of the signed artifact **[D]**.

---

## 4. Desktop shell (`apps/desktop`)

### 4.1 Tauri configuration

`tauri.conf.json` (production):

```jsonc
{
  "productName": "LawnLauncher",
  "identifier": "<reverse-dns-identifier>",   // fixed once; used by verify-portable-isolation
  "build": { "frontendDist": "../dist" },
  "app": {
    "windows": [],                             // window is created in Rust so data_directory can be set
    "withGlobalTauri": false,
    "security": { "csp": "default-src 'self'; style-src 'self' 'unsafe-inline'" }
  },
  "bundle": { "active": false }                // no .msi, no -setup.exe
}
```

- Build command: `tauri build --no-bundle` **[R]**. Output is the bare `lawnlauncher.exe`.
- A dev-only overlay config (`tauri.dev.conf.json`) sets `withGlobalTauri: true` for the MCP bridge (§10.4). It is never used by `xtask package-portable`.
- Frontend: Vite + Svelte 5 + TypeScript (strict) + Tailwind CSS v4. UI state lives in typed rune modules (`*.svelte.ts`) using `$state`, `$derived`, `$props`. Tauri `listen(...)` registrations live in `$effect` blocks that return the unlisten callback.
- Scripts: `check` (`svelte-check`), `test` (unit), `build`.

### 4.2 Window creation and portable data directory

At boot, before any WebView exists:

```rust
let root = std::env::current_exe()?.parent().unwrap().to_path_buf();   // <AppRoot>
let webview_data = root.join("data").join("webview");

// Optional Fixed Version runtime (air-gapped PCs):
let fixed = root.join("runtime").join("webview2");
if fixed.join("msedgewebview2.exe").exists() {
    // Must run before any thread starts (unsafe in Rust edition 2024).
    unsafe { std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", &fixed) };
}

let win = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
    .data_directory(webview_data)      // zero %LOCALAPPDATA% writes
    .decorations(true)                 // OS-drawn titlebar and caption buttons
    .transparent(true)                 // required for backdrop to show through [R]
    .build()?;
let _ = window_vibrancy::apply_mica(&win, None);   // Windows 11 only; ignore error on Windows 10
```

- The same builder is reused on window recreation after a game session (§4.6).
- Startup write probe: create and delete a temp file under `<AppRoot>\data`. If it fails, or `<AppRoot>` resolves inside `%ProgramFiles%` / `%ProgramFiles(x86)%` / `%SystemRoot%`, show a Win32 `MessageBoxW` explaining that LawnLauncher must live in a user-writable folder, then exit **[D]**.

### 4.3 Visual system

- Font stack, no external webfonts **[D]**:

```css
:root { font-family: "Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI", sans-serif; }
```

- Chrome: Mica backdrop and translucent sidebar. Dense lists (mod list, logs) render on solid surfaces; translucent Mica reduces legibility there.
- Shape language: control radius 4 px, overlay radius 8 px.
- Tokens: Tailwind v4 custom properties mapped to the color resources in Microsoft's `Common_themeresources_any.xaml` **[D]**. Values below come from draft #2 **[R]**; M1 task: diff every value against the XAML file and correct.

```css
:root[data-theme="light"] {
  --radius-control: 4px;  --radius-overlay: 8px;
  --bg-base: #f3f3f3;     --bg-panel: #f9f9f9;      --bg-card: #b3ffffff;  --bg-control: #ffffff;
  --fg-primary: rgb(0 0 0 / 89.41%);                --fg-secondary: rgb(0 0 0 / 61.96%);
  --border-control: rgb(0 0 0 / 5.88%);             --hover-subtle: rgb(0 0 0 / 3.53%);
  --status-critical: #c42b1c;
  --accent: var(--os-accent, #0078d4);
}
:root[data-theme="dark"] {
  --radius-control: 4px;  --radius-overlay: 8px;
  --bg-base: #202020;     --bg-panel: #282828;      --bg-card: #0dffffff;  --bg-control: rgb(255 255 255 / 6%);
  --fg-primary: #ffffff;                            --fg-secondary: rgb(255 255 255 / 78.6%);
  --border-control: rgb(255 255 255 / 7%);          --hover-subtle: rgb(255 255 255 / 6%);
  --status-critical: #ff99a4;
  --accent: var(--os-accent-light, #60cdff);
}
```

### 4.4 Live theme and accent sync

- Light/dark: `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme` (1 = light, 0 = dark).
- Accent: `HKCU\Software\Microsoft\Windows\DWM\AccentColor`, DWORD in `0xAABBGGRR` byte order. Unpack to `#RRGGBB`. Fallback `#0078D4`.
- Triggers: startup, `WM_SETTINGCHANGE`, and `RegNotifyChangeKeyValue` on both keys.
- Rust computes accessible hover/pressed variants (contrast-checked against `--bg-base`) and emits `theme://changed` with `{ theme, accent, accentHover, accentPressed }`. Svelte sets `data-theme` and CSS variables. No reload.

### 4.5 Navigation and IPC contract

Four-tab Fluent sidebar **[D]**: `Play`, `Mods`, `Diagnostics`, `Settings`. A top command bar hosts mode-specific actions. No Win32 menu bar.

Per-Mode Default Profile binding **[D]**: switching among `Official EA`, `Offline AI`, `GardenGate`, `Cypress` selects that mode's last-used profile. The user can override per launch. Bindings persist in `app.db` (`mode_bindings`).

Proposed IPC surface (typed in `apps/desktop/src/lib/ipc.ts`, mirrored by `#[tauri::command]` functions; all fallible commands return `Result<T, IpcError>` with a stable `code` enum):

| Commands | Purpose |
|---|---|
| `get_app_state`, `get_settings`, `set_settings` | Boot state, `config.toml` |
| `list_mods`, `set_mod_enabled`, `reorder_mods`, `import_mod`, `remove_local_mod` | Local mod list |
| `list_profiles`, `save_profile`, `delete_profile`, `bind_mode_profile` | Profiles |
| `preflight`, `evaluate_guardrails`, `launch`, `cancel_launch` | Play tab |
| `fetch_assets`, `cancel_fetch` | `mod-assets` downloads |
| `run_diagnostics`, `export_diagnostics_zip`, `rollback_lkg`, `panic_vanilla_reset` | Diagnostics |
| `check_app_update`, `apply_app_update`, `rollback_app` | Updater |

| Events | Payload |
|---|---|
| `theme://changed` | theme + accent set |
| `frosty://progress` | `{ requestId, phase, done, total, message }` |
| `assets://progress` | `{ assetId, bytes, total, state }` |
| `launch://state` | `{ sessionId, mode, state }` |
| `guard://warning` | guardrail findings (§8.7) |

### 4.6 Tray and WebView2 memory-drop on game launch

Goal: after GW1 starts, only the Rust core and tray icon remain resident. Target working set under 10 MiB **[D]**; the figure is a target, not a verified result **[U]** — measure (§11.3).

State machine: `Idle → Preflight → Building → Launching → Playing → Cleanup → Idle`.

1. Before spawn: persist UI state in `gw1-core`; set tray tooltip (`LawnLauncher — Playing GW1 (<mode>)`); call `window.destroy()`. WebView2 child processes exit with the last view.
2. During `Playing`: only the Rust process runs. It holds the Job Object / process handle and, for modded Official EA, the RAII session guard.
3. Keep the process alive while no window exists:

```rust
.run(|app, event| {
    if let tauri::RunEvent::ExitRequested { code, api, .. } = event {
        if code.is_none() && app.state::<AppLifecycle>().should_stay_resident() {
            api.prevent_exit();
        }
    }
});
```

4. On game exit or tray click: run cleanup, evaluate LKG (§9.2), recreate the window with the §4.2 builder (same `data_directory`), reapply Mica, restore UI state. Tray menu: `Show`, `Panic Vanilla Reset`, `Quit` (`Quit` during `Playing` asks for confirmation; it never kills the game).

### 4.7 Runtime bootstrap (before Tauri init)

Order **[D]**:

1. `<AppRoot>\runtime\webview2\` present with `msedgewebview2.exe` → set `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`, continue.
2. Evergreen runtime present (documented WebView2 detection via the EdgeUpdate `Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` `pv` registry value, machine or user hive) → continue. Verify at M0.
3. Neither: pure Win32 `MessageBoxW` (no WebView) offering `winget install -e --id Microsoft.EdgeWebView2Runtime`. Yes → run it in a visible console, re-check, continue. No → exit.

Windows 11 and updated Windows 10 normally include the Evergreen runtime **[R]**. `winget.exe` availability on older Windows 10 builds is **[U]**; if `winget.exe` does not resolve, the dialog states that and names the manual runtime download.

### 4.8 Shell ergonomics

Suppress browser behaviors: default context menu, `Ctrl+R`, `Ctrl+P`, `F5`, `F12` (release builds), drag-drop navigation, non-input text selection. File and folder pickers use `tauri-plugin-dialog` (native Win32). Drag-drop of `.fbmod`/`.zip` onto the Mods tab calls `import_mod`.

---

## 5. Launch pipeline (`gw1-launcher`)

### 5.1 Game discovery

Order: `config.toml` `game_dir` → EA App install metadata **[U]** → legacy Origin uninstall key `HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{A5AC7D7B-C1D5-4AF9-8829-993DA335BE1B}` **[R]** → manual folder picker **[D]**. No Steam. No drive scan. Accept a directory only if it contains an x64 `PVZ.Main_Win64_Retail.exe`.

### 5.2 Preflight (all modes)

| Check | Failure result |
|---|---|
| GW1 exe present, x64 PE | Block Play tab, open picker |
| GW1 build version (PE file-version resource) vs. Cypress-supported `v1.0.3.0` **[V]** | Warning when Cypress selected |
| x64 VC++ Redistributable DLLs (`vcruntime140.dll`, `msvcp140.dll`) **[R]** | Warning with link |
| Foreign `dinput8.dll` in `<GameDir>` (hash not equal to `tools/dinput8.dll`) | Warning; "Resolve automatically" renames it to `dinput8.dll.ll-bak`; restored on Panic Reset |
| Leftover `launch_manifest.json` or `data/session_guard.json` | Boot-recovery path (§9.1) |
| `GAME_DATA_DIR` present in `HKCU\Environment`, machine environment, or process environment outside a LawnLauncher session | Warning; one-click clear |
| `<AppRoot>\data` writable; NTFS junction create/delete test in `<GameDir>` parent | Block launch, explain |
| Worker present and `--self-test` passes | Block compiled-mod launches only |

All findings feed the guardrail engine (§8.7). Nothing here stops the user from choosing "Launch anyway" except missing physical prerequisites (no exe, no write access).

### 5.3 Modes

| Mode | `dinput8.dll` proxy | ModData delivery | Environment | Elevation |
|---|---|---|---|---|
| **Official EA — vanilla** | Never staged | None | None. No `GAME_DATA_DIR` | None. Direct EA App launch **[D]** |
| **Official EA — modded** | Never staged | `<GameDir>\ModData\<Profile>` | Unprivileged `HKCU` `GAME_DATA_DIR` + `EADesktop.exe` cycle; RAII guard | UAC on demand, only if `EABackgroundService` must be restarted **[D]** |
| **Offline AI** | Staged: `PvZ-GW-Map-Loader.dll` (+ optional `GW1-CameraTools.dll`) | `-dataPath <GameDir>\ModData\<Profile>` | Process-local `GAME_DATA_DIR` | None. Never touches `EABackgroundService` **[D]** |
| **GardenGate** | Staged: GardenGate DLL (+ optional companions) | same as Offline AI | same | None |
| **Cypress** | Staged: `cypress_GW1.dll` (+ optional companions) | same | same | None |

A profile with no enabled mods makes `Official EA` vanilla; with any enabled mod it is modded. The UI shows the derived state.

### 5.4 Private and offline launch sequence

1. Preflight and guardrail dialog (§8.7).
2. Ensure ModData: ask `gw1-frosty-bridge` to build `<GameDir>\ModData\<Profile>`; fingerprint hit skips the build (§7.3).
3. Stage `tools/dinput8.dll` to `<GameDir>\dinput8.dll` (back up a foreign file first if "Resolve automatically" was chosen).
4. Write `<GameDir>\launch_manifest.json` atomically (temp file + rename) (§7.5).
5. Write `data/session_guard.json` with state `armed` and every mutation performed so far (§5.5).
6. Destroy the WebView (§4.6).
7. Spawn `PVZ.Main_Win64_Retail.exe` with working directory `<GameDir>`, arguments `-dataPath "<GameDir>\ModData\<Profile>"` plus mode arguments, and a process-local `GAME_DATA_DIR`. Assign to a Win32 Job Object (tracking only; no kill-on-close).
8. Wait on the process handle. Record exit code and runtime.
9. Cleanup: delete `launch_manifest.json`, remove staged `dinput8.dll`, restore any `dinput8.dll.ll-bak`, delete the session guard.
10. LKG evaluation, recreate window.

### 5.5 Official EA modded: RAII session and recovery

Launcher always runs unprivileged **[D]**.

1. Preflight; compile ModData as in §5.4 step 2.
2. Write `data/session_guard.json` (state `armed`) **before** any mutation.
3. Read the existing `HKCU\Environment\GAME_DATA_DIR` (if any; record in `previous`). Set it to the ModData path. Broadcast `WM_SETTINGCHANGE` (`"Environment"`).
4. Cycle `EADesktop.exe` (stop, start). If the game still launches without mods, the service layer needs a restart: run `lawnlauncher.exe --elevated-service-cycle` through `ShellExecuteExW` with verb `runas`. That helper only stops/starts `EABackgroundService` and exits; the main process stays unprivileged. UAC appears only on this path **[D]**.
5. Launch the game through the EA App. The game is not our child process: locate it by image name and path, open it with `SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION`, wait.
6. On exit: restore `GAME_DATA_DIR` to `previous` (delete the value if there was none), broadcast, restore `EABackgroundService` state recorded in the guard, delete the guard.

`data/session_guard.json`:

```json
{
  "schema_version": 1,
  "session_id": "20261205T101500Z-a1b2c3d4",
  "mode": "official_ea_modded",
  "state": "armed",
  "started_utc": "2026-12-05T10:15:00Z",
  "launcher_pid": 12345,
  "game_dir": "C:\\Games\\GW1",
  "mutations": {
    "gamedata_env_hkcu": { "set": "C:\\Games\\GW1\\ModData\\Default", "previous": null },
    "proxy_staged": false,
    "manifest_written": false,
    "foreign_dinput8_backed_up": false,
    "ea_service": { "cycled": true, "previous_state": "running" }
  }
}
```

`state` ∈ `armed | running | cleaning`. Recovery (§9.1) reverses each recorded mutation using the recorded `previous` values. The ChatGPT-draft behavior of keeping `EABackgroundService` stopped for an entire session is not used **[D]**.

### 5.6 Directory mirroring

- Compiled ModData lives at `<GameDir>\ModData\<Profile>` (Frosty standard). Panic Vanilla Reset deletes `<GameDir>\ModData\` **[D]**.
- Untouched `Data\` content is mirrored with **NTFS Directory Junctions** (`junction` crate / `FSCTL_SET_REPARSE_POINT`), never `CreateSymbolicLink`, which needs elevation or Developer Mode **[D]**.
- Preflight proves junction creation works on the volume. Junctions cannot cross volumes to non-local targets; if `<GameDir>` is on a non-NTFS volume the preflight fails with an explicit message.

### 5.7 Private-server backends

Two mutually exclusive backends, selected by mode **[D]**. There is no server browser, master server, relay, or SideChannel. The launcher card exposes `Role` and `Direct IP / Port`, mapped strictly to upstream-verified configuration or command-line formats.

- Verification sources (gate V-04, V-05): GardenGate `Docs/` and `Launcher/`; Cypress `Docs/` (hosting/joining/playlist guides) and `Server/Source/Examples/` (launch script templates) **[V]**.
- Rule: no config key or argument is emitted unless it is traced to a specific upstream file and commit, recorded in `profiles/servers/<backend>.schema.json` (`source_url`, `source_commit`). Unverified keys are not exposed.
- Advanced playlist and server tuning stays in the backends' in-game overlays **[D]**.
- Upstream facts: Cypress supports GW1 `v1.0.3.0`, installs as `dinput8.dll` via DirectInput hijack and hooks the engine with MinHook **[V]**; GardenGate lists dedicated server support, playlists, and built-in unlockers **[V]**. Cypress requiring an EA App/EA account is **[R]**.

### 5.8 Offline AI (PrivatePlay)

- Stages `PvZ-GW-Map-Loader.dll` through the proxy. Default arguments, verified per DECISIONS: `-level Levels/Level_FE_Hub/Level_FE_Hub -Game.DefaultLayerInclusion GameMode` **[D]**. The ChatGPT-draft arguments `"MansionE1"` and `"3,5"` are discarded **[D]**.
- Map & Mode preset dropdown: populated only from level and layer identifiers extracted from `natv1337/PvZ-GW-Map-Loader` source (gate V-07). Stored as `profiles/servers/offline-ai.presets.json` with `source_commit`.
- In-launcher reminder: press `INSERT` to toggle the loader UI **[V]**; enter a Garden Ops lobby first before loading other modes (Team Vanquish, Suburbination, Gardens & Graveyards are supported on all maps) **[V]**.
- Upstream README states that for offline use the DLL is injected after loading into a level started with `-level` and `-Game.DefaultLayerInclusion`, and that online use requires being host and not in the main menu **[V]**. Whether proxy chain-loading at process start or after a delay satisfies this is open (gate V-06).

### 5.9 Process monitoring and exit classification

- Private/offline: child process + Job Object.
- Official EA: image-name/path polling until the process appears (timeout 120 s), then handle wait.
- Abnormal exit: non-zero exit code, or exit before the 45 s stability window with a crash-class code. Abnormal exits arm the "Rollback to Last-Known-Good Profile" prompt (§9.2).

---

## 6. Portable layout and data model

### 6.1 Rules

1. Every mutable byte lives under `<AppRoot>` or `<GameDir>`. Zero writes to `%APPDATA%` and `%LOCALAPPDATA%`; no registry writes except the temporary `HKCU\Environment\GAME_DATA_DIR` of an Official EA modded session **[D]**.
2. `<AppRoot>` is `current_exe().parent()`.
3. App updates replace App-Owned paths only. User-Preserved paths are never touched by an update.

### 6.2 Folder layout

```
LawnLauncher/
├── lawnlauncher.exe              [App-Owned]  Tauri v2 + Rust (SignPath-signed)
├── mods-manifest.json            [App-Owned]  curated catalog, hashes, guardrails, asset URLs
├── LICENSE                       [App-Owned]  GPL-3.0
├── THIRD-PARTY-NOTICES.md        [App-Owned]  upstream notices and source links (gate B-4)
├── tools/
│   ├── dinput8.dll               [App-Owned]  Rust x64 proxy chain-loader
│   ├── gw1-frosty-worker.exe     [App-Owned]  .NET Framework 4.8 sidecar (gate B-1)
│   ├── <worker support assemblies>.dll  [App-Owned]  flat, beside the worker
│   ├── GardenGate DLL            [Fetched]    from mod-assets; file name per gate V-04
│   ├── cypress_GW1.dll           [Fetched]    from mod-assets
│   ├── PvZ-GW-Map-Loader.dll     [Fetched]    from mod-assets
│   └── GW1-CameraTools.dll       [Fetched]    from mod-assets
├── mods/
│   ├── core/                     [Fetched]    Core Pack .fbmod files
│   ├── heavy/                    [Fetched]    Tier 2 packs, downloaded on enable
│   └── local/                    [Preserved]  user-imported .fbmod/.zip
├── profiles/                     [Preserved]  profile JSON; servers/ holds backend configs and verified schemas
├── data/                         [Preserved]
│   ├── app.db                    SQLite
│   ├── config.toml               game_dir, preferences, theme override
│   ├── session_guard.json        crash-recovery journal (present only during sessions)
│   ├── webview/                  WebView2 user data
│   ├── update-staging/           self-update staging
│   └── logs/                     lawnlauncher.log, frosty-worker.log, dinput8-proxy.log
└── runtime/webview2/             [Optional, user-supplied] Fixed Version WebView2
```

Outside `<AppRoot>`: `<GameDir>\ModData\<Profile>\`, and during sessions `<GameDir>\dinput8.dll`, `<GameDir>\launch_manifest.json`.

`THIRD-PARTY-NOTICES.md` is an addition required by gate B-4; the worker's support assemblies are an addition required by the sidecar. Neither appears in DECISIONS.

### 6.3 Ownership

| Class | Paths | Updater behavior |
|---|---|---|
| App-Owned | `lawnlauncher.exe`, `tools/dinput8.dll`, `tools/gw1-frosty-worker.exe` + support assemblies, `mods-manifest.json`, `LICENSE`, `THIRD-PARTY-NOTICES.md` | Replaced atomically; previous copies kept as `*.bak` |
| Fetched | `tools/` third-party DLLs, `mods/core/`, `mods/heavy/` | Managed by `gw1-assets` against `mods-manifest.json` hashes; re-fetched if absent or mismatched |
| Preserved | `mods/local/`, `profiles/`, `data/` | Never touched |

### 6.4 SQLite (`data/app.db`)

`PRAGMA user_version` carries the schema version; migrations are forward-only and run at boot. Profiles are **not** stored here: `profiles/*.json` is authoritative so profiles survive database corruption and can be shared.

```sql
CREATE TABLE mods (
  id TEXT PRIMARY KEY, source TEXT NOT NULL CHECK (source IN ('catalog','local')),
  name TEXT, version TEXT, path TEXT NOT NULL, size_bytes INTEGER, sha256 TEXT,
  fbmod_format INTEGER, resources BLOB, mtime_ns INTEGER           -- cached ResourceSet for overlap detection
);
CREATE TABLE mode_bindings (mode TEXT PRIMARY KEY, profile_id TEXT NOT NULL);
CREATE TABLE build_cache   (profile_id TEXT PRIMARY KEY, fingerprint TEXT NOT NULL, built_utc TEXT, out_dir TEXT);
CREATE TABLE launches (
  id INTEGER PRIMARY KEY, session_id TEXT, mode TEXT, profile_id TEXT,
  started_utc TEXT, ended_utc TEXT, exit_code INTEGER, stable INTEGER, fingerprint TEXT
);
CREATE TABLE lkg_snapshots (profile_id TEXT PRIMARY KEY, taken_utc TEXT, mods_json TEXT NOT NULL, fingerprint TEXT);
```

### 6.5 Profile file (`profiles/<id>.json`)

```json
{
  "schema_version": 1,
  "id": "default",
  "name": "Default",
  "mods": [
    { "id": "gw1-faster-loading", "enabled": true },
    { "id": "pvz-gw1-night-maps", "enabled": false }
  ]
}
```

Array order is the load order passed to the worker. Which end wins on overlapping resources must be confirmed against Frosty behavior at M2 and then fixed in the UI wording **[U]**.

---

## 7. Hybrid Frosty pipeline and `dinput8.dll` proxy

### 7.1 `gw1-fbmod` — native `.fbmod` inspector

Purpose: instant metadata and conflict display without spawning .NET.

Requirements **[D]**:
- Parse **both v4 and v5** headers. Target game profile `PVZ.Main_Win64_Retail`.
- Read header magic (`FROSTY\0\x01`), format version, `gameProfile`, and the metadata set (title, author, version, category, description), the embedded icon, and the modified EBX / Res / Chunk resource lists.
- Do not read whole files. A 905 MiB pack must be inspected with bounded memory (target peak under 64 MiB).
- Clean-room: derive layout from fixtures and observed bytes (gate B-1). Header field offsets beyond the magic and the `gameProfile` string are not asserted here.

Sketch:

```rust
pub struct FbmodInfo {
    pub format_version: u32,                 // 4 | 5
    pub game_profile: String,                // "PVZ.Main_Win64_Retail"
    pub title: String, pub author: String, pub version: String,
    pub category: String, pub description: String,
    pub icon: Option<Vec<u8>>,
    pub resources: ResourceSet,
}
pub struct ResourceSet { pub ebx: BTreeSet<String>, pub res: BTreeSet<String>, pub chunks: BTreeSet<[u8; 16]> }
pub enum FbmodError { BadMagic, UnsupportedVersion(u32), WrongGame(String), Truncated, Io(std::io::Error) }

pub fn inspect(path: &Path) -> Result<FbmodInfo, FbmodError>;
pub fn overlap(a: &FbmodInfo, b: &FbmodInfo) -> Overlap;   // set intersections per resource class
```

Local fixtures **[F]** (gitignored `tmp/`; real-file tests are `#[ignore]` and run with `LAWNLAUNCHER_FIXTURES=tmp`):

| Fixture | Source archive | `.fbmod` | Bytes (`.fbmod`) | Bytes (archive) | SHA-256 (`.fbmod`) |
|---|---|---|---|---|---|
| `FreshBloom.fbmod` | `Fresh-Bloom-13-1-0-4-1748881733.rar` | v5 | 186,272,419 (177.64 MiB) | 143,390,778 (136.75 MiB) | `f6da334a9ddd0d30c9162c1b96688c179c3cd709e7495e76ae7ebf33d54b986f` |
| `UI Remastered v1.0F.fbmod` | `UI Remastered-46-1-0F-1772345137.zip` | v4 | 281,505,714 (268.46 MiB) | 242,004,393 (230.79 MiB) | `42741b64b3cc71a1c6eca7612edb35a3f150343d726f9cb6c6e430a4ac96efb5` |
| `PrivatePlayGW1.fbmod` | `GW1PrivatePlay 1.1-19-1-1-1750687584.zip` | v5 | 1,721,131 (1.64 MiB) | 1,165,009 (1.11 MiB) | `e2a8b49890ac3f835da690978fc432aaced9c19f8499e1a4250f9cf63ec193e0` |
| `GW1_fasterloadingtimes.fbmod` | `GW1 Faster Loading Times-1-1-0-1724708878.zip` | v5 | 43,541 (42.5 KiB) | 40,336 (39.4 KiB) | `f8d8efcc0cf9123764360cf0ec4ebd8af5c554faef0a61335b90a2b5d5b82adf` |

All four carry `PVZ.Main_Win64_Retail`. Fresh-Bloom is a real Frosty `.fbmod`; ReShade staging is not needed **[D]**.

CI uses synthetic v4 and v5 fixtures generated by the test suite (valid header, controllable resource lists). No copyrighted GW1 data enters CI.

Overlap semantics: two enabled mods whose resource sets intersect produce a `static_overlap` guardrail finding naming the shared resources. Overlap is informational-warning only.

### 7.2 Worker protocol (`gw1-frosty-bridge` ⇄ `gw1-frosty-worker.exe`)

The worker is a headless console program, `net48`, no WPF, no UI. Reference assemblies come from the `Microsoft.NETFramework.ReferenceAssemblies` package so it builds on any CI image. Windows 10 and 11 ship .NET Framework 4.8 or later, so no runtime installer is required **[R]**.

Transport: one JSON object per line (NDJSON). stdout is protocol only. stderr is free-text diagnostics, captured to `data/logs/frosty-worker.log`.

Bridge → worker (stdin):

```json
{"type":"build","request_id":"r1","game_dir":"C:\\Games\\GW1","profile":"Default",
 "out_dir":"C:\\Games\\GW1\\ModData\\Default",
 "mods":[{"id":"gw1-faster-loading","path":"C:\\App\\mods\\core\\gw1-faster-loading.fbmod","sha256":"<hex>"}]}
{"type":"cancel","request_id":"r1"}
{"type":"shutdown"}
```

Worker → bridge (stdout):

```json
{"type":"hello","protocol":1,"worker_version":"0.1.0","profile":"PVZ.Main_Win64_Retail"}
{"type":"progress","request_id":"r1","phase":"scan","done":3,"total":12,"message":"..."}
{"type":"warning","request_id":"r1","code":"resource_overlap","mod":"gw1-night-maps","message":"..."}
{"type":"error","request_id":"r1","code":"profile_missing","message":"..."}
{"type":"done","request_id":"r1","out_dir":"C:\\Games\\GW1\\ModData\\Default","elapsed_ms":8123}
```

`phase` ∈ `scan | merge | write | finalize`. `--self-test` prints `hello` and exits 0. Exit codes: 0 ok, 2 bad request, 3 profile error, 4 build error, 130 cancelled. The bridge enforces a per-build timeout, kills the process tree on cancel, and maps every `error.code` to an IPC error.

The worker embeds the community writable GW1 profile because stock Frosty treats GW1 as read-only **[R]**. Its source, license, and provenance are gate B-1 and V-01.

### 7.3 `gw1-frosty-bridge`

- Build fingerprint: `SHA-256( ordered_mod_sha256_list ‖ gw1_patch_fingerprint ‖ worker_version )`. `gw1_patch_fingerprint` is a hash over the GW1 patch layout files that change with game updates; the exact file set is fixed at M2 **[U]**. A fingerprint match against `build_cache` plus an intact `out_dir` skips the build.
- ModData output follows Frosty's layout (`Update\Patch\Data\` patched artifacts, mirrored untouched `Data\`) **[R]**.
- Junctions (§5.6) are created before the worker runs and removed by Panic Vanilla Reset. All junction work is unprivileged.
- Concurrency: one build at a time per profile; a second request waits.

### 7.4 `crates/gw1-dinput8-proxy`

Build: `crate-type = ["cdylib"]`, library name `dinput8`, target `x86_64-pc-windows-msvc`. GW1 is x64.

Behavior:

1. Export every symbol exported by `%SystemRoot%\System32\dinput8.dll`, forwarding each to the real library. Confirm the export list with `dumpbin /exports` (gate V-15). Load the real library by absolute path only, never by bare name (avoids self-recursion).
2. **No `LoadLibrary` in `DllMain`** (loader lock). `DllMain` only records the module handle and starts nothing. Initialization runs once (`std::sync::Once`) on the first forwarded export call or on a worker thread.
3. Locate `launch_manifest.json` beside the proxy DLL (`<GameDir>`). Missing or invalid manifest: log, load nothing, forward only. The game starts vanilla.
4. Validate: `schema_version == 1`; `mode` consistent with `server_backend` and companions; every `dll_path` absolute, non-UNC, existing.
5. Verify the SHA-256 of every target DLL against `expected_sha256`. Mismatch: skip that DLL, log, continue. This is an integrity check, not a security boundary (§3.4).
6. Mutual exclusion: the schema holds at most one `server_backend`. A companion whose `id` equals a server-backend id is rejected. If a second server DLL module is already loaded in the process, the proxy refuses to load a backend.
7. Load order: server backend first, then companions. `load_timing: immediate` loads on first forwarded call; `delayed_ms` loads from a worker thread after the delay so Direct3D 11 and ImGui hooks see an existing game window.
8. Failure policy follows warn-only: never abort the game. A failed `required: true` DLL writes `proxy_status.json` beside the log; the launcher reads it and raises a notification.
9. Log every step and Win32 error code to `log_path`; rotate at 1 MiB.

### 7.5 `launch_manifest.json` v1

Written atomically to `<GameDir>` before Offline AI, GardenGate, and Cypress launches. Deleted on exit. Never present during Official EA launches **[D]**. The manifest lists DLLs only; process arguments and backend configuration files are the launcher's job (§5.7).

```json
{
  "schema_version": 1,
  "session_id": "20261205T101500Z-a1b2c3d4",
  "mode": "offline_ai",
  "log_path": "C:\\Games\\LawnLauncher\\data\\logs\\dinput8-proxy.log",
  "server_backend": null,
  "companions": [
    { "id": "pvz-gw-map-loader",
      "dll_path": "C:\\Games\\LawnLauncher\\tools\\PvZ-GW-Map-Loader.dll",
      "expected_sha256": "<64-hex>", "load_timing": "delayed_ms", "delay_ms": 2500, "required": true },
    { "id": "gw1-cinematic-tools",
      "dll_path": "C:\\Games\\LawnLauncher\\tools\\GW1-CameraTools.dll",
      "expected_sha256": "<64-hex>", "load_timing": "immediate", "delay_ms": 0, "required": false }
  ]
}
```

Cypress example (`server_backend` populated, companions optional):

```json
{
  "schema_version": 1, "session_id": "…", "mode": "cypress", "log_path": "…",
  "server_backend": {
    "kind": "cypress",
    "dll_path": "C:\\Games\\LawnLauncher\\tools\\cypress_GW1.dll",
    "expected_sha256": "<64-hex>", "load_timing": "immediate", "delay_ms": 0
  },
  "companions": []
}
```

Rules: `mode: offline_ai` ⇒ `server_backend: null` and the Map Loader companion present with `required: true`. `mode: gardengate | cypress` ⇒ `server_backend.kind` equals the mode. The `delay_ms: 2500` value is a draft default **[R]** pending gate V-06. A shared serde type in `gw1-core` and a copy inside the proxy are checked for equality by a test.

---

## 8. Mods, assets, guardrails

### 8.1 Hosting on the standing `mod-assets` release

- One release, tag `mod-assets`, in `SirDank/LawnLauncher` **[D]**. The app updater only follows tags matching `^v\d+\.\d+\.\d+$` and never reads `mod-assets`.
- Hosted formats: unpacked `.fbmod`, `.zip`, and DLLs only. `.rar`/`.7z` are never hosted **[D]**. Asset names: `<id>-<version>.<ext>`.
- GitHub limits: 2 GiB (2,147,483,648 B) per asset, up to 1,000 assets per release **[R]**. Enforce a 2,000,000,000 B cap per asset (draft #2 reports a 2 GB vs 2 GiB upload quirk **[R]**). Every curated asset fits.
- No Git LFS. No mod binaries in Git **[D]**.
- Publishing: `.github/workflows/mod-assets-publish.yml` (manual) validates sizes and hashes, uploads assets, and runs `xtask gen-manifest` to emit the updated `mods-manifest.json`.
- Hard rule from B-2/B-3: an asset is hosted only if its manifest entry has `redistribution.status: "permitted"` with evidence. `gen-manifest` fails otherwise.

### 8.2 Tiers and first-run behavior

| Tier | Contents | Policy |
|---|---|---|
| Core Pack | small `.fbmod` mods; about 21.6 MB total **[D]** (final composition fixed at staging) | `auto_on_setup`, once if missing |
| Tools | GardenGate DLL, `cypress_GW1.dll`, `PvZ-GW-Map-Loader.dll`, `GW1-CameraTools.dll` | `auto_on_setup`, once if missing or hash-mismatched |
| Tier 2 heavy | Graveyard Ops, UI Remastered, Fresh-Bloom | `on_enable`, once, on first toggle ON |

First run is non-blocking: the UI opens immediately; a Fluent progress banner shows background fetches. Downloads are resumable (HTTP `Range`), SHA-256-verified, and retried with backoff. Offline: Official EA launches and local import keep working **[D]**.

Heavy-tier hosted sizes (exact bytes; hosted as raw `.fbmod` unless a zip is smaller by 5% or more at staging):

| Mod | Hosted bytes | MiB | Basis |
|---|---|---|---|
| Graveyard Ops v1.1 | 949,066,137 | 905.10 | draft #2 manifest **[R]** |
| UI Remastered v1.0F | 281,505,714 (zip: 242,004,393) | 268.46 (230.79) | **[F]** |
| Fresh-Bloom v1.0.4 | 186,272,419 (the `.rar` of 143,390,778 is not hosted) | 177.64 | **[F]** |

Raw-hosting total of the three: 1,416,844,270 B (1,351.21 MiB). The "1,272.6 MB" figure in draft #2 summed archive sizes and mixed units.

### 8.3 Curated matrix

Defaults: cheat and save-mutator tools (`Debug Menu`, `Unlock All Achievements`) are **Default OFF, opt-in** **[D]**.

| ID (manifest) | Upstream ref | Format / size | Tier | Default | Guardrails and caveats |
|---|---|---|---|---|---|
| `gw1-faster-loading` | Nexus #1 | `.fbmod` 43,541 B **[F]** | core | ON | Safe in all modes. Author reports 2–5× faster loads (no independent benchmark). Brief fast UI animation after load is expected. The mod page states that the PvZ FB modding Discord's custom Frosty tools and an environment-variable setup with `EA Background Service` stopped are required to use GW1 mods **[V]**; LawnLauncher's Official EA modded flow (§5.5) automates that setup. |
| `gw1-privateplay-ai` | Nexus #19, v1.1 | `.fbmod` 1,721,131 B **[F]** | core | Preset for Offline AI | Requires `PvZ-GW-Map-Loader.dll`. Enter a Garden Ops lobby first. Warn in Official EA. Conflicts with `gw1-scuffed-ai` **[R]**. |
| `pvz-gw-map-loader` (tool) | `natv1337/PvZ-GW-Map-Loader` v1.1.0 | `.dll` 300,032 B **[R]** | tools | Auto in Offline AI | Chain-loaded by the proxy. `INSERT` toggles UI. Never staged in Official EA. Gate B-2. |
| `gw1-cinematic-tools` (tool) | Nexus #25, v1.3 | `GW1-CameraTools.dll` 8,493,465 B (8.10 MiB) **[R]** | tools | OFF | Free cam, environment editor, level loader. Warn if enabled outside Offline/Private. Chain-loaded to avoid a `dinput8.dll` clash. |
| `gw1-global-matchmaking` | Nexus #37, v1.0 | `.fbmod` ≈5 KiB **[R]** | core | Preset for Official EA | Hover "Multiplayer" and look for `GLOBAL-MATCHMAKING-ENABLED`. Ops on this path is peer-to-peer and laggy; few players outside Gardens & Graveyards **[V]**. Redundant in private modes. |
| `pvz-gw1-night-maps` | Nexus #27, v1.0 | `.fbmod` ≈7.5 MiB **[R]** | core | OFF | Night weather on co-op maps. Lighting overlap with Fresh-Bloom and Performance Lighting **[R]**. |
| `gw1-gestures-unrestricted` | Nexus #7, v1.0 | `.fbmod` ≈2.2 MiB **[R]** | core | OFF | Camera control during gestures. Safe in all modes. |
| `ops-expanded-nexus` | Nexus #70 | `.fbmod` 2.1 MiB (hub) vs 11.8 MiB (archived file page) **[R]** | core | OFF | Harder Garden Ops. **Crashes when Golden Garden is selected**; minor Disco Zombie animation bug; only the host needs it **[V]**. Conflicts with Graveyard Ops **[R]**. Verify active file version and hash. |
| `performance-lighting` | Nexus #20 | ≈88 KiB, extension unverified **[R]** | core | OFF | Author claims ≈10 FPS gain; removes non-sun lighting. Overlaps Fresh-Bloom and Night Maps **[R]**. |
| `gw1-debug-menu` | Nexus #51, v1 | `.fbmod` ≈52 KiB **[R]** | core | **OFF (opt-in)** | Cheat/unlocker utility (More → Options, or Pause → Options) **[V]**. Some functions reported bugged **[R]**. Overlaps GardenGate's built-in unlockers. Always warn before enabling. |
| `gw1-unlock-all-achievements` | Nexus #2, v1.0 | `.fbmod` ≈145 KiB **[R]** | core | **OFF (opt-in)** | Save/achievement mutator. Always warn before enabling. |
| `gw2-abilities-in-gw1` | GameBanana #684131, v3.0 | `.zip`, size unlisted **[R]** | core | OFF | Adds Dark Bean Bomb, Dark Garlic Drone, Heal Beam of Science. **Critical warn in Official EA**: multiplayer lock crashes in public lobbies and other players' Ops **[R]**. |
| `gw1-scuffed-ai` | Nexus #33 | `.fbmod`, size unlisted **[R]** | core | OFF | Replaces four plants and the foot soldier with AI; not intended for online play **[V]**. Warn in Official EA. Conflicts with PrivatePlay **[R]**. |
| `gw1-ultrawide-hud-fix` | not on file | — | core | OFF | **[U]** ID, size, format unknown. Stage and verify in the M4 audit. |
| `gw1-did-my-mods-load` | not on file | — | core | OFF | **[U]** ID, size, format unknown. Stage and verify in the M4 audit. |
| `pvz-gw1-ui-remastered` | Nexus #46 / GameBanana #657219 | `.fbmod` v4, 281,505,714 B **[F]** | heavy | OFF | Safe in all modes. 1080p+ UI overhaul (excludes packs, stickers, custom thumbnails). Fixture is v1.0F; draft #2 cites v1.0G on the listing **[R]**. |
| `fresh-bloom` | Nexus #13, v1.0.4 | `.fbmod` v5, 186,272,419 B **[F]** | heavy | OFF | Visual/lighting overhaul. Overlap warnings with Performance Lighting and Night Maps. Optional 44.5 MiB character-asset add-on **[R]** not yet inspected. |
| `pvz-gw1-graveyard-ops` | Nexus #52, v1.1 | `.fbmod`, 949,066,137 B **[R]** | heavy | OFF | Recreates GW2 Graveyard Ops. Weeds, bosses, and Zombot turrets are not 100% faithful. Warn in Official EA. Conflicts with Ops Expanded **[R]**. |
| `gardengate-gw1` (tool) | `nocss42/GardenGate` | DLL, size pending | tools | n/a | GPL-3.0 **[V]**. Artifact name and loader mechanism pending gate V-04. |
| `cypress-gw1` (tool) | `PvZ-Cypress/Cypress` | `cypress_GW1.dll`, size pending | tools | n/a | GPL-3.0; GW1 `v1.0.3.0` **[V]**. Gate V-05. |

### 8.4 `mods-manifest.json` v1

```jsonc
{
  "$schema": "https://lawnlauncher.invalid/schemas/mods-manifest-v1.json",   // placeholder, not resolvable
  "schema_version": 1,
  "manifest_revision": "2026.12.05.1",
  "assets_release_base_url": "https://github.com/SirDank/LawnLauncher/releases/download/mod-assets",
  "tools": [
    {
      "id": "cypress-gw1", "name": "Cypress GW1 Server DLL", "version": "<pinned upstream tag>",
      "license": "GPL-3.0", "upstream": { "repo": "PvZ-Cypress/Cypress", "commit": "<sha>" },
      "container": "raw", "asset_filename": "cypress_GW1-<ver>.dll",
      "install_relpath": "tools/cypress_GW1.dll",
      "size_bytes": 0, "sha256": "<64-hex>", "download_policy": "auto_on_setup",
      "redistribution": { "status": "pending", "evidence_url": null, "checked_utc": null },
      "verification_status": "pending_staging"
    }
  ],
  "mods": [
    {
      "id": "gw1-faster-loading", "name": "GW1 Faster Loading Times", "version": "1.0",
      "source": { "site": "nexus", "id": 1, "url": "https://www.nexusmods.com/plantsvszombiesgardenwarfare/mods/1" },
      "tier": "core", "category": "qol",
      "container": "raw", "format": "fbmod",
      "asset_filename": "gw1-faster-loading-1.0.fbmod", "install_relpath": "mods/core/gw1-faster-loading-1.0.fbmod",
      "size_bytes": 43541, "sha256": "f8d8efcc0cf9123764360cf0ec4ebd8af5c554faef0a61335b90a2b5d5b82adf",
      "fbmod": { "format_version": 5, "game_profile": "PVZ.Main_Win64_Retail" },
      "download_policy": "auto_on_setup", "default_enabled": true,
      "guardrails": {
        "warn_in_modes": [], "warning_message": null,
        "conflicts_with": [], "requires_tools": [],
        "runtime_notes": ["Brief fast UI animation after loading is expected."]
      },
      "redistribution": { "status": "pending", "evidence_url": null, "checked_utc": null },
      "verification_status": "verified_fixture"
    }
  ]
}
```

Field rules:
- `container`: `raw` | `zip`. For `zip`, add `inner_path` and `inner_sha256`. `size_bytes` and `sha256` always describe the hosted asset.
- `download_policy`: `auto_on_setup` | `on_enable`.
- `redistribution.status`: `permitted` | `pending` | `denied` | `local_import_only`. Only `permitted` entries get a hosted asset.
- `verification_status`: `verified_fixture` | `verified_size` | `size_unlisted_verify_before_staging` | `pending_staging` | `not_staged`. Anything other than `verified_*` renders an "Unverified" badge in the UI and cannot be Default ON.
- `guardrails.warn_in_modes` values: `official_ea`, `offline_ai`, `gardengate`, `cypress`.
- `gen-manifest` fails on: missing `sha256`, hosted asset over 2,000,000,000 B, hosted asset without `redistribution.status: "permitted"`, duplicate ids, or a `conflicts_with` id that does not exist.

### 8.5 Download engine (`gw1-assets`)

- `reqwest` (rustls) + `tokio`; HTTPS to `github.com` and its release-asset hosts only; `Range` resume; temp file `*.part` in the destination folder; SHA-256 streamed during download; atomic rename on success; retries with exponential backoff and jitter; hash mismatch deletes the part and surfaces `hash_mismatch`.
- Heavy fetch requires free disk space of at least 2× the asset size; check before starting.
- A fetch never blocks launching.

### 8.6 Local import

- `.fbmod`: copy to `mods/local/`, inspect with `gw1-fbmod`, hash, register.
- `.zip`: native Rust extraction. Reject path traversal (`enclosed_name` only), absolute paths, and symlink entries; cap decompressed size; import every contained `.fbmod`.
- `.rar` and `.7z`: best effort through `%SystemRoot%\System32\tar.exe -xf` into a temp folder inside `mods/local/`, then the same validation. RAR5 support in the bundled `tar.exe` is **[U]**; on failure the UI tells the user to extract manually and import the `.fbmod`.
- An imported mod whose `gameProfile` is not `PVZ.Main_Win64_Retail` is rejected with a clear message.

### 8.7 Warn-only guardrail engine (`gw1-core`)

Every finding has `severity` (`info | warn | critical`), `code`, affected mod ids, a message, and actions. The dialog always offers **Launch anyway**. Findings with an automatic fix also offer **Resolve automatically**, which changes the launch only (temporarily disables the conflicting mods; renames a foreign `dinput8.dll`). Nothing blocks a launch except absent physical prerequisites (§5.2).

| Code | Trigger | Severity |
|---|---|---|
| `mode_mismatch` | A mod's `warn_in_modes` contains the chosen mode (e.g. GW2 Abilities, PrivatePlay, Scuffed AI, DLL tools in Official EA) | critical for MP-lock mods, else warn |
| `declared_conflict` | `conflicts_with` between two enabled mods | warn |
| `static_overlap` | `gw1-fbmod` resource-set intersection | warn |
| `cheat_mutator` | Debug Menu or Unlock All Achievements enabled | warn |
| `known_bug` | Manifest `warning_message` (e.g. Ops Expanded + Golden Garden) | warn |
| `missing_tool` | `requires_tools` not installed or hash-mismatched | warn |
| `foreign_dinput8` | Unknown `dinput8.dll` in `<GameDir>` | warn |
| `global_env_dirty` | `GAME_DATA_DIR` set outside a session | warn |
| `unverified_mod` | `verification_status` not `verified_*` | info |
| `gw1_version` | GW1 build differs from Cypress-supported `v1.0.3.0` while Cypress is selected | warn |

---

## 9. Diagnostics, rollback, updater

### 9.1 Diagnostics view

Live checks: GW1 path validation; x64 VC++ redistributable; WebView2 type (Evergreen or `runtime/webview2/`); NTFS junction write test; stray global `GAME_DATA_DIR`; stray `dinput8.dll` and `launch_manifest.json` in `<GameDir>`; worker `--self-test`; tail of `lawnlauncher.log`, `frosty-worker.log`, `dinput8-proxy.log`. **Export Diagnostics ZIP** bundles those logs plus a redacted environment report (no user name, no full paths outside `<AppRoot>`/`<GameDir>` roots).

Boot recovery: on startup, if `data/session_guard.json` exists, reverse its recorded mutations (restore `HKCU` `GAME_DATA_DIR` to `previous`, remove staged `dinput8.dll`, restore `dinput8.dll.ll-bak`, delete `launch_manifest.json`, restore `EABackgroundService` state), delete the guard, and notify the user.

### 9.2 Last-Known-Good (LKG) rollback

When a modded launch runs past a 45-second stability window and exits without an abnormal code, `gw1-core` stores the profile's mod list as the LKG snapshot (`lkg_snapshots`). After an abnormal early exit following a profile change, offer **Rollback to Last-Known-Good Profile**.

### 9.3 Panic Vanilla Reset

One click: unstage `dinput8.dll`, restore any `dinput8.dll.ll-bak`, delete `launch_manifest.json`, delete `<GameDir>\ModData\`, clear `GAME_DATA_DIR` (registry and process), leave GW1 stock **[D]**. Available from the Diagnostics tab and the tray menu.

### 9.4 Atomic app-only self-updater (`gw1-assets`)

Pure Rust. No Tauri updater plugin **[D]**.

1. Check: `GET /repos/SirDank/LawnLauncher/releases` filtered to tags `^v\d+\.\d+\.\d+$`; cache with `ETag`; unauthenticated rate limits apply.
2. Download the app ZIP and `SHA256SUMS.txt`; verify the ZIP hash. Stage extracted files in `data/update-staging/`.
3. Back up current App-Owned files as `*.bak` (§6.3).
4. Spawn a detached swapper (a copy of the staged `lawnlauncher.exe` run with `--apply-update`), exit the main process; the swapper waits for the old PID to end, replaces `lawnlauncher.exe`, `tools/dinput8.dll`, `tools/gw1-frosty-worker.exe` (+ support assemblies), `mods-manifest.json`, `LICENSE`, `THIRD-PARTY-NOTICES.md`, then restarts `lawnlauncher.exe`. `mods/`, `profiles/`, `data/` are preserved.
5. Rollback: one click restores the `*.bak` set (also automatic if the new binary fails its first-boot self-check).
6. Never update during `Playing`.

---

## 10. Agentic development stack (Google Antigravity + Google AI Studio)

### 10.1 Division of labor

| Tool | Use |
|---|---|
| Google AI Studio (Neon) | Architecture trade-offs, `.fbmod`/Frostbite binary analysis, GPL notice audits, drafting `SKILL.md` playbooks, reviewing multi-file specs before implementation. |
| Google Antigravity | Scoped coding, refactoring, tests, and live UI verification, in Local Mode or isolated Git Worktree Mode. |

### 10.2 Customization layout **[D]**

```
AGENTS.md                                   # always-on contract, plain Markdown, no frontmatter
.agents/plugins/lawnlauncher/
├── plugin.json
├── assets/logo.svg
├── mcp_config.json                         # MCP stack (§10.4); tools auto-namespaced lawnlauncher_*
├── rules/AGENTS.md                         # plugin rules
└── skills/<name>/SKILL.md                  # on-demand skills
```

Do not duplicate these into loose `.agents/rules/` or `.agents/mcp_config.json` **[D]**. These baseline files already exist; edit, do not recreate.

Constraints reported by draft #2 for Antigravity **[R]**, to be checked against `https://antigravity.google/docs/` at M0 because the plugin layout may differ from the loose-file layout they describe: root `AGENTS.md` truncated near 24,000 bytes and a combined always-on budget near 20,000 tokens; rule files need snake_case trigger frontmatter; skills must be real directories, not symlinks; skills stay under 800 lines.

### 10.3 `AGENTS.md` invariants (keep short)

1. License is GPL-3.0. Upstream notices stay intact. Never copy code from a source whose license is not GPL-compatible (B-1, B-2).
2. Strictly GW1. No GW2/BfN code paths, no multi-instance launching.
3. `bundle.active = false`. No installers, ever.
4. Zero writes to `%APPDATA%` / `%LOCALAPPDATA%`. WebView2 data lives in `data/webview/`.
5. Warn-only guardrails; every warning has "Launch anyway".
6. The proxy never calls `LoadLibrary` in `DllMain`.
7. Junctions, not symlinks. Launcher is unprivileged; UAC only through the `--elevated-service-cycle` helper.
8. No server browser, master server, relay, SideChannel, GameBanana, Nexus, or `nxm://` code. No Tauri updater plugin.
9. No config key or CLI argument for GardenGate/Cypress/Map Loader without a recorded upstream source and commit.
10. `cargo xtask ci` must pass before any task is declared done.
11. Anything unverified is labeled unverified in code comments and docs. Do not guess formats, sizes, IDs, or hashes.

### 10.4 Skills

| Skill | Scope |
|---|---|
| `tauri-svelte5-ipc` | Typed Tauri v2 commands/events, Svelte 5 runes, WebView2 destroy/recreate lifecycle, live checks through the Tauri MCP server |
| `frosty-gw1-pipeline` | `.fbmod` parsing, synthetic fixtures, worker NDJSON protocol, junction tests |
| `dinput8-proxy-win32` | cdylib export forwarding, loader-lock rule, manifest validation, mutual exclusion |
| `portable-ci-verification` | `cargo xtask ci`, WebdriverIO isolation smoke test, zero-`%APPDATA%` assertion |
| `gpl-license-compliance` | Notice preservation, `cargo-deny` license gates, B-1 to B-4 checklists |

### 10.5 MCP stack **[D]**

`.agents/plugins/lawnlauncher/mcp_config.json` (Antigravity reads project MCP servers from its own config, not `.mcp.json` or `.vscode/mcp.json` **[R]**):

```json
{
  "mcpServers": {
    "rust-analyzer": { "command": "rust-analyzer-mcp", "args": [] },
    "tauri": { "command": "cmd", "args": ["/c", "npx", "-y", "@hypothesi/tauri-mcp-server"] },
    "context7": { "url": "https://mcp.context7.com/mcp" },
    "microsoft-learn": { "url": "https://learn.microsoft.com/api/mcp" }
  }
}
```

| Server | Install / binding | Role |
|---|---|---|
| `rust-analyzer` | `cargo install rust-analyzer-mcp` **[R]** | Semantic hover, diagnostics, symbol resolution across crates and `windows-rs` |
| `tauri` | `npx -y @hypothesi/tauri-mcp-server` plus dev-only `tauri-plugin-mcp-bridge` (draft: v0.13, WebSocket port 9223) **[R]** | Screenshots, DOM snapshots, element interaction, console and IPC logs of the running dev app |
| `context7` | Remote HTTP | Current docs for Tauri v2.13+, Svelte 5 runes, Tailwind v4, `rusqlite`, `windows-rs` |
| `microsoft-learn` | Remote HTTP `https://learn.microsoft.com/api/mcp`, no auth; tools `microsoft_docs_search`, `microsoft_docs_fetch`, `microsoft_code_sample_search` **[V]** | Win32, NTFS junction, WebView2, SignTool, WDSI documentation |

Safety:
- The Tauri bridge is compiled only under `#[cfg(debug_assertions)]` behind a Cargo feature `mcp-bridge`. `xtask package-portable` fails if the release build links it.
- Bridge listens on loopback only. No secrets are placed in the dev app.
- Not in the stack: `nexus-mods-mcp`, `GhidraMCP` **[D]**.

### 10.6 `.vscode/` (optional editor convenience)

`extensions.json` (`rust-lang.rust-analyzer`, `svelte.svelte-vscode`, `tauri-apps.tauri-vscode`, `vadimcn.vscode-lldb`), `settings.json` (clippy on save, `rustfmt`), `tasks.json` (delegates to `cargo xtask`), `launch.json` (CodeLLDB for `lawnlauncher.exe`; the .NET Framework worker needs a `clr` launch type **[U]**). No core workflow depends on VS Code.

---

## 11. CI, testing, release, signing, roadmap

### 11.1 `crates/xtask`

| Command | Action |
|---|---|
| `cargo xtask ci` | All quality gates (§11.2) |
| `cargo xtask build-sidecars` | Builds `sidecars/gw1-frosty-worker` for `net48` and runs `--self-test` |
| `cargo xtask package-portable --tag vX.Y.Z` | Builds `lawnlauncher.exe` (`tauri build --no-bundle`), `dinput8.dll`, worker; assembles the App-Owned ZIP; enforces §11.5 checks |
| `cargo xtask verify-portable-isolation` | Runs the WebdriverIO smoke test and the filesystem-diff assertion |
| `cargo xtask gen-manifest` | Builds `mods-manifest.json` from a staging folder; applies the §8.4 failure rules |

### 11.2 Quality gates (`cargo xtask ci`)

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets --locked -- -D warnings`
3. `cargo deny check` — licenses and advisories. License policy must reflect GPL-3.0 compatibility and fail on any CC BY-NC-ND or other non-OSI dependency in the Rust and npm graphs.
4. Frontend: `npm ci`, `svelte-check`, unit tests in `apps/desktop`
5. `cargo nextest run --workspace --profile ci` covering:
   - `gw1-fbmod`: v4/v5 headers, metadata, overlap detection on synthetic fixtures; truncated and wrong-game files
   - `gw1-frosty-bridge`: NDJSON protocol against a mock worker; junction create/teardown; fingerprint cache hit/miss
   - `gw1-launcher` / `gw1-core`: session-guard crash recovery, per-mode arguments, guardrail rules, mode-profile binding
   - `gw1-dinput8-proxy`: manifest validation, mutual-exclusion rejection, SHA-256 mismatch rejection, no `LoadLibrary` in `DllMain` (static check)
   - `gw1-assets`: manifest rules, resumable download against a local test server, zip-slip rejection, atomic swap simulation
   - Schema equality: `launch_manifest` type in `gw1-core` vs. the proxy copy
6. Sidecar build and `--self-test` handshake.

### 11.3 End-to-end and measurement

- **Portable isolation smoke test** (`windows-latest`, `tauri-driver` + WebdriverIO + a matching Edge WebDriver): launch the release `--no-bundle` binary from a temp folder; assert the main window and Play tab render in light and dark themes. Assert zero writes outside `<AppRoot>`: snapshot `%APPDATA%` and `%LOCALAPPDATA%` (recursive path + mtime) before and after, and fail on any new entry whose path contains the bundle identifier, `LawnLauncher`, or `EBWebView`. Fail if any `.msi` or `*-setup.exe` exists in the output tree.
- **Memory-drop measurement** (M3): with a mock game process, record the working set of `lawnlauncher.exe` and its child tree after `window.destroy()`; log it. The 10 MiB figure is a target; record the real number and open an issue if exceeded.
- **Manual matrix**: Windows 10 and 11; EA App present; fresh machine without Evergreen WebView2; theme and accent toggling; Offline AI, GardenGate, Cypress, Official EA vanilla and modded; crash recovery by killing the launcher mid-session; update v1.0.0 → v1.0.1 and rollback.

### 11.4 Workflows (`.github/workflows/`)

Pin every action to a full commit SHA at M0. Majors below are placeholders except `actions/checkout`, observed at v6 in a May 2026 `windows-rs` workflow update **[V]**.

`ci.yml`:

```yaml
name: CI (Windows)
on:
  pull_request:
  push: { branches: [main] }
permissions: { contents: read }
jobs:
  gates:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v6
      - uses: dtolnay/rust-toolchain@stable        # version comes from rust-toolchain.toml
        with: { targets: x86_64-pc-windows-msvc, components: "rustfmt, clippy" }
      - uses: Swatinem/rust-cache@v2
        with: { save-if: "${{ github.ref == 'refs/heads/main' }}" }
      - uses: taiki-e/install-action@v2
        with: { tool: "cargo-nextest,cargo-deny" }
      - uses: actions/setup-node@v4
        with: { node-version: "24", cache: npm, cache-dependency-path: apps/desktop/package-lock.json }
      - run: npm ci
        working-directory: apps/desktop
      - run: cargo xtask ci
  e2e-portable-smoke:
    needs: gates
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v6
      - uses: dtolnay/rust-toolchain@stable
        with: { targets: x86_64-pc-windows-msvc }
      - uses: Swatinem/rust-cache@v2
        with: { save-if: false }
      - uses: actions/setup-node@v4
        with: { node-version: "24", cache: npm, cache-dependency-path: apps/desktop/package-lock.json }
      - run: cargo install tauri-driver --locked
      # Matching msedgedriver: install a tool or step that resolves the runner's Edge version [R].
      - run: cargo xtask verify-portable-isolation
```

`release-portable.yml` (tags `v*.*.*`). Hashes are computed **after** signing because signing changes the ZIP:

```yaml
name: Portable Release
on: { push: { tags: ["v*.*.*"] } }
permissions: { contents: read }
jobs:
  package:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v6
        with: { persist-credentials: false }
      - uses: dtolnay/rust-toolchain@stable
        with: { targets: x86_64-pc-windows-msvc }
      - uses: Swatinem/rust-cache@v2
      - uses: actions/setup-node@v4
        with: { node-version: "24", cache: npm, cache-dependency-path: apps/desktop/package-lock.json }
      - run: cargo xtask package-portable --tag ${{ github.ref_name }}
      - id: upload
        uses: actions/upload-artifact@v4
        with:
          name: lawnlauncher-unsigned
          path: dist/lawnlauncher-${{ github.ref_name }}-win64-portable.zip
  sign:
    needs: package
    if: ${{ vars.SIGNPATH_ENABLED == 'true' }}
    runs-on: windows-latest
    steps:
      # SignPath submission step; inputs per SignPath's GitHub docs [U — verify at M5]
      - uses: signpath/github-action-submit-signing-request@v1
        with:
          api-token: ${{ secrets.SIGNPATH_API_TOKEN }}
          organization-id: "<org-id>"
          project-slug: "lawnlauncher"
          signing-policy-slug: "release-signing"
          github-artifact-id: "<artifact id from package job>"
          wait-for-completion: true
          output-artifact-directory: signed
  publish:
    needs: [package, sign]
    if: ${{ always() && needs.package.result == 'success' && (needs.sign.result == 'success' || needs.sign.result == 'skipped') }}
    runs-on: windows-latest
    permissions: { contents: write }
    steps:
      # Use the signed ZIP when present, else the unsigned one (pre-approval releases).
      - shell: pwsh
        run: |
          if (Get-ChildItem dist -Recurse -Include *.msi,*-setup.exe) { throw "Forbidden installer artifact" }
          Get-FileHash dist\*.zip -Algorithm SHA256 |
            ForEach-Object { "$($_.Hash.ToLower())  $(Split-Path $_.Path -Leaf)" } |
            Out-File dist\SHA256SUMS.txt -Encoding ascii
      # gh release create/upload of the ZIP + SHA256SUMS.txt
```

Draft #2's release snippet computed `SHA256SUMS.txt` before signing and contained a malformed PowerShell format string; both are corrected above.

### 11.5 Portable ZIP contents and checks

`lawnlauncher-vX.Y.Z-win64-portable.zip` contains the App-Owned set only (§6.3), an empty `mods/{core,heavy,local}/`, `profiles/`, and `data/` skeleton. `package-portable` fails if: any `.msi`/`-setup.exe` exists; `bundle.active` is not `false`; the Tauri MCP bridge is linked; a third-party DLL or mod is present; or the ZIP exceeds 50 MiB. The app ZIP stays in the 15–20 MB range **[D]**.

### 11.6 Signing and SmartScreen

- **SignPath Foundation (primary).** Conditions **[V]** (`https://signpath.org/terms`): OSI-approved license without commercial dual-licensing for all components; no proprietary or non-OSS component; sign your own binaries only; MFA on SignPath and the repository for all team members; assigned signing roles; a published code-signing policy including the sentence "Free code signing provided by SignPath.io, certificate by SignPath Foundation". The publisher shown is SignPath Foundation. Approval is discretionary; other small projects report rejections for small user bases **[R]**. An existing release is needed before applying **[R]**.
- Signed binaries: `lawnlauncher.exe`, `dinput8.dll`, and `gw1-frosty-worker.exe` only if gate B-1 allows it. Third-party DLLs and mods stay in `mod-assets`, outside the signed ZIP **[D]**.
- **Microsoft WDSI.** Submit `lawnlauncher.exe` and `dinput8.dll` of every tagged release to the Software Developer track at `https://www.microsoft.com/en-us/wdsi/filesubmission` **[D]**. A DLL named `dinput8.dll` that hooks a game is a likely false-positive target.
- **`SHA256SUMS.txt`** accompanies every release ZIP **[D]**.
- Before SignPath approval, releases ship unsigned with a README note.

### 11.7 Roadmap

Pre-M0 is complete **[D]**. Each milestone has machine-checkable exit criteria for autonomous agents.

| Milestone | Scope | Gates | Exit criteria |
|---|---|---|---|
| **M0** — workspace, shell, CI skeleton | Cargo workspace (`gw1-*`, `xtask`) compiling; Tauri v2 `>= 2.13` + Svelte 5 + TS shell; `bundle.active=false`; `data/webview/` isolation; `runtime/webview2/` check; Win32 `winget` prompt; write-probe and `%ProgramFiles%` check; `ci.yml`; plugin tree validated | — | `cargo xtask ci` green on `windows-latest`; smoke test boots the exe and passes the zero-write and zero-installer assertions; `Cargo.lock` pins Tauri `>= 2.13` |
| **M1** — Win11 polish, discovery, `.fbmod` inspector | Mica; live theme/accent; token diff against `Common_themeresources_any.xaml`; GW1 discovery; VC++ and GW1-version preflight; SQLite; `gw1-fbmod` v4/v5 | V-13, V-17, V-18 | Unit tests pass on synthetic v4/v5 pairs; real-fixture tests pass locally on the four §7.1 files; toggling Windows theme/accent updates the UI without reload |
| **M2** — Frosty worker and ModData cache | `gw1-frosty-worker` (net48), NDJSON protocol, `gw1-frosty-bridge`, junctions, fingerprint cache | **B-1 / V-01** | Mock-worker protocol tests; integration build of a synthetic profile with no elevation; second run skips on fingerprint hit; progress reaches the UI |
| **M3** — proxy, four modes, tray memory-drop | `gw1-dinput8-proxy`; manifest; Offline AI, GardenGate, Cypress, Official EA vanilla/modded; session guard; tray lifecycle | V-04, V-05, V-06, V-07, V-14, V-15, V-16 | Proxy tests (exclusion, hash rejection, loader-lock static check); crash-simulation proves `session_guard.json` recovery; memory-drop measured and logged |
| **M4** — audit, `mod-assets`, guardrails, diagnostics | Pre-staging audit; publish `mod-assets`; fetcher; import; guardrail dialogs; Diagnostics; LKG; Panic Reset | **B-2, B-3**, V-08 to V-12 | Empty-folder run auto-fetches Core Pack and tools; heavy mod downloads on first toggle; import conflict detection; "Launch anyway" proceeds; `gen-manifest` rules enforced |
| **M5** — updater, v1.0.0, signing | Atomic updater and rollback; `release-portable.yml`; WDSI submission; SignPath application | V-19, V-20 | Simulated v1.0.0 → v1.0.1 update preserves `app.db`, `profiles/`, `mods/`; `SHA256SUMS.txt` validates; no installer artifacts on any release |

---

## 12. Pre-implementation verification ledger

Open items. Nothing here is assumed true. "Blocks" names the milestone that must not start (or publish) until the item is closed.

| ID | Item | Evidence so far | Blocks | Action |
|---|---|---|---|---|
| **V-01** | Frosty license and derivative rights (B-1) | CC BY-NC-ND 4.0 on `CadeEvs/FrostyToolsuite` **[V]**; DECISIONS says GPL-3.0 | M2 | Obtain permission or legal conclusion; resolve provenance/license of the GW1 profile |
| **V-02** | Map Loader redistribution (B-2) | No license file seen **[V]** | M4 publish | Written permission from `natv1337` |
| **V-03** | Per-mod redistribution permissions (B-3) | Nexus blocked automated access **[U]** | M4 publish | Record permission + evidence URL per mod in the manifest |
| **V-04** | GardenGate: exact DLL artifact name, load mechanism, config/CLI format | Repo has `Docs/`, `Launcher/`, `DLL/`; "DLL injected to the game client" **[V]**; `GardenGate_GW1.dll` name and v1.2.3 are **[R]** | M3 | Read upstream docs and launcher source; record file + commit in `profiles/servers/` |
| **V-05** | Cypress: DLL initializes when loaded via `LoadLibraryW` from the proxy under its own filename (designed to be renamed `dinput8.dll` **[V]**); config/CLI from `Docs/` and `Server/Source/Examples/`; read `TOS.md`; v2.0.0 is **[R]**; EA App dependency **[R]** | partial | M3 | Test on a real install; record formats and commit |
| **V-06** | Map Loader injection timing vs. upstream guidance ("inject after loading into a level" offline) **[V]**; `delay_ms: 2500` **[R]** | partial | M3 | Determine whether process-start or delayed chain-load works; choose `load_timing` |
| **V-07** | Verified map/mode identifiers for the Offline AI dropdown | None extracted yet | M3/M4 | Extract from `natv1337/PvZ-GW-Map-Loader` source with commit |
| **V-08** | Fresh-Bloom | Valid `.fbmod` v5, ReShade not needed **[F]**; optional 44.5 MiB add-on **[R]** not inspected | M4 publish | Re-hash the exact hosted asset; inspect the add-on |
| **V-09** | Performance Lighting (#20): extension and header; GW2 Abilities v3.0 and Scuffed AI (#33): exact sizes/hashes | Unlisted **[R]** | M4 | Stage, inspect with `gw1-fbmod`, hash |
| **V-10** | Ops Expanded (#70): 2.1 MiB vs 11.8 MiB; latest file and hash | Conflicting listings **[R]** | M4 | Verify current active file |
| **V-11** | UI Remastered version: fixture v1.0F **[F]** vs listing v1.0G **[R]** | Conflict | M4 | Confirm latest version; re-stage if needed |
| **V-12** | Ultrawide HUD Fix, Did My Mods Load: IDs, sizes, formats | Not on file | M4 | Locate, stage, verify |
| **V-13** | GW1 discovery: EA App install metadata; Origin uninstall GUID | GUID is **[R]** | M1 | Test on EA App and legacy installs |
| **V-14** | Official EA modded: HKCU `GAME_DATA_DIR` + `EADesktop.exe` cycle without elevation; whether `EABackgroundService` restart is always needed; exact `GAME_DATA_DIR` value semantics | Design per DECISIONS; unverified | M3 | Test Windows 10 and 11 with the EA App |
| **V-15** | `dinput8.dll` export list | Standard DirectInput exports assumed | M3 | `dumpbin /exports System32\dinput8.dll`; forward all |
| **V-16** | Resident memory target under 10 MiB after WebView destroy | Target only **[U]** | M3 | Measure; log |
| **V-17** | Version pins: Tauri `2.13.0`, `window-vibrancy 0.8.1`, `tauri-plugin-mcp-bridge 0.13`, WebView2 runtime v158 | All **[R]** | M0/M1 | Confirm against registries; pin in `Cargo.lock` / `package-lock.json` |
| **V-18** | Fluent token values | **[R]** from draft | M1 | Diff against `Common_themeresources_any.xaml` |
| **V-19** | `winget.exe` availability on Windows 10; WebView2 detection key | **[U]** | M0/M5 | Test on clean Windows 10 |
| **V-20** | SignPath: approval, upload-artifact handoff and action inputs | Conditions **[V]**; handoff **[U]** | M5 | Apply after first release; follow SignPath GitHub docs |
| **V-21** | GW1 PC official service status | EA stated on 2026-03-03 that PC is unaffected by the PS3 sunset **[V]**; two outlets printed "PC May 27 / console Aug 25", which are Warface dates in the same article **[V]**; current status after March 2026 **[U]** | Official EA mode docs | Re-check the EA Online Services page before each release |
| **V-22** | No kernel anti-cheat on the GW1 PC build | Draft #2 claim **[R]** | M3 | Confirm by inspection of the install |
| **V-23** | Antigravity plugin/rules/skills schema and size limits | **[R]** | M0 | Check docs against the existing plugin tree |
| **V-24** | GitHub Release limits (2 GiB per asset, 1,000 assets) | **[R]** | M4 | Check GitHub docs |

---

## 13. Sources

Verified during the 2026-12-05 pass (retrieval dates are the dates of the fetched copies):

| Source | Used for |
|---|---|
| `https://github.com/nocss42/GardenGate` (copy 2026-11-05) | GPL-3.0; roadmap; directory structure; third-party credits |
| `https://github.com/PvZ-Cypress/Cypress` (copy 2026-11-03) | GPL-3.0; GW1 `v1.0.3.0`; `dinput8.dll` hijack; structure; `TOS.md`; EA-auth bans |
| `https://github.com/natv1337/PvZ-GW-Map-Loader` (copy 2026-09-11) | Usage notes; `INSERT`; no license file; dependencies |
| `https://github.com/CadeEvs/FrostyToolsuite` (copy 2026-10-30) | CC BY-NC-ND 4.0; 1.0.6.3 code base layout |
| `https://github.com/FrostyToolsuite/FrostyToolsuite` | Rewrite status (.NET 8, Avalonia, no release) |
| `https://github.com/Dyvinia/FrostyFix` (archived 2023-10-25; copy 2026-10-11) | Why the `GAME_DATA_DIR` environment variable exists on non-Origin platforms |
| `https://signpath.org/terms` | SignPath Foundation conditions |
| `https://learn.microsoft.com/api/mcp` and `https://github.com/MicrosoftDocs/mcp` | Microsoft Learn MCP endpoint and tools |
| `https://forums.ea.com/blog/plants-vs-zombies-game-info-hub-en/service-update-garden-warfare-on-ps3/13229159` | PS3-only sunset; PC unaffected as of the post |
| Project owner's supplied mod descriptions (Nexus pages) | Mod caveats marked **[V]** in §8.3 |
| `docs/DECISIONS.md` §9 | Fixture sizes and hashes **[F]** |

Items marked **[R]** come from `docs/research/chat-gpt-deep-research-report.md` and `docs/research/gemini-neon-deep-research.txt` and were not re-checked.

Corrections applied relative to the earlier drafts: Frosty license (B-1); MB-versus-MiB units; Fresh-Bloom format (resolved by fixture **[F]**); UI Remastered fixture version; manifest trimmed to DLL data the proxy actually uses; `LoadLibrary` removed from `DllMain`; Official EA game process is not a child of the launcher, so it is tracked by handle wait rather than a Job Object; release workflow hashes the signed ZIP and the PowerShell format string is fixed; the isolation test matches the Tauri bundle identifier and `EBWebView`, not only the product name.
