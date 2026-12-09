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
2. **Lightweight Portable Packaging (`cargo xtask package-portable`) & Caching**:
   - Portable CI (`ci.yml`) and app builds (`release-portable.yml`) share `Swatinem/rust-cache` (`shared-key: "win-x64"`) plus NuGet, `actionlint`, `msedgedriver`, and `_npx` caches; zero Git LFS or `.fbmod` assets live in git (`mod-assets` uploads happen manually via `cargo xtask stage-mod-assets --source-dir <dir>` + `gh release upload mod-assets`). In CI after `cargo xtask ci`, invoke `target\debug\xtask.exe package-portable --tag smoke --skip-sidecars` to avoid rebuilding sidecars twice.
   - Build Tauri strictly with `--no-bundle` (`bundle.active = false`) and enforce the `<= 150 MiB` lightweight ZIP cap (zero `.fbmod` files or `assets/screenshots/` allowed in portable ZIPs; `--first-party-only` stays `<= 50 MiB`).
   - Fail immediately if any `*.msi` or `*-setup.exe` appears in `dist/`.
   - Generate `dist/SHA256SUMS.txt` alongside `lawnlauncher-<tag>-win64-portable.zip`.
3. **Isolation Smoke Test (`cargo xtask verify-portable-isolation`)**:
   - Launch the built portable `lawnlauncher.exe` from a clean temp folder via `tauri-driver` + WebdriverIO.
   - On elevated Windows runners (`runneradmin`), invoke via `gsudo --integrity Medium` so WebView2 honors `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`.
   - Assert zero files or folders are created under `%APPDATA%` or `%LOCALAPPDATA%` for LawnLauncher, and confirm `data\webview\` initializes beside the executable.
