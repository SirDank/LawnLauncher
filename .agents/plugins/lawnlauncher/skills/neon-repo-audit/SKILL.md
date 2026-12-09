---
name: neon-repo-audit
description: >-
  Full-repository audit, bug-fix, optimization, all-markdown documentation sync, and
  environment-scoped verification runbook for Google AI Studio / Neon (including Linux
  containers). Use when asked to read the entire LawnLauncher repo, fix issues, optimize
  crates/sidecars/frontend/CI, update all .md files, and verify cleanly without claiming
  Windows-only runtime checks on Linux.
---

# Google AI Studio / Neon — Full-Repo Audit & Optimization

## 1. Environment & Git Preflight
1. Inspect workspace state (`git status --short`). If clean and remote tracking is configured, pull/rebase cleanly (`git pull --rebase`); otherwise work from the checked-out workspace state without discarding intentional local assets.
2. Identify the host OS immediately (`uname -s`):
   - **Linux container**: Rust/Web cross-compilation, `cargo fmt`/`clippy`/`deny`/`nextest`, `gen-manifest --check-only`, Svelte `check`/`test`/`build`/`npm audit`, and `dotnet build` (`net48` reference assemblies) can run; Windows-only execution (Win32 runtime launches, Windows 11 Mica/WebView2 rendering, `.exe` sidecar `--self-test`, `tauri-driver` + `msedgedriver` isolation tests, live `PVZ.Main_Win64_Retail.exe`) **cannot** run.

## 2. Preserve Intentional Repo Baseline (Do Not Revert)
- Checked-in headless Frosty SDK (`sidecars/gw1-frosty-worker/lib/`, including `Profiles/PVZ1SDK.dll` and `Plugins/*.dll`) and `.gitignore` anchored `/profiles/`.
- Committed third-party tool DLLs (`sidecars/tools/*.dll`) bundled in the `<= 150 MiB` lightweight portable ZIP (with zero `.fbmod` files or `assets/screenshots/` included), plus all 13 curated Core Pack `.fbmod`s (`assets/mods/core/*.fbmod`, `<= 350 MiB` per mod with the 2 large mods tracked via Git LFS) staged under static filenames onto the standing `mod-assets` rolling release.
- Root `LICENSE` (`GPL-3.0-only`), upstream copyright notices (`THIRD-PARTY-NOTICES.md`), and authoritative engineering contract in `AGENTS.md` (with `docs/` permanently removed).

## 3. Codebase-Wide Audit & Optimization Checklist
Work crate-by-crate; fix correctness hazards first, then trim bloat/redundant I/O/allocations while keeping code minimal and 100-column `rustfmt` clean:

1. **Core, Parsing & Assets (`crates/gw1-core`, `crates/gw1-fbmod`, `crates/gw1-assets`)**:
   - Use `thiserror` typed errors (`anyhow` only in `xtask`/entrypoints).
   - Verify bounded `.fbmod` v4/v5 reads (`SeekFrom::Current` skips, `resource_index == -1` handling, `resources[0]` icon extraction).
   - Enforce `validate_profile_id` path traversal guards, whitespace-free `asset_filename`, `1:1` mode-locked profiles (`LaunchMode::locked_profile_id`), idempotent default mod seeding, layer-priority auto-sort, and stale manifest pruning (`prune_removed_manifest_mods`).
2. **Proxy, Bridge & Launcher (`crates/gw1-dinput8-proxy`, `crates/gw1-frosty-bridge`, `crates/gw1-launcher`)**:
   - Zero `LoadLibraryW` or file I/O inside `DllMain`; export all 6 DirectInput8 symbols in `dinput8.def`; check manifest SHA-256 digests and `GardenGate` XOR `Cypress` mutual exclusion.
   - Keep `ModData/<Profile>/Data/` and `Update/Patch/Data/` real directories (hardlink immutable blobs only; junction read-only leaves only; unlink junctions before delete).
   - Concurrently drain sidecar `stdout`/`stderr`; wrap Official EA Modded `HKCU` `GAME_DATA_DIR` mutations in `SessionGuard`.
3. **Frosty `.NET 4.8` Sidecar (`sidecars/gw1-frosty-worker`)**:
   - Maintain `SetDllDirectory("ThirdParty")` + `AssemblyResolve`, in-memory `Config.Current`, `Environment.CurrentDirectory` cache switch *after* `TypeLibrary.Initialize` and *before* `FileSystem.Initialize`, `!proc.HasExited` zombie guard, `ReparsePoint` unlinking, throttled NDJSON, and explicit non-zero failure exits.
4. **Tauri v2 + Svelte 5 Desktop UI (`apps/desktop`)**:
   - Never hold `std::sync::MutexGuard` across `.await`; keep `mcp-bridge` gated behind `#[cfg(debug_assertions)]`; keep `.transparent(true)` Mica canvas, embedded `tray_32x32.rgba`, `data/webview/` isolation, `bundle.active = false`, and taskbar-only window lifecycle (no tray-destroy).
   - Use Svelte 5 runes (`$state`/`$derived`/`$effect` cleanup), keep `editingProfileId` decoupled from Play `activeMode`, omit `SHA-256` footers / `"Download from ..."` copy from mod cards and manifest descriptions, and verify keyboard accessibility (`fluent-ui-craft-a11y`) plus URL/archive/redaction boundaries (`security-audit-hardening`).
5. **CI, Workflows & Packaging (`crates/xtask`, `.github/workflows/*`, `deny.toml`)**:
   - Verify strict `cargo-deny` v2 syntax, `env:` wrapping for workflow inputs (never inline `${{ inputs.* }}` in shell `run:`), zero `.msi`/`-setup.exe`, and `--first-party-only` SignPath separation.

## 4. All-Markdown Documentation Sync
Enumerate every Markdown file in the repository (`git ls-files "*.md"`) and bring every living `.md` document up to date with verified code, versions, file trees, CLI commands, and workflow truth (with zero dangling `docs/` links, following `lean-engineering-copy`):
- Root & Governance: `README.md`, `AGENTS.md`, `CODE_OF_CONDUCT.md`, `THIRD-PARTY-NOTICES.md`
- Sidecars & GitHub Templates: `sidecars/gw1-frosty-worker/README.md`, `.github/PULL_REQUEST_TEMPLATE.md`
- Plugin Rules & Skills: `.agents/plugins/lawnlauncher/rules/AGENTS.md` and every `SKILL.md` under `.agents/plugins/lawnlauncher/skills/*/SKILL.md`

## 5. Verification & Honest Reporting
Run every supported gate after the final edit:
- **Always (Linux & Windows)**:
  - `cargo fmt --all --check`
  - `cargo deny check`
  - `cargo clippy --workspace --all-targets -- -D warnings` (plus `--target x86_64-pc-windows-gnu` on Linux if installed)
  - `cargo nextest run --workspace` (or `cargo test --workspace`)
  - `cargo xtask gen-manifest --check-only`
  - `dotnet build sidecars/gw1-frosty-worker/gw1-frosty-worker.csproj -c Release`
  - In `apps/desktop`: `npm ci && npm test && npm run check && npm run build && npm audit` (plus headless preview console/DOM check if available)
- **Windows CI / Local Windows Only**:
  - `cargo xtask ci`, `gw1-frosty-worker.exe --self-test`, `cargo xtask package-portable`, `cargo xtask verify-portable-isolation`, Mica vibrancy, live `PVZ.Main_Win64_Retail.exe` launch.
- Report **Verified Here** vs **Deferred to Windows CI** explicitly; never claim Windows runtime checks passed on Linux.
