## Summary
<!-- Describe what changed and why. Reference any milestone or issue. -->

## Decisions & Scope Check
- [ ] Aligns with `AGENTS.md` (GW1-only, GPL-3.0, portable-only, warn-only guardrails)
- [ ] Preserves upstream GPL-3.0 copyright notices where applicable
- [ ] Zero installer artifacts (`.msi` / `-setup.exe`), zero oversized (`> 350 MiB`) or untracked mod binaries (large `.fbmod` files tracked via Git LFS), and zero `%APPDATA%` / `%LOCALAPPDATA%` writes

## Verification
- [ ] `cargo xtask ci` (or `cargo fmt --check`, `cargo clippy`, `cargo nextest`, `svelte-check`) passes on Windows
