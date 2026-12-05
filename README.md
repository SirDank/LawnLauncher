# LawnLauncher

Portable, Windows-native mod manager, offline AI bot launcher, and private-server launch hub for **Plants vs. Zombies: Garden Warfare 1** (`PVZ.Main_Win64_Retail.exe`).

> [!NOTE]
> **Active Implementation**: Core workspace crates, custom `dinput8.dll` proxy, `.NET Framework 4.8` Frosty sidecar (`sidecars/gw1-frosty-worker/lib/`), Tauri v2 + Svelte 5 Fluent 2 desktop UI, and Windows CI/release workflows are implemented per [docs/DECISIONS.md](docs/DECISIONS.md). Place third-party tool DLLs in `sidecars/tools/` and `< 100 MB` Core `.fbmod`s in `assets/mods/core/` before running `cargo xtask package-portable`.

## Key Features

- **Zero-Installer Portable Design**: Runs from any user-writable folder (`C:\Games\LawnLauncher\`, etc. — never `%ProgramFiles%`) with isolated `data/webview/` storage and zero `%APPDATA%` / `%LOCALAPPDATA%` leaks.
- **Custom Rust `dinput8.dll` Proxy Chain-Loader**: Eliminates `dinput8.dll` filename collisions between `GardenGate`, `Cypress`, and `GW1 Cinematic Tools`, while chain-loading `PvZ-GW-Map-Loader.dll` without third-party injectors. Unstaged completely on Official EA launches.
- **Hybrid Frosty Mod Pipeline**: Fast native Rust `.fbmod` (v4 & v5) header/conflict inspector paired with a headless `.NET Framework 4.8` Frosty worker (`gw1-frosty-worker.exe`) and safe unprivileged NTFS Directory Junctions / hardlinks — keeping `ModData\<Profile>\Data` isolated from stock game catalogs with zero UAC needed for Private/Offline play.
- **Four Launch Modes**:
  1. **Official EA** (0-UAC Vanilla, or RAII session-scoped `GAME_DATA_DIR` with EA App DRM relaunch monitoring for safe client mods)
  2. **Offline AI (`PrivatePlay`)** (automated `PvZ-GW-Map-Loader.dll` + Map/Mode presets)
  3. **GardenGate** (local / host / direct-IP co-op)
  4. **Cypress** (local / host / direct-IP sessions)
- **Tiered Mod Delivery & Automated Curated Matching**: Bundles Frosty SDK, all 4 tool DLLs (`sidecars/tools/`), and `< 100 MB` Core `.fbmod` mods (`assets/mods/core/`) straight into the portable ZIP. Heavy `>= 100 MB` mods (`UI Remastered`, `Fresh-Bloom Remastered`, `Graveyard Ops`) link directly to Nexus Mods / GameBanana and automatically match into their curated cards via Drag & Drop, **Import Mod**, or one-click **Scan Downloads** (`.fbmod`/`.zip`/`.rar`/`.7z` up to 1.5 GB). Includes warn-only conflict/mode guardrails, Diagnostics + 45s LKG Crash Rollback, and atomic detached self-updates with `*.bak` rollback.

## Tech Stack

- **Desktop Shell**: Tauri v2 (`>= 2.13`, Rust MSRV `1.92`) + Svelte 5 + TypeScript + Tailwind CSS v4 (Windows 11 Mica via `window-vibrancy 0.8` & Fluent 2 tokens; WebView2 destroyed to tray on launch for `< 10 MB` RAM)
- **Core Backend**: Rust Cargo workspace (`gw1-core`, `gw1-fbmod`, `gw1-frosty-bridge`, `gw1-launcher`, `gw1-assets`, `gw1-dinput8-proxy`, `xtask`)
- **Frosty Worker Sidecar**: Stripped `.NET Framework 4.8` CLI (`sidecars/gw1-frosty-worker`)

## Project Documentation

- **[docs/DECISIONS.md](docs/DECISIONS.md)** — Authoritative locked decisions, verified `.fbmod` fixtures, and handoff spec
- **[docs/SIGNING.md](docs/SIGNING.md)** — SignPath Foundation scope, post-signing `SHA256SUMS.txt` regeneration, and Microsoft WDSI submission guide
- **[docs/research/gemini-neon-deep-research.txt](docs/research/gemini-neon-deep-research.txt)** — Primary architecture, crate map, Antigravity context pyramid, and CI blueprint
- **[docs/research/chat-gpt-deep-research-report.md](docs/research/chat-gpt-deep-research-report.md)** — Companion engineering summary

## Development Prerequisites (Windows)

- **Rust**: `stable` (`x86_64-pc-windows-msvc`, pinned via `rust-toolchain.toml`) + MSVC Build Tools
- **Node.js**: Node 24 LTS (`npm`)
- **.NET**: .NET SDK / `.NET Framework 4.8` Developer Pack (for building `sidecars/gw1-frosty-worker`)
- **Optional Antigravity MCP Tools**: `cargo install rust-analyzer-mcp` (plus `npx` for `@hypothesi/tauri-mcp-server`)

## License

Licensed under the **GNU General Public License v3.0** ([LICENSE](LICENSE)) to remain cleanly compatible with upstream GPL-3.0 projects (`FrostyToolsuite`, `GardenGate`, `Cypress`). All upstream copyright notices are preserved intact.

*LawnLauncher requires a legitimate PC copy of Plants vs. Zombies: Garden Warfare 1 and is not affiliated with Electronic Arts or PopCap Games.*
