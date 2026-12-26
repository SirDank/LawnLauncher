# Third-Party Notices & Upstream Attributions

LawnLauncher is licensed under the **GNU General Public License v3.0 only (`GPL-3.0-only`)**. See [`LICENSE`](LICENSE) for full license terms.

Headless `.NET Framework 4.8` Frosty engine assemblies (`sidecars/gw1-frosty-worker/lib/`) and curated third-party tool DLLs staged in `sidecars/tools/` (`GardenGate_GW1.dll`, `Cypress_GW1.dll`, `PvZ-GW-Map-Loader.dll`, `GW1-CameraTools.dll`) are bundled directly into the lightweight portable release ZIP (`<= 150 MiB` cap; zero `.fbmod` files bundled; `cargo xtask package-portable --first-party-only` omits all third-party files for strict first-party signing). The 87 curated `.fbmod` mods (`<= 750 MiB` per mod) are hosted individually with static filenames on the standing `mod-assets` rolling GitHub Release and verified by SHA-256 in `mods-manifest.json`.

## Upstream Projects & License Boundaries

1. **FrostyToolsuite & Writable GW1 SDK Profile (`Twig6943/FrostyToolsuiteGW1Linux`)**
   - Upstream authors: CadeEvs, GalaxyEham, Twig6943, crzyecks lineage, and FrostyToolsuite contributors.
   - Upstream repository & license: `Twig6943/FrostyToolsuiteGW1Linux` (`1.0.6.3_mod` / release `1.0`, `https://github.com/Twig6943/FrostyToolsuiteGW1Linux`), carrying **GNU General Public License v3.0 (`GPL-3.0`)** notices in its repository alongside upstream `CadeEvs/FrostyToolsuite` (`CC BY-NC-ND 4.0`) heritage.
   - Clean-room & packaging boundary:
     - `crates/gw1-fbmod` is implemented clean-room from observed `.fbmod` v4/v5 binary fixtures without copying FrostyToolsuite source code.
     - `sidecars/gw1-frosty-worker` is an independent C# `.NET Framework 4.8` CLI wrapper that invokes the staged headless Frosty runtime assemblies (`FrostyCore.dll`, `FrostySdk.dll`, `FrostyModSupport.dll`, `FrostyHash.dll`, `FrostyControls.dll`, `Profiles/PVZ1SDK.dll`, `Plugins/*.dll`, and `ThirdParty/*.dll`) committed under `sidecars/gw1-frosty-worker/lib/` and copied to `tools/` by `cargo xtask package-portable`.

2. **GardenGate (`nocss42/GardenGate`)**
   - Upstream license: **GNU General Public License v3.0 (`GPL-3.0`)**.
   - Upstream release: `1.2.4` (`https://github.com/nocss42/GardenGate/releases/tag/1.2.4`, commit `61c93a05dfe311cdb99a3a01a2bab6aec86257c7`, DLL `46fad5c`), `dinput8.dll` staged as `sidecars/tools/GardenGate_GW1.dll` (`870,912` bytes, SHA-256 `81a29b9c57afa6b03ee9ba4fdee67690c71a9f15756afddb4f3b08773b6a4da5`).
   - Integration & redistribution boundary: Staged into portable `tools/GardenGate_GW1.dll` under GPL-3.0 with upstream copyright notices and source links preserved intact.

3. **Cypress (`PvZ-Cypress/Cypress` & `PvZ-Cypress/Launcher`)**
   - Upstream license: **GNU General Public License v3.0 (`GPL-3.0`)**.
   - Upstream release: `2.1.3` (`https://github.com/PvZ-Cypress/Cypress/releases/tag/2.1.3`; note upstream `TOS.md` and EA-auth policy apply to Cypress usage), `cypress_GW1.dll` staged as `sidecars/tools/Cypress_GW1.dll` (`1,636,352` bytes, SHA-256 `84b82e38bfca8d627f64a154bec07f38e1ae06030d5013c3233d142b282acc7b`).
   - Integration & redistribution boundary: Staged into portable `tools/Cypress_GW1.dll` under GPL-3.0 with upstream copyright notices and source links preserved intact.

4. **PvZ-GW-Map-Loader (`natv1337/PvZ-GW-Map-Loader`)**
   - Upstream repository: `https://github.com/natv1337/PvZ-GW-Map-Loader` (no explicit `LICENSE` file in upstream repository; dependencies include MinHook and Dear ImGui).
   - Integration & redistribution boundary: Optional companion DLL (`sidecars/tools/PvZ-GW-Map-Loader.dll` -> `tools/PvZ-GW-Map-Loader.dll`) chain-loaded via `dinput8.dll` with SHA-256 verification.

5. **GW1 Cinematic Tools (`GW1-CameraTools.dll`)**
   - Upstream source: Author-attributed third-party binary (`https://www.nexusmods.com/plantsvszombiesgardenwarfare/mods/25`).
   - Integration & redistribution boundary: Optional companion DLL (`sidecars/tools/GW1-CameraTools.dll` -> `tools/GW1-CameraTools.dll`) chain-loaded via `dinput8.dll`.

6. **Curated Community `.fbmod` Mods**
   - All community `.fbmod` files retain the copyright and licensing terms of their respective authors on Nexus Mods, GameBanana, or PvZ FB Modding. The 87 curated `.fbmod` files (`<= 750 MiB` each) are hosted individually under static filenames on the standing `mod-assets` release and verified by SHA-256 in `mods-manifest.json`; users can also drag & drop or import any additional `.fbmod`/`.zip`/`.rar`/`.7z` archives locally.

7. **Open-Source Rust & Frontend Dependencies**
   - All Rust crate licenses are enforced automatically on every CI run via `cargo deny check` against `deny.toml` (OSI-approved permissive licenses + GPL-3.0-only compatibility; non-OSI/CC-BY-NC-ND crates are rejected).
   - Desktop UI built with Tauri v2, Svelte 5, Tailwind CSS v4, and Lucide icons under their respective MIT / Apache-2.0 / ISC licenses.
