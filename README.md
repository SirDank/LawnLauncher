# LawnLauncher

**Portable desktop launcher and Frosty mod manager for _Plants vs. Zombies: Garden Warfare 1_ (`PVZ.Main_Win64_Retail.exe`).**

Built with **Tauri v2 (Rust)**, **Svelte 5**, **Tailwind CSS v4**, and a headless `.NET Framework 4.8` Frosty `ModData` worker. Ships as a lightweight portable Windows 10/11 ZIP with the Frosty SDK and 4 native GW1 tool DLLs bundled, while the 13 curated Core Pack `.fbmod` mods sync automatically on demand from the rolling `mod-assets` release with SHA-256 verification.

[![License: GPL-3.0-only](https://img.shields.io/badge/License-GPL--3.0--only-2ea043.svg)](LICENSE) · [Changelog](CHANGELOG.md)

---

## Preview

<table>
  <tr>
    <td width="50%">
      <strong>Offline AI &amp; Map Loader (<code>INSERT</code>)</strong><br />
      <img src="assets/screenshots/play-offline-ai.png" alt="LawnLauncher Offline AI launch view" />
    </td>
    <td width="50%">
      <strong>GardenGate Listen Host &amp; Join Client</strong><br />
      <img src="assets/screenshots/play-gardengate.png" alt="LawnLauncher GardenGate Listen Host and Join Client view" />
    </td>
  </tr>
  <tr>
    <td width="50%">
      <strong>Cypress Managed Dedicated Server &amp; Client</strong><br />
      <img src="assets/screenshots/play-cypress-server.png" alt="LawnLauncher Cypress Managed Dedicated Server view" />
    </td>
    <td width="50%">
      <strong>Mods Library (13 Curated Core Pack Mods)</strong><br />
      <img src="assets/screenshots/mods-library.png" alt="LawnLauncher Mods Library view" />
    </td>
  </tr>
</table>

---

## Launch Modes

LawnLauncher supports all four ways to play **Garden Warfare 1** cleanly from one portable directory, with **2 streamlined mod presets** (**Official** and **Private**) and automatic `dinput8.dll` proxy isolation:

1. **Official EA (Stock Vanilla & Modded Official)**
   - Completely unstages `dinput8.dll` and all private-server plugins before launching via the EA App.
   - **Stock Vanilla** launches unmodified with zero UAC prompts.
   - **Modded Official** applies your **Official** (`official-safe`) visual/QoL `ModData` preset, monitors EA App DRM relaunches of `PVZ.Main_Win64_Retail.exe`, and restores `HKCU` `GAME_DATA_DIR` automatically on exit (guarded by `data/session_guard.json`). On-demand UAC is only requested if you click **Restart EA Service (Admin)**.
2. **Offline AI & Map Loader (`INSERT`)**
   - Uses the shared **Private** (`private`) preset and launches directly into one of **8 verified Garden Ops entry maps** with **0-UAC** and no EA App required.
   - **AI Bots toggle (`PrivatePlayGW1`)**: enabled by default (`On · 24v24 max`; bot counts are baked into `PrivatePlayGW1.fbmod`). Once spawned into Garden Ops, press **`INSERT`** to open **PvZ GW Map Loader** and switch to **Team Vanquish**, **Suburbination**, or **Gardens & Graveyards** with full AI bots.
3. **GardenGate Private Server (`GardenGate_GW1.dll`)**
   - **Host & Play**: starts an in-client Listen Server across **18 verified GW1 map & mode presets** (Garden Ops, Team Vanquish, Suburbination, Gardens & Graveyards) with configurable UDP port, **Max Players (`2–24`, `-Network.MaxClientCount`)**, and optional password. Recommended for working local GW1 hosting today.
   - **Join GardenGate Server**: switch between **Local** (`127.0.0.1` + locked port for a local Docker/dedicated server) and **Direct IP** (LAN/remote host), with required Player Name validation, **Map Loader (`INSERT`)** enabled by default, and an **AI Bots** toggle.
4. **Cypress Dedicated Server & Client (`Cypress_GW1.dll`)**
   - **Managed Cypress Dedicated Server**: start and stop a background `-server` process directly from LawnLauncher with live `Running · PID <pid> · UDP <port>` status, configurable **Max Players (`2–24`)**, `TeamDeathMatch0` layer casing, optional `-console` window, live stdout/stderr capture into `data/logs/cypress-server.log`, and automatic shutdown when LawnLauncher exits.
   - **Join Cypress Server Client**: switch between **Local** (`127.0.0.1` locked to the active server port, with a one-click **Start & Join** action when stopped) and **Direct IP**, with required Player Name validation, **Map Loader (`INSERT`)** enabled by default, and an **AI Bots** toggle.
   - _Upstream Cypress GW1 note_: Upstream `Cypress_GW1.dll` (`v2.1.3` / `v2.0.2`) currently has incomplete GW1 server hooks (`fb_EnginePeer_init` signature mismatch & missing `socketManager` injection in `fb_Server_start`) that can cause `Disconnect: No Reply` on self-hosted GW1 servers. Use **GardenGate Listen Host** for working local GW1 hosting until upstream Cypress ships a GW1 server fix.

---

## Curated Core Pack & Native Tools

Portable releases bundle the **Frosty GW1 SDK** and **4 native Win32 tool DLLs** offline while keeping the app ZIP lightweight (`< 150 MiB`). The **13 curated Core Pack `.fbmod` mods** are hosted individually (not zipped) with static filenames on the standing [`mod-assets`](https://github.com/SirDank/LawnLauncher/releases/tag/mod-assets) release: LawnLauncher downloads a mod on startup, via **Sync Mods**, or automatically before launching if an enabled mod is missing or its local SHA-256 digest differs from `mods-manifest.json`, so app updates never require re-downloading mods. Additional `.fbmod`, `.zip`, `.rar`, or `.7z` archives can be imported anytime via drag-and-drop or **Scan Downloads**.

### Default Mod Presets

Both presets support one-click **Reset Defaults**, **Auto-Sort**, and **Sync Mods** in the Mods tab. Existing databases from earlier 4-preset builds migrate automatically into **Official** and **Private** on startup.

| Preset | Launch Modes | Default Enabled Mods |
| --- | --- | --- |
| **Official** (`official-safe`) | Official EA (Modded) | **3 mods**: `GW1 Faster Loading Times`, `Global Matchmaking`, `Fresh-Bloom Remastered` |
| **Private** (`private`) | Offline AI, GardenGate, Cypress (shares `ModData\private`) | **6 conflict-free mods**: `GW1 Faster Loading Times`, `Gestures Without Restriction`, `GW1 PrivatePlay (with AI)`, `Fresh-Bloom Remastered`, `Unlock All Achievements`, `Did My Mods Load` |

### All 13 Curated Core Pack Mods (`mod-assets` Rolling Release)

> **Why `GW2 Abilities in GW1` and `PvZ GW1 - Graveyard Ops` default OFF**: Both mods are available in the Core Pack, but they overlap with `GW1 PrivatePlay (with AI)` across shared Peashooter/Scientist kits, NetworkRegistry bundles, and 56 AI/actor EBX assets. Combining them causes a Frostbite `Server::update` crash (`0xc0000005`) shortly after level load; disable `GW1 PrivatePlay (with AI)` first if you want to play either mod.

| Mod | Static Asset Filename | Category | Size | Official | Private |
| --- | --- | --- | ---: | :---: | :---: |
| **GW1 Faster Loading Times** | `GW1_fasterloadingtimes.fbmod` | QoL | 42.5 KB | ON | ON |
| **Global Matchmaking** | `global-matchmaking.fbmod` | QoL | 6.9 KB | ON | Off |
| **Gestures Without Restriction** | `gestures-without-restriction.fbmod` | QoL | 2.2 MB | Off | ON |
| **GW1 PrivatePlay (with AI)** | `PrivatePlayGW1.fbmod` | Gamemode | 1.6 MB | Off | ON |
| **Fresh-Bloom Remastered** | `FreshBloom.fbmod` | Visuals | 177.6 MB | ON | ON |
| **Unlock All Achievements** | `unlock-all-achievements.fbmod` | Utility | 180.8 KB | Off _(warned)_ | ON |
| **Did My Mods Load** | `did-my-mods-load.fbmod` | Diagnostic | 45.7 KB | Off | ON |
| **GW2 Abilities in GW1** | `gw2-abilities-in-gw1.fbmod` | Gameplay | 8.1 MB | Off _(MP-Lock)_ | Off _(conflicts w/ PrivatePlay)_ |
| **PvZ GW1 - Graveyard Ops** | `pvz-gw1-graveyard-ops.fbmod` | Gamemode | 186.8 MB | Off | Off _(conflicts w/ PrivatePlay)_ |
| **PvZ GW1 - Night Maps** | `pvz-gw1-night-maps.fbmod` | Visuals | 8.0 MB | Off | Off |
| **Performance Lighting** | `performance-lighting.fbmod` | Visuals | 276.3 KB | Off | Off |
| **Ultrawide HUD Fix** | `ultrawide-hud-fix.fbmod` | QoL | 33.7 KB | Off | Off |
| **Debug Menu** | `debug-menu.fbmod` | Utility | 77.0 KB | Off | Off |

### Bundled Sidecars & Tool DLLs

- **`gw1-frosty-worker.exe`** (`.NET Framework 4.8`, FrostyToolsuite GW1 SDK): compiles active `.fbmod` v4/v5 load orders into `<GameDir>\ModData\<Profile>`.
- **`dinput8.dll`** (`crates/gw1-dinput8-proxy`): custom DirectInput8 proxy exporting all 6 symbols, lazy loader-lock-safe bootstrap, SHA-256 verification against `<GameDir>\launch_manifest.json`, and strict `GardenGate` XOR `Cypress` mutual exclusion.
- **Bundled Win32 Tool DLLs** (`sidecars/tools/`): `GardenGate_GW1.dll`, `Cypress_GW1.dll`, `PvZ-GW-Map-Loader.dll`, and `GW1-CameraTools.dll`.

---

## Portability & Safety Guarantees

- **Zero Installer & Zero Profile Pollution**: All state, SQLite database (`data/lawnlauncher.db`), logs, and WebView2 profile (`data/webview/`) live strictly inside `<AppRoot>\`. Nothing is written to `%APPDATA%` or `%LOCALAPPDATA%`, and running from `%ProgramFiles%` displays a portability warning.
- **Stock Game File Protection**: `ModData\<Profile>\Data\` and `Patch\` are created as real directories; immutable `.cas`/`.sb` files are hardlinked without elevation, and only read-only leaf subdirectories are junctioned so patched catalogs (`layout.toc`, `cas.cat`, `initfs_Win32`) never overwrite stock EA game files.
- **Warn-Only Guardrails & Automatic Recovery**: Conflicts and Official EA risks surface in a clear modal with **Resolve Automatically** and **Launch Anyway** options (pure static `.fbmod` overlaps stay informational and never block launch). Early crashes (`< 45s` or non-zero exit) offer one-click **Rollback LKG** to your Last Known Good snapshot.
- **Taskbar Window Lifecycle**: Keeps a standard taskbar window with live game-session monitoring and clean `GAME_DATA_DIR` / proxy exit guards.
- **Windows 11 Fluent 2 UI & Accessibility**: Native Mica backdrop, `Segoe UI Variable` typography (zero external webfonts), default **Lawn Green** accent with optional live **Windows System** accent sync, roving arrow-key navigation across tabs/radiogroups, and focus-managed dialogs.
- **Hardened Updates & Private Diagnostics**: Release updates verify HTTPS download URLs and `SHA256SUMS.txt` while streaming directly to disk; exported diagnostics ZIPs redact Windows usernames and configured private server passwords.

---

## Quick Start (End Users)

1. Download the latest `lawnlauncher-v1.0.2-win64-portable.zip` from [GitHub Releases](https://github.com/SirDank/LawnLauncher/releases).
2. Extract to a writable folder outside `C:\Program Files\` (for example, `C:\Games\LawnLauncher\`).
3. Run `lawnlauncher.exe`.
4. Confirm your detected **Plants vs. Zombies: Garden Warfare 1** directory (`PVZ.Main_Win64_Retail.exe`), pick a mode (**Official EA**, **Offline AI**, **GardenGate**, or **Cypress**), and launch.

> **WebView2 Runtime**: Windows 11 includes Evergreen WebView2 out of the box. On Windows 10 machines without it, LawnLauncher detects the missing runtime and offers one-click installation via `winget` (or supports an optional `<AppRoot>\runtime\webview2\` fixed runtime).

---

## Development & Building from Source

### Prerequisites

- **Git LFS** _(only needed when staging or publishing Core Pack mods to the rolling `mod-assets` release)_:
  ```bash
  git lfs install
  git clone https://github.com/SirDank/LawnLauncher.git
  cd LawnLauncher
  git lfs pull
  ```
  > Portable app builds (`cargo xtask package-portable`) do not include `.fbmod` files and do not require Git LFS. Only `cargo xtask stage-mod-assets` and the `Publish Mod Assets` workflow pull LFS objects to upload individual `.fbmod` files to `mod-assets`.
- **Windows 10/11 (x64)** with:
  - Rust toolchain (`MSRV 1.92`, `rustfmt`, `clippy`, `cargo-nextest`, `cargo-deny`)
  - Node.js `>= 22` & npm
  - .NET Framework 4.8 Developer Pack / MSBuild (`dotnet` SDK) for `sidecars/gw1-frosty-worker`
  - Tauri CLI v2 (`cargo install tauri-cli --version "^2"`)

### Workspace Layout

```text
apps/desktop/             # Svelte 5 + Tailwind CSS v4 frontend & Tauri v2 shell (src-tauri/)
crates/gw1-core/          # Config, SQLite DB, models, and warn-only guardrail rules
crates/gw1-fbmod/         # Pure-Rust .fbmod v4/v5 binary header parser & overlap scanner
crates/gw1-frosty-bridge/ # Frosty sidecar orchestration, NTFS hardlinks/leaf junctions, ModData safety
crates/gw1-dinput8-proxy/ # Custom dinput8.dll proxy (6 exports, SHA-256 check, GardenGate XOR Cypress)
crates/gw1-launcher/      # 4 launch modes, 8 offline + 18 server presets, session guard, managed Cypress server
crates/gw1-assets/        # Manifest sync, resumable SHA-256 mod-assets fetcher, archive importer, atomic self-updater
crates/xtask/             # CI gate runner (`cargo xtask ci`), lightweight portable ZIP packager, and mod-assets stager
sidecars/gw1-frosty-worker/ # Headless .NET Framework 4.8 FrostyModExecutor CLI
sidecars/tools/           # Bundled Win32 tool DLLs (GardenGate, Cypress, Map Loader, CameraTools)
assets/mods/core/         # Source Core Pack .fbmod files for publishing to the standing `mod-assets` release
mods-manifest.json        # Authoritative SHA-256 & metadata catalog for mods and tools
```

### Common Commands

```bash
# Run full Windows CI suite (rustfmt, clippy, cargo-deny, eslint, svelte-check, npm test, vite build, nextest, sidecars)
cargo xtask ci

# Build lightweight portable ZIP (app + Frosty SDK + 4 tool DLLs; zero .fbmod files; <= 150 MiB cap)
cargo xtask package-portable

# Stage individual static-named .fbmod files + mods-manifest.json for the standing `mod-assets` release
cargo xtask stage-mod-assets --source-dir assets/mods/core --out-dir dist/mod-assets

# Build slim first-party-only portable ZIP (for code-signing / lightweight distribution)
cargo xtask package-portable --first-party-only

# Frontend-only checks (works on Linux, macOS, and Windows)
npm --workspace=apps/desktop run format:check
npm --workspace=apps/desktop run lint
npm --workspace=apps/desktop test
npm --workspace=apps/desktop run build
```

---

## License & Attribution

LawnLauncher is licensed under the **GNU General Public License v3.0 only (`GPL-3.0-only`)**. See [`LICENSE`](LICENSE) for the full license text and [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) for upstream copyright notices covering FrostyToolsuite, GardenGate, Cypress, PvZ GW Map Loader, GW1 CameraTools, and bundled community `.fbmod` authors.

_LawnLauncher is an independent, fan-made open-source project and is not affiliated with, endorsed by, or sponsored by Electronic Arts Inc. or PopCap Games._
