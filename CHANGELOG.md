# Changelog

All notable changes to **LawnLauncher** are documented in this file.

## [1.0.2] - 2026-12-09

### Mod Delivery, CI & Launch Reliability
- **Auto-Sync Missing Mods on Launch**: `launch_gw1` and `start_cypress_server` now download missing `auto_on_setup` Core Pack mods from `mod-assets` (with SHA-256 verification and `frosty://progress` / `assets://progress` events) before compiling `ModData`, instead of failing on fresh lightweight installs or skipping missing files.
- **Windows File & Clippy Fixes**: Rejected unrooted Windows drive prefixes (such as `C:drive.fbmod`) in `sanitize_filename` and cleared Clippy's `permissions_set_readonly_false` check in `replace_file_from_part`.
- **Version & Contract Alignment**: Synchronized workspace manifests to `1.0.2` and aligned `AGENTS.md`, `THIRD-PARTY-NOTICES.md`, `README.md`, and plugin skills with the decoupled `<= 150 MiB` portable bundle + rolling `mod-assets` release flow.

## [1.0.1] - 2026-12-08

### Security & Reliability
- **Hardened Self-Updater**: Enforced strict HTTPS GitHub Release asset URL validation (preventing SSRF/host spoofing), streaming ZIP downloads directly to disk with a 1 GiB archive cap, 2x free-disk-space preflight check, 128 MiB per-entry cap, ZIP header consistency validation (`validate_header_consistency`), and control-character rejection in PowerShell swapper path escaping.
- **Privacy-Safe Diagnostics Export**: Redacted Windows profile paths/usernames and configured private server passwords (`--password`, `server_password`, `password`) before writing exported diagnostics ZIP archives.
- **Strict External URL & Path Validation**: Tightened URL allowlists across backend commands and manifest checks, and validated mod archive filenames and staging paths against traversal.

### UI & Usability
- **Fluent 2 Interface Polish**: Refined typography hierarchy, surface elevation, spacing, and alignment across Play, Mods, Diagnostics, and Settings in both Dark and Light themes (with Lawn Green default and optional live Windows accent sync).
- **Clearer Mode Controls**: Tightened mode cards, status indicators, and primary actions across Official EA, Offline AI, GardenGate Listen Host/Join, and Cypress Managed Server/Join without cluttering the viewport.
- **Accessibility**: Added roving arrow-key navigation for tabs and radio groups, proper ARIA roles/labels, and focus management across modals.
- **Refreshed Documentation & Screenshots**: Updated README screenshots, button labels, and preset summaries to match the 2-preset (**Official** / **Private**) architecture and 13 bundled Core Pack mods.

### Mod Delivery & Lightweight Portable Releases
- **Decoupled Rolling `mod-assets` Release**: Portable release ZIPs and CI build artifacts no longer bundle `.fbmod` files (`<= 150 MiB` cap enforced in `xtask`), keeping app updates lightweight and preserving local `mods/` across updates.
- **Static Filenames & SHA-256 Delta Auto-Sync**: Standardized all 13 Core Pack mods onto static, version-free filenames (`gw2-abilities-in-gw1.fbmod`, `pvz-gw1-graveyard-ops.fbmod`, etc.) hosted individually (unpacked) on the standing `mod-assets` release alongside `mods-manifest.json`. LawnLauncher checks local SHA-256 digests on startup and via the new **Sync Mods** button, downloading only missing or outdated mods and migrating legacy filenames in-place.
- **Publishing Tooling**: Added `cargo xtask stage-mod-assets` (with Git LFS pointer detection and legacy filename mapping) and updated the `Publish Mod Assets` workflow to upload unpacked static-named `.fbmod` files and `mods-manifest.json`.

### Build & Tooling
- **Version Sync**: Aligned workspace Rust crates, `Cargo.lock`, Tauri config, desktop frontend, and `.NET 4.8` Frosty worker metadata to `1.0.1`.
- **Engineering Skills**: Added focused repository skills under `.agents/plugins/lawnlauncher/skills/` covering Rust/Tauri/Windows security audits, Fluent 2 UI craft, and release quality gates.

## [1.0.0] - 2026-12-06

### Initial Portable Release
- Portable Windows 10/11 launcher (`lawnlauncher.exe`) built on Tauri v2, Svelte 5, Tailwind CSS v4, and a `.NET Framework 4.8` Frosty `ModData` worker (`gw1-frosty-worker.exe`).
- Four GW1 launch modes (**Official EA**, **Offline AI**, **GardenGate**, **Cypress**) with automatic `dinput8.dll` proxy isolation, 2 streamlined mod presets (**Official** and **Private**), and 13 bundled Core Pack `.fbmod` mods.
- Unprivileged NTFS hardlinks and leaf-only directory junctions to protect stock EA game catalogs, warn-only launch guardrails, and automatic 45-second Last Known Good (LKG) rollback.
