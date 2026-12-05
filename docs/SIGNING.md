# Code Signing, Microsoft WDSI & Release Checksums

Portable release builds currently ship **unsigned** via [.github/workflows/release-portable.yml](../.github/workflows/release-portable.yml) until SignPath Foundation approval and signing hooks are enabled.

## 1. Signed App Scope (`SignPath` Boundary)

To stay eligible for **SignPath Foundation** open-source code signing and prevent accidental signing of third-party binaries:
- Only **first-party LawnLauncher binaries** inside the portable ZIP (`< 50 MiB` cap enforced by `crates/xtask`) are signed:
  - `lawnlauncher.exe`
  - `tools/dinput8.dll`
  - `tools/gw1-frosty-worker.exe`
- Third-party game-hooking DLLs (`GardenGate_GW1.dll`, `Cypress_GW1.dll`, `PvZ-GW-Map-Loader.dll`, `GW1-CameraTools.dll`) and `.fbmod` mods stay outside the release ZIP (`cargo xtask package-portable` actively blocks staging them). Unsigned portable releases bundle the headless `FrostyToolsuiteGW1Linux` runtime assemblies staged in `sidecars/gw1-frosty-worker/lib/` into `tools/` for out-of-the-box `.fbmod` support; for any future **SignPath Foundation** application/pipeline, exclude `sidecars/gw1-frosty-worker/lib/` during the signed build or apply an explicit upstream-provenance review first.
- Repository prerequisites for SignPath Foundation:
  - Public `GPL-3.0-only` repository ([LICENSE](../LICENSE), [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md), [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md))
  - Reproducible release artifacts uploaded via `actions/upload-artifact` from protected GitHub Actions workflows

## 2. Post-Signing `SHA256SUMS.txt` Regeneration (Critical for Updater)

`gw1-assets` (`verify_zip_against_sha256sums` in `crates/gw1-assets/src/updater.rs`) validates downloaded portable update ZIPs against `SHA256SUMS.txt` on every release.

If you re-pack or sign `lawnlauncher.exe`, `tools/dinput8.dll`, or `tools/gw1-frosty-worker.exe` inside the portable ZIP **after** `cargo xtask package-portable`, you **must** regenerate `SHA256SUMS.txt` over the final published ZIP using `<64-hex>  <filename>` formatting before uploading the GitHub Release assets:

```powershell
Get-FileHash dist\*.zip -Algorithm SHA256 |
  ForEach-Object { "$($_.Hash.ToLower())  $(Split-Path $_.Path -Leaf)" } |
  Out-File -FilePath dist\SHA256SUMS.txt -Encoding ascii
```

Do not upload an unsigned `SHA256SUMS.txt` alongside a signed ZIP or in-app self-updates will reject the download with a checksum mismatch.

## 3. Proactive Microsoft WDSI Submission (SmartScreen & Defender)

Custom Rust proxy DLLs (`dinput8.dll`) and packed Tauri executables commonly trigger heuristic warnings before gaining SmartScreen reputation. On **every** public release tag (`v*.*.*`):

1. Download the final release portable ZIP from GitHub Releases and verify its SHA-256 matches `SHA256SUMS.txt`.
2. Submit the release binaries through the **Microsoft Windows Defender Security Intelligence (WDSI)** developer/software developer portal (`https://www.microsoft.com/en-us/wdsi/filesubmission`):
   - **Role**: Software developer
   - **Primary binary**: `lawnlauncher.exe` (and `tools/dinput8.dll` as a separate submission if flagged)
   - **Detection/classification**: Incorrectly detected as malware / false positive
   - **Note**: Explain that LawnLauncher is a GPL-3.0 open-source portable mod manager for *Plants vs. Zombies: Garden Warfare* built with Tauri v2 + Rust, and `dinput8.dll` forwards DirectInput8 calls cleanly to `System32\dinput8.dll` while loading SHA-256-verified mods from `launch_manifest.json` (source linked to `https://github.com/SirDank/LawnLauncher`).
3. Re-check Microsoft Security Intelligence definition status until marked clean before announcing the release broadly.
