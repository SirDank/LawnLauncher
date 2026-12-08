---
name: security-audit-hardening
description: >-
  Security hardening and threat-modeling checklist for LawnLauncher across Rust IPC
  commands, streaming updater downloads, archive extraction, Win32 dinput8 proxy
  verification, PowerShell swapper scripts, and diagnostics redaction. Use when
  auditing or modifying network downloads, file imports, Tauri commands, process
  spawning, or log export.
---

# LawnLauncher Security Audit & Hardening

Distilled for LawnLauncher's portable Rust + Tauri v2 + Win32 attack surface. Apply these checks before shipping any change that touches URLs, archives, child processes, DLL loading, or user logs.

## 1. Boundary & URL Validation (`apps/desktop/src-tauri`, `crates/gw1-assets`)
- **Parse, never prefix-check**: Always validate external URLs with `reqwest::Url::parse`. Require `https`, reject embedded credentials (`username`/`password`), reject whitespace or ASCII control characters, and match against an explicit host allowlist (`github.com`, `nexusmods.com`, `gamebanana.com`, `dankware.alwaysdata.net`, `buymeacoffee.com`).
- **Release updater URLs**: Restrict `apply_app_update` to `https://github.com/SirDank/LawnLauncher/releases/download/...` with no `..` path segments, verifying `SHA256SUMS.txt` before staging any binary.
- **No dynamic shell interpolation**: Never pass user-supplied strings or unvalidated URLs to `cmd.exe`, PowerShell, or GitHub Actions `run:` blocks (in workflows, pass `${{ inputs.* }}` via `env:`).

## 2. Streaming Downloads & Archive Extraction (`crates/gw1-assets`)
- **Stream to `.part` with caps**: Never buffer full update ZIPs into RAM with `.bytes().await`. Stream chunks directly to disk, enforce a hard byte ceiling (1 GiB for app updates), check `2x` free disk space beforehand, and atomically rename after SHA-256 verification.
- **Zip-slip, bombs & Windows device names**:
  - Require `enclosed_name()` / canonical relative paths on every archive entry.
  - Cap per-entry and total extracted bytes using `Read::take` (128 MiB per file in app updates; 1.5 GiB per `.fbmod` / 3 GiB total in mod imports).
  - Never follow symlinks (`WalkDir::follow_links(false)` + `!entry.path_is_symlink()`) when scanning `tar.exe`-extracted temp directories.
  - Sanitize filenames against path separators, `:`, trailing dots/spaces, control chars, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`).
- **Bounded binary parsing (`crates/gw1-fbmod`)**: Reject oversized counts/lengths before allocating and use `SeekFrom::Current` skips for unread `Res` metadata.

## 3. Process, Proxy & PowerShell Safety (`crates/gw1-dinput8-proxy`, `crates/gw1-launcher`)
- **PowerShell swapper escaping**: Reject `\r`, `\n`, and `\0` in paths passed to `escape_ps_single_quoted`, then double single quotes (`'` -> `''`) inside single-quoted literals.
- **Proxy DLL integrity**: Verify manifest-pinned SHA-256 hashes before chain-loading any DLL, enforce `GardenGate` XOR `Cypress` mutual exclusion, and keep `DllMain` free of `LoadLibraryW` and file I/O (Win32 loader lock).
- **Zero-trust `ModData` isolation**: Never junction `<GameDir>\ModData\<Profile>\Data` or `Update\Patch\Data` directly to stock `<GameDir>`; hardlink immutable `.cas`/`.bin` blobs only and unlink nested junctions before deleting `ModData\`.
- **Async lock hygiene**: Drop every `std::sync::MutexGuard` before `.await` in Tauri commands.

## 4. Diagnostics Privacy Redaction (`crates/gw1-launcher`)
- Before writing `diagnostics-summary.json` or bundling logs into an exported ZIP, redact:
  - OS usernames (`USERNAME` / `USER`) **case-insensitively** across Windows and Linux paths.
  - Configured private server passwords (`gardengate.server_password`, `cypress.server_password`) if non-empty.
- Never log secrets, EA tokens, or raw credentials in `lawnlauncher.log` or toast messages.

## 5. Verification Checklist
- Run `cargo test --workspace` covering URL rejection, reserved Windows filenames, control-char PowerShell path rejection, and case-insensitive password/username redaction.
- Run `cargo deny check` and `cargo clippy --workspace --all-targets -- -D warnings`.
