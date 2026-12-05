# `gw1-frosty-worker` (.NET Framework 4.8 Sidecar)

Stripped, headless `.NET Framework 4.8` (`net48`, `x64`) CLI worker that compiles Frosty `.fbmod` (v4 & v5) archives into `<GameDir>\ModData\<Profile>` while emitting structured line-delimited JSON (NDJSON) progress on stdout for `crates/gw1-frosty-bridge`.

## Why `.NET Framework 4.8`?
- Pre-installed on every stock Windows 10 and Windows 11 system (zero runtime downloads).
- Matches upstream `FrostyToolsuite` (`GPL-3.0`) and the writable community GW1 profile (`Twig6943/FrostyToolsuiteGW1Linux` / `crzyecks` lineage).

## Attaching Upstream Frosty Assemblies
To avoid committing large third-party binaries to Git, place the compiled `FrostyToolsuiteGW1Linux` assemblies inside `sidecars/gw1-frosty-worker/lib/` before running `cargo xtask build-sidecars`:

- `lib/FrostyCore.dll`
- `lib/FrostySdk.dll`
- `lib/FrostyHash.dll`
- `lib/Profiles/PVZ.Main_Win64_Retail.dll` (writable community GW1 profile)

Preserve all upstream **GNU GPL v3.0** copyright notices and license texts alongside the output binaries.

## Verification
```powershell
dotnet build sidecars/gw1-frosty-worker/gw1-frosty-worker.csproj -c Release
.\sidecars\gw1-frosty-worker\bin\Release\net48\gw1-frosty-worker.exe --self-test
```
