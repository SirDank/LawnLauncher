---
name: gpl-license-compliance
description: >-
  Guides GPL-3.0 license compliance, upstream copyright header retention, SignPath Foundation readiness, and cargo-deny license checks across FrostyToolsuite, GardenGate, and Cypress integrations. Use when importing upstream code, adding Cargo/npm dependencies, preparing releases, or touching LICENSE/NOTICE files. Don't use for routine UI tweaks or unit tests without dependency changes.
---

# GPL-3.0 & Release Compliance

## Compliance Rules
1. **License Alignment**: LawnLauncher is licensed under **GPL-3.0** (see root `LICENSE`). Never reintroduce MIT headers or proprietary/closed-source dependencies incompatible with GPL-3.0.
2. **Preserve Upstream Notices**: Whenever referencing, adapting, or integrating code from `FrostyToolsuite`, `FrostyToolsuiteGW1Linux`, `GardenGate`, or `Cypress`, keep all original copyright headers and GPL-3.0 license notices intact.
3. **Bundling & SignPath Separation**: Lightweight portable ZIPs (`cargo xtask package-portable`, `<= 150 MiB` cap, excluding `.fbmod` files and `assets/screenshots/`) bundle headless Frosty SDK assemblies (`sidecars/gw1-frosty-worker/lib/`) and all 4 tool DLLs (`sidecars/tools/`). The 13 curated Core Pack `.fbmod`s are hosted individually on the standing `mod-assets` rolling release (with zero `.fbmod`s or Git LFS in the repo; stage local updates via `cargo xtask stage-mod-assets --source-dir <dir>` and upload via `gh release upload mod-assets`). Strict SignPath Foundation builds MUST pass `--first-party-only` (`<= 50 MiB` cap) so only `lawnlauncher.exe`, `tools/dinput8.dll`, and `tools/gw1-frosty-worker.exe` ship.
4. **Automated Checks**: Run `cargo deny check` before adding dependencies and ensure `CODE_OF_CONDUCT.md`, `LICENSE`, and `SHA256SUMS.txt` remain valid before tagging releases.
