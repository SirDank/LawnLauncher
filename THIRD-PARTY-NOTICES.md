# Third-Party Notices & Upstream Attributions

LawnLauncher is licensed under the **GNU General Public License v3.0 only (`GPL-3.0-only`)**. See [`LICENSE`](LICENSE) for full license terms.

LawnLauncher ships zero third-party game-hooking DLLs, Frosty SDK assemblies, or `.fbmod` mod binaries inside this Git repository or inside its signed portable application release ZIP. Curated tools and mods are fetched separately via `mods-manifest.json` with SHA-256 verification and explicit redistribution metadata.

## Upstream Projects & License Boundaries

1. **FrostyToolsuite & Writable GW1 SDK Profile (Gate B-1 / V-01)**
   - Upstream authors: CadeEvs, GalaxyEham, Twig6943, and FrostyToolsuite contributors.
   - License finding: Upstream `CadeEvs/FrostyToolsuite` carries **Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`)** — it is **not** GPL-3.0 or OSI-approved. Community writable GW1 profile packages carry unverified provenance/licensing.
   - Clean-room & packaging boundary:
     - `crates/gw1-fbmod` is implemented clean-room from observed `.fbmod` v4/v5 binary fixtures without copying FrostyToolsuite source code.
     - `sidecars/gw1-frosty-worker` is an independent, clean-room C# `.NET Framework 4.8` CLI wrapper that discovers and invokes Frosty SDK assemblies (`FrostyCore.dll`, `FrostySdk.dll`, `Profiles/`) purely via .NET reflection at runtime. No FrostyToolsuite source code or binary is committed to Git or bundled inside the signed LawnLauncher portable ZIP (preserving SignPath Foundation OSS eligibility).
     - `frosty-gw1-sdk.zip` remains `pending_permission` / `pending_staging` in `mods-manifest.json` until rights-holder permission or a compliant distribution arrangement is recorded.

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
