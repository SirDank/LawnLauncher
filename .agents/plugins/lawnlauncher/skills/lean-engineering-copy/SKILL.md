---
name: lean-engineering-copy
description: >-
  Minimalist engineering discipline, deduplication, evidence-first verification,
  and plain-language humanizer copy rules for LawnLauncher code, UI strings, and
  documentation. Use on every feature, refactor, release bump, or documentation
  update.
---

# LawnLauncher Lean Engineering & Copy Craft

Distilled engineering and writing habits to keep LawnLauncher small, maintainable, honest, and easy to read.

## 1. Engineering Discipline
- **Simplicity first**: Write the smallest idiomatic solution that satisfies the real requirement. Do not introduce speculative traits, plugin registries, or multi-game abstractions outside GW1 (`PVZ.Main_Win64_Retail.exe`).
- **Surgical edits & zero drive-by churn**: Touch only files directly tied to the task. Leave unrelated formatting, lockfiles (`package-lock.json`), and working modules undisturbed.
- **Deduplicate shared flows**: When two call sites share non-trivial orchestration (e.g., Frosty `ModData` compilation in `commands.rs` or GardenGate/Cypress server forms in `PlayView`), extract one focused helper or parameterized component with clear boundaries.
- **Pure logic + fast unit tests**: Keep parsing, sorting, validation, URL checks, redaction, and keyboard index math in pure functions covered by `cargo test` and `node:test`.

## 2. Evidence-First Verification
- Never claim a check passed without running it after the **final** edit.
- Separate **Verified on Host OS** from **Deferred to Windows CI / Local Windows** honestly (on Linux containers, never claim Win32 runtime launches, Mica vibrancy, `.exe` sidecar `--self-test`, or `tauri-driver` executed).
- When bumping a release version, synchronize all runtime manifests (`Cargo.toml`, `package.json`, `apps/desktop/package.json`, `apps/desktop/src-tauri/tauri.conf.json`, `sidecars/gw1-frosty-worker/gw1-frosty-worker.csproj`, `.agents/plugins/lawnlauncher/plugin.json`, `mockBackend.ts`, `App.svelte`, and living docs) while keeping wire-protocol cache keys (`WORKER_PROTOCOL_VERSION`) stable across patch releases so users keep compiled `ModData` caches.

## 3. Plain-Language Copy (Anti-AI-Slop Checklist)
Apply to UI labels, toasts, error messages, and Markdown documentation:
- **Prefer direct verbs and concrete facts**: Write `"Pick a launch mode"` or `"Enter a player name to join"` instead of inflated phrasing like `"seamlessly configure your experience"`.
- **Ban filler & hype**: Never use marketing clichés (`seamless`, `robust`, `comprehensive`, `cutting-edge`, `elevate`, `delve`, `streamline`, `effortless`, `next-generation`).
- **Match user vocabulary**: In UI copy, explain what happens next in plain English (avoid internal filenames or implementation jargon unless a diagnostic log path is directly actionable, like `dinput8-proxy.log`).
- **Keep docs synchronized with code**: Verify counts (e.g., 87 curated mods in `mods-manifest.json`, 25 Official / 29 Private defaults, 2 presets, 8 offline + 18 server presets), version tags, and CLI commands directly against source before finishing.
