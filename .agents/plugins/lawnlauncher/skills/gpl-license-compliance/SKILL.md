---
name: gpl-license-compliance
description: >-
  Guides GPL-3.0 license compliance, upstream copyright header retention, SignPath Foundation readiness, and cargo-deny license checks across FrostyToolsuite, GardenGate, and Cypress integrations. Use when importing upstream code, adding Cargo/npm dependencies, preparing releases, or touching LICENSE/NOTICE files. Don't use for routine UI tweaks or unit tests without dependency changes.
---

# GPL-3.0 & Release Compliance

## Compliance Rules
1. **License Alignment**: LawnLauncher is licensed under **GPL-3.0** (see root `LICENSE`). Never reintroduce MIT headers or proprietary/closed-source dependencies incompatible with GPL-3.0.
2. **Preserve Upstream Notices**: Whenever referencing, adapting, or integrating code from `FrostyToolsuite`, `FrostyToolsuiteGW1Linux`, `GardenGate`, or `Cypress`, keep all original copyright headers and GPL-3.0 license notices intact.
3. **SignPath Separation**: Keep third-party game-hooking DLLs (`GardenGate`, `Cypress`, `PvZ-GW-Map-Loader`, `GW1-CameraTools`) and third-party `.fbmod` packs in the separate `mod-assets` GitHub Release (fetched on demand via `mods-manifest.json`), NOT inside the signed `lawnlauncher-<tag>-win64-portable.zip`.
4. **Automated Checks**: Run `cargo deny check` before adding dependencies and ensure `CODE_OF_CONDUCT.md`, `LICENSE`, and `SHA256SUMS.txt` remain valid before tagging releases.
