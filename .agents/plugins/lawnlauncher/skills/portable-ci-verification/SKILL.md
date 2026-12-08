---
name: portable-ci-verification
description: >-
  Guides running and maintaining cargo xtask ci, Windows CI workflows, WebdriverIO + tauri-driver portable-isolation smoke tests, and atomic portable release packaging. Use when editing crates/xtask, .github/workflows/*, WebdriverIO E2E tests, or debugging CI failures. Don't use for GW1 mod format parsing or gameplay guardrails.
---

# Portable CI & Isolation Verification

## Verification Gates
1. **Single-Command Local Gate**: Run `cargo xtask ci` (or individual gates when iterating):
   - `cargo fmt --all --check`
   - `cargo clippy --workspace --all-targets --locked -- -D warnings`
   - `cargo deny check`
   - `npm run format:check` (`prettier --check`), `npm run lint` (`eslint` + `svelte-check`), `npm test` (`tsx --test src/lib/rules.test.ts`), `npm run build`
   - `cargo nextest run --workspace --profile ci`
   - `actionlint` (in GitHub CI `.github/workflows/*.yml`)
   - `build-sidecars` (`cargo build -p gw1-dinput8-proxy --release`, `dotnet build ...`, `--self-test` on Windows)
   - `cargo xtask gen-manifest --check-only`
2. **Portable Packaging (`cargo xtask package-portable`)**:
   - Ensure Git LFS objects (`assets/mods/core/*.fbmod`) are pulled (`lfs: true` in GitHub Actions) before packaging.
   - Build Tauri strictly with `--no-bundle` (`bundle.active = false`) and enforce `<= 350 MiB` per mod / `<= 850 MiB` default ZIP caps (`assets/screenshots/` excluded from ZIP; `--first-party-only` stays `<= 50 MiB`).
   - Fail immediately if any `*.msi` or `*-setup.exe` appears in `dist/`.
   - Generate `dist/SHA256SUMS.txt` alongside `lawnlauncher-<tag>-win64-portable.zip`.
3. **Isolation Smoke Test (`cargo xtask verify-portable-isolation`)**:
   - Launch the built portable `lawnlauncher.exe` from a clean temp folder via `tauri-driver` + WebdriverIO.
   - On elevated Windows runners (`runneradmin`), invoke via `gsudo --integrity Medium` so WebView2 honors `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`.
   - Assert zero files or folders are created under `%APPDATA%` or `%LOCALAPPDATA%` for LawnLauncher, and confirm `data\webview\` initializes beside the executable.
