# `gw1-frosty-worker` (.NET Framework 4.8 Sidecar)

Stripped, headless `.NET Framework 4.8` (`net48`, `x64`) CLI worker that compiles Frosty `.fbmod` (v4 & v5) archives into `<GameDir>\ModData\<Profile>` while emitting structured line-delimited JSON (NDJSON) progress on stdout for `crates/gw1-frosty-bridge`.

## Why `.NET Framework 4.8`?
- Pre-installed on every stock Windows 10 and Windows 11 system (zero runtime downloads).
- Matches upstream `FrostyToolsuite` (`GPL-3.0`) and the writable community GW1 profile (`Twig6943/FrostyToolsuiteGW1Linux` / `crzyecks` lineage).

## Bundled Upstream Frosty Assemblies
Headless `FrostyToolsuiteGW1Linux` runtime assemblies are committed under `sidecars/gw1-frosty-worker/lib/` and automatically staged into portable `tools/` by `cargo xtask package-portable`:

- `lib/FrostyCore.dll`
- `lib/FrostySdk.dll`
- `lib/FrostyModSupport.dll`
- `lib/FrostyHash.dll`
- `lib/FrostyControls.dll`
- `lib/Profiles/PVZ1SDK.dll` (writable community GW1 profile)
- `lib/Plugins/*.dll` (Frosty manager plugins)
- `lib/ThirdParty/*.dll` (LZ4, Zstd, LZMA, CryptBase, Newtonsoft.Json, zlibwapi)

Preserve all upstream **GNU GPL v3.0** copyright notices and license texts alongside the output binaries.

## Verification
```powershell
dotnet build sidecars/gw1-frosty-worker/gw1-frosty-worker.csproj -c Release
.\sidecars\gw1-frosty-worker\bin\Release\net48\gw1-frosty-worker.exe --self-test
```
