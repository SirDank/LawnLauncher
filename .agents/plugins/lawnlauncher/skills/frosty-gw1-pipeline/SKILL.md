---
name: frosty-gw1-pipeline
description: >-
  Guides native Rust .fbmod (v4 and v5) parsing in crates/gw1-fbmod, headless .NET Framework 4.8 ModData compilation in sidecars/gw1-frosty-worker, and unprivileged NTFS Directory Junctions in crates/gw1-frosty-bridge. Use when working on mod inspection, conflict detection, Frosty worker IPC, or ModData caching. Don't use for DLL proxy injection or UI layout work.
---

# Hybrid Frosty GW1 Pipeline

## Key Format & Pipeline Rules
1. **Parse Both `.fbmod` v4 and v5 (`crates/gw1-fbmod`)**:
   - Validate magic `FROSTY\x00\x01` and support both format **v4** (e.g., `pvz-gw1-graveyard-ops.fbmod` / `pvz-gw1-graveyard-ops-v1.1.fbmod`) and format **v5** (e.g., `FreshBloom.fbmod`, `PrivatePlayGW1.fbmod`, `GW1_fasterloadingtimes.fbmod`) targeting `PVZ.Main_Win64_Retail`.
   - Extract metadata, embedded icon, and touched EBX/Res/Chunk asset manifests for zero-.NET UI display and static overlap warnings.
2. **Headless `.NET 4.8` Worker (`sidecars/gw1-frosty-worker`)**:
   - Target `net48` strictly (pre-installed on Win 10/11); stage headless `FrostyToolsuiteGW1Linux` DLLs, `Profiles/PVZ1SDK.dll`, and `ThirdParty/*.dll` in `sidecars/gw1-frosty-worker/lib/` with `<Link>` copy rules so `.csproj` outputs flat `tools/` layout.
   - Register `SetDllDirectory("ThirdParty")` and `AssemblyResolve` (`tools\`, `ThirdParty\`, `Profiles\`, mapping `"EbxClasses"` -> `Profiles\PVZ1SDK.dll`); initialize `Config.Current` strictly in memory (`UseHardLink = true`) to avoid `%LOCALAPPDATA%\Frosty` writes.
   - Switch `Environment.CurrentDirectory` to portable `data/frosty-cache/` right after `TypeLibrary.Initialize(true)` and **before** `FileSystem.Initialize()` so `sdk.log`, `Caches/pvz1.cache`, and `executor.log` never write into `tools/` or `<GameDir>`.
   - Filter `Process.GetProcessesByName("PVZ.Main_Win64_Retail")` with `!proc.HasExited` so exited Windows zombie handles do not falsely block builds, and coalesce numeric-only `FrostyTaskLogger` updates to avoid flooding NDJSON stdout.
3. **Safe Unprivileged NTFS Junctions & Cache (`crates/gw1-frosty-bridge`)**:
   - Compile ModData to `<GameDir>\ModData\<Profile>` keeping `Data\` and `Patch\` as real directories (NEVER junction top-level `Data\` directly to `<GameDir>\Data`, which would corrupt stock catalogs).
   - Hardlink untouched immutable archive blobs (`.cas`/`.sb`) and junction only read-only leaf subdirectories containing no `.toc`/`.cat`/`.mft` catalogs (never `CreateSymbolicLink`).
   - Always unlink nested junctions via `remove_junction_safe` (in Rust) or `Directory.Delete(dir, false)` on `FileAttributes.ReparsePoint` folders (in C# `.NET 4.8`, since `Directory.Delete(path, true)` throws `UnauthorizedAccessException` on NTFS junctions) before deleting `ModData\`.
   - Hash `(ordered_mod_sha256s, gw1_patch_fingerprint, worker_version)` to skip redundant builds.
4. **Verify**:
   - Run `cargo nextest run -p gw1-fbmod -p gw1-frosty-bridge` using synthetic `.fbmod` v4/v5 and directory fixtures (never require copyrighted GW1 files in CI).
