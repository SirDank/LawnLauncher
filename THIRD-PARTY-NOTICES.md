# Third-Party Notices & Upstream Attributions

LawnLauncher is licensed under the **GNU General Public License v3.0 only (`GPL-3.0-only`)**. See [`LICENSE`](LICENSE) for full license terms.

LawnLauncher ships zero third-party game-hooking DLLs (`GardenGate`, `Cypress`, `Map-Loader`, `CameraTools`) or `.fbmod` mod binaries inside this Git repository or inside its portable release ZIP; those curated add-ons and mods are fetched separately via `mods-manifest.json` with SHA-256 verification. Headless `.NET Framework 4.8` Frosty engine assemblies from `Twig6943/FrostyToolsuiteGW1Linux` (`GPL-3.0`) are staged in `sidecars/gw1-frosty-worker/lib/` and bundled into `tools/` so `.fbmod` compilation works out of the box.

## Upstream Projects & License Boundaries

1. **FrostyToolsuite & Writable GW1 SDK Profile (`Twig6943/FrostyToolsuiteGW1Linux`)**
   - Upstream authors: CadeEvs, GalaxyEham, Twig6943, crzyecks lineage, and FrostyToolsuite contributors.
   - Upstream repository & license: `Twig6943/FrostyToolsuiteGW1Linux` (`1.0.6.3_mod` / release `1.0`, `https://github.com/Twig6943/FrostyToolsuiteGW1Linux`), carrying **GNU General Public License v3.0 (`GPL-3.0`)** notices in its repository alongside upstream `CadeEvs/FrostyToolsuite` (`CC BY-NC-ND 4.0`) heritage.
   - Clean-room & packaging boundary:
     - `crates/gw1-fbmod` is implemented clean-room from observed `.fbmod` v4/v5 binary fixtures without copying FrostyToolsuite source code.
     - `sidecars/gw1-frosty-worker` is an independent C# `.NET Framework 4.8` CLI wrapper that invokes the staged headless Frosty runtime assemblies (`FrostyCore.dll`, `FrostySdk.dll`, `FrostyModSupport.dll`, `FrostyHash.dll`, `FrostyControls.dll`, `Profiles/PVZ1SDK.dll`, and `ThirdParty/*.dll`) staged under `sidecars/gw1-frosty-worker/lib/` and copied to `tools/` by `cargo xtask package-portable`.
     - `frosty-gw1-sdk.zip` remains listed in `mods-manifest.json` (`pending_staging`) while bundled runtime DLLs satisfy `tools/FrostyCore.dll` locally out of the box.

2. **GardenGate (`nocss42/GardenGate`) (Gate B-4 / V-04)**
   - Upstream license: **GNU General Public License v3.0 (`GPL-3.0`)**.
   - Upstream release: `1.2.3` (`https://github.com/nocss42/GardenGate/releases/tag/1.2.3`, commit `fca8a98799321176b367dce0e4751476344e748e`), `dinput8.dll` staged as `GardenGate_GW1-1.2.3.dll` (`427,520` bytes, SHA-256 `8f1bdff893eef2ce23706f16bc5ea2d8c2e37b2768998cd0c5fdb61b1fa26842`).
   - Integration & redistribution boundary: LawnLauncher does not bundle `GardenGate_GW1.dll` in the signed app ZIP. Any `mod-assets` redistribution of `GardenGate_GW1.dll` must preserve upstream copyright notices, include the GPL-3.0 license text, and link directly to the corresponding upstream commit/source archive.

3. **Cypress (`PvZ-Cypress/Cypress` & `PvZ-Cypress/Launcher`) (Gate B-4 / V-05)**
   - Upstream license: **GNU General Public License v3.0 (`GPL-3.0`)**.
   - Upstream release: `2.1.3` (`https://github.com/PvZ-Cypress/Cypress/releases/tag/2.1.3`; note upstream `TOS.md` and EA-auth policy apply to Cypress usage), `cypress_GW1.dll` staged as `Cypress_GW1-2.1.3.dll` (`1,636,352` bytes, SHA-256 `84b82e38bfca8d627f64a154bec07f38e1ae06030d5013c3233d142b282acc7b`).
   - Integration & redistribution boundary: LawnLauncher does not bundle `Cypress_GW1.dll` in the signed app ZIP. Any `mod-assets` redistribution of `Cypress_GW1.dll` must preserve upstream copyright notices, include the GPL-3.0 license text, and link directly to the corresponding upstream commit/source archive.

4. **PvZ-GW-Map-Loader (`natv1337/PvZ-GW-Map-Loader`) (Gate B-2 / V-02)**
   - Upstream license: **All Rights Reserved (no `LICENSE` file present in upstream repository)**; upstream README lists only its dependencies (MinHook, Dear ImGui).
   - Integration & redistribution boundary: Optional companion DLL (`tools/PvZ-GW-Map-Loader.dll`) chain-loaded via `dinput8.dll` with SHA-256 verification. Remains `pending_permission` in `mods-manifest.json` until written redistribution permission is obtained from `natv1337` (otherwise users stage locally).

5. **GW1 Cinematic Tools (`GW1-CameraTools.dll`) (Gate B-3)**
   - Upstream license: Author-attributed third-party binary (Nexus #25).
   - Integration & redistribution boundary: Optional companion DLL (`tools/GW1-CameraTools.dll`). Remains `pending_permission` until author redistribution permission is verified and recorded.

6. **Curated Community `.fbmod` Mods (Gate B-3 / V-03)**
   - All community `.fbmod` files retain the copyright and licensing terms of their respective authors on Nexus Mods / GameBanana. Each entry in `mods-manifest.json` tracks upstream source and `redistribution` permission metadata; any mod without recorded redistribution permission stays `local_import_only` / `pending_permission` with no hosted binary on `mod-assets`.

7. **Open-Source Rust & Frontend Dependencies**
   - All Rust crate licenses are enforced automatically on every CI run via `cargo deny check` against `deny.toml` (OSI-approved permissive licenses + GPL-3.0-only compatibility; non-OSI/CC-BY-NC-ND crates are rejected).
   - Desktop UI built with Tauri v2, Svelte 5, Tailwind CSS v4, and Lucide icons under their respective MIT / Apache-2.0 / ISC licenses.
