// LawnLauncher — Unified Local & CI Task Runner (`cargo xtask`)
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{bail, Context, Result};
use gw1_assets::manifest::ModsManifest;
use gw1_assets::MAX_RELEASE_ASSET_BYTES;
use gw1_core::hash::sha256_file;
use std::collections::HashSet;
use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const MAX_PORTABLE_ZIP_BYTES: u64 = 150 * 1024 * 1024; // 150 MiB portable ZIP cap (app + Frosty SDK + 4 tool DLLs + <100MB Core mods)
const MAX_BUNDLED_SINGLE_MOD_BYTES: u64 = 100 * 1024 * 1024; // 100 MiB cutoff: heavy mods >= 100 MB stay external (Nexus/GameBanana)

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let root = workspace_root()?;

    match cmd {
        "ci" => run_ci(&root),
        "build-sidecars" => build_sidecars(&root),
        "package-portable" => {
            let tag = flag_value(&args, "--tag").unwrap_or_else(|| "dev".to_string());
            let first_party_only = args.iter().any(|a| a == "--first-party-only");
            package_portable(&root, &tag, first_party_only)
        }
        "verify-portable-isolation" => {
            let skip_package = args.iter().any(|a| a == "--skip-package");
            verify_portable_isolation(&root, skip_package)
        }
        "gen-manifest" => {
            let check_only = args.iter().any(|a| a == "--check-only");
            let staged_dir = flag_value(&args, "--staged-dir").map(PathBuf::from);
            gen_manifest(&root, staged_dir.as_deref(), check_only)
        }
        _ => {
            println!(
                "LawnLauncher xtask commands:\n\
                 - cargo xtask ci\n\
                 - cargo xtask build-sidecars\n\
                 - cargo xtask package-portable --tag <vX.Y.Z> [--first-party-only]\n\
                 - cargo xtask verify-portable-isolation [--skip-package]\n\
                 - cargo xtask gen-manifest [--staged-dir <dir>] [--check-only]"
            );
            Ok(())
        }
    }
}

fn workspace_root() -> Result<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .context("could not resolve workspace root")
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn resolve_program_name(program: &str) -> &str {
    #[cfg(windows)]
    {
        match program {
            "npm" => "npm.cmd",
            "npx" => "npx.cmd",
            other => other,
        }
    }
    #[cfg(not(windows))]
    {
        program
    }
}

fn run_step(cwd: &Path, program: &str, args: &[&str]) -> Result<()> {
    let resolved = resolve_program_name(program);
    println!(">> [{resolved} {}]", args.join(" "));
    let status = Command::new(resolved)
        .args(args)
        .current_dir(cwd)
        .status()
        .with_context(|| format!("failed to launch '{resolved}'"))?;
    if !status.success() {
        bail!("step failed: {resolved} {}", args.join(" "));
    }
    Ok(())
}

fn run_ci(root: &Path) -> Result<()> {
    run_step(root, "cargo", &["fmt", "--all", "--check"])?;
    run_step(
        root,
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run_step(root, "cargo", &["deny", "check"])?;
    run_step(root, "npm", &["run", "lint"])?;
    run_step(root, "npm", &["test"])?;
    run_step(root, "npm", &["run", "build"])?;
    run_step(root, "cargo", &["nextest", "run", "--workspace"])?;
    build_sidecars(root)?;
    gen_manifest(root, None, true)?;
    println!("All LawnLauncher CI gates passed cleanly.");
    Ok(())
}

fn build_sidecars(root: &Path) -> Result<()> {
    run_step(
        root,
        "cargo",
        &["build", "-p", "gw1-dinput8-proxy", "--release"],
    )?;

    let csproj = root
        .join("sidecars")
        .join("gw1-frosty-worker")
        .join("gw1-frosty-worker.csproj");
    let csproj_str = csproj.to_string_lossy().into_owned();
    run_step(root, "dotnet", &["build", &csproj_str, "-c", "Release"])?;

    #[cfg(windows)]
    {
        let worker_exe = root
            .join("sidecars")
            .join("gw1-frosty-worker")
            .join("bin")
            .join("Release")
            .join("net48")
            .join("gw1-frosty-worker.exe");
        if worker_exe.is_file() {
            let exe_str = worker_exe.to_string_lossy().into_owned();
            run_step(root, &exe_str, &["--self-test"])?;
        }
    }
    Ok(())
}

fn verify_production_tauri_hardening(root: &Path) -> Result<()> {
    // Refuse to build portable release if dev-only mcp-bridge feature is requested via env.
    if let Ok(features) = env::var("CARGO_FEATURES") {
        if features.split([',', ' ']).any(|f| f.trim() == "mcp-bridge") {
            bail!("refusing to build portable release with dev-only 'mcp-bridge' feature enabled");
        }
    }

    let conf_path = root
        .join("apps")
        .join("desktop")
        .join("src-tauri")
        .join("tauri.conf.json");
    let raw = fs::read_to_string(&conf_path)
        .with_context(|| format!("failed reading {}", conf_path.display()))?;
    let json: serde_json::Value = serde_json::from_str(&raw)?;
    if json
        .get("app")
        .and_then(|a| a.get("withGlobalTauri"))
        .and_then(|v| v.as_bool())
        != Some(false)
    {
        bail!("production tauri.conf.json must set app.withGlobalTauri = false");
    }
    if json
        .get("bundle")
        .and_then(|b| b.get("active"))
        .and_then(|v| v.as_bool())
        != Some(false)
    {
        bail!("production tauri.conf.json must lock bundle.active = false");
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
        let rel = entry.path().strip_prefix(src)?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn validate_staged_portable_tree(
    dist_dir: &Path,
    stage_dir: &Path,
    first_party_only: bool,
) -> Result<()> {
    // Enforce zero installer artifacts in dist/
    for entry in WalkDir::new(dist_dir).into_iter().filter_map(|e| e.ok()) {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".msi") || name.ends_with("-setup.exe") {
            bail!(
                "forbidden installer artifact detected in dist/: {}",
                entry.path().display()
            );
        }
    }

    for entry in WalkDir::new(stage_dir).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".fbmod") {
            if first_party_only {
                bail!(
                    "third-party .fbmod forbidden in --first-party-only build: {}",
                    entry.path().display()
                );
            }
            let len = fs::metadata(entry.path())?.len();
            if len >= MAX_BUNDLED_SINGLE_MOD_BYTES {
                bail!(
                    "bundled .fbmod '{}' is {} bytes (>= 100 MiB heavy mod cap); heavy mods must stay external on Nexus/GameBanana",
                    entry.path().display(),
                    len
                );
            }
        }
        if first_party_only
            && (name.contains("gardengate")
                || name.contains("cypress")
                || name.contains("map-loader")
                || name.contains("maploader")
                || name.contains("cameratools"))
        {
            bail!(
                "third-party tool DLL forbidden in --first-party-only build: {}",
                entry.path().display()
            );
        }
    }
    Ok(())
}

fn package_portable(root: &Path, tag: &str, first_party_only: bool) -> Result<()> {
    verify_production_tauri_hardening(root)?;
    build_sidecars(root)?;

    // Strict zero-installer portability: build via Tauri v2 CLI with --no-bundle so
    // beforeBuildCommand runs and frontendDist is embedded cleanly into lawnlauncher.exe.
    let desktop_dir = root.join("apps").join("desktop");
    run_step(
        &desktop_dir,
        "npx",
        &["--yes", "@tauri-apps/cli@2", "build", "--no-bundle"],
    )?;

    let dist_dir = root.join("dist");
    let stage_dir = dist_dir.join(format!("lawnlauncher-{tag}-win64-portable"));
    if stage_dir.exists() {
        fs::remove_dir_all(&stage_dir)?;
    }
    fs::create_dir_all(stage_dir.join("tools"))?;

    let app_bin = root.join("target").join("release").join("lawnlauncher.exe");
    if !app_bin.is_file() {
        bail!("missing compiled app binary at {}", app_bin.display());
    }
    fs::copy(&app_bin, stage_dir.join("lawnlauncher.exe"))?;
    fs::copy(
        root.join("mods-manifest.json"),
        stage_dir.join("mods-manifest.json"),
    )?;
    fs::copy(root.join("LICENSE"), stage_dir.join("LICENSE"))?;
    let notices = root.join("THIRD-PARTY-NOTICES.md");
    if !notices.is_file() {
        bail!("missing required {}", notices.display());
    }
    fs::copy(&notices, stage_dir.join("THIRD-PARTY-NOTICES.md"))?;

    let proxy_dll = root.join("target").join("release").join("dinput8.dll");
    if !proxy_dll.is_file() {
        bail!("missing compiled proxy DLL at {}", proxy_dll.display());
    }
    fs::copy(&proxy_dll, stage_dir.join("tools").join("dinput8.dll"))?;

    let worker_bin = root
        .join("sidecars")
        .join("gw1-frosty-worker")
        .join("bin")
        .join("Release")
        .join("net48")
        .join("gw1-frosty-worker.exe");
    if !worker_bin.is_file() {
        bail!("missing compiled Frosty worker at {}", worker_bin.display());
    }
    fs::copy(
        &worker_bin,
        stage_dir.join("tools").join("gw1-frosty-worker.exe"),
    )?;

    // Copy bundled Frosty SDK runtime DLLs, Profiles/, and ThirdParty/ into tools/
    let worker_lib = root.join("sidecars").join("gw1-frosty-worker").join("lib");
    if !first_party_only && worker_lib.is_dir() {
        for entry in fs::read_dir(&worker_lib)? {
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("dll"))
                    .unwrap_or(false)
            {
                fs::copy(&path, stage_dir.join("tools").join(&name))?;
            } else if path.is_dir() && name.to_string_lossy().eq_ignore_ascii_case("Profiles") {
                copy_dir_recursive(&path, &stage_dir.join("tools").join("Profiles"))?;
            } else if path.is_dir() && name.to_string_lossy().eq_ignore_ascii_case("ThirdParty") {
                copy_dir_recursive(&path, &stage_dir.join("tools").join("ThirdParty"))?;
            }
        }
    }

    // Copy committed third-party tool DLLs (GardenGate, Cypress, Map Loader, CameraTools) from sidecars/tools/
    let bundled_tools_dir = root.join("sidecars").join("tools");
    if !first_party_only && bundled_tools_dir.is_dir() {
        for entry in fs::read_dir(&bundled_tools_dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "dll" | "json" | "ini") {
                fs::copy(&path, stage_dir.join("tools").join(entry.file_name()))?;
            }
        }
    }

    // Copy committed small Core Pack .fbmod files (< 100 MiB) from assets/mods/core/ into mods/core/
    let bundled_core_mods_dir = root.join("assets").join("mods").join("core");
    if !first_party_only && bundled_core_mods_dir.is_dir() {
        let mut copied_any = false;
        let dst_core = stage_dir.join("mods").join("core");
        for entry in fs::read_dir(&bundled_core_mods_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("fbmod"))
                    .unwrap_or(false)
            {
                if !copied_any {
                    fs::create_dir_all(&dst_core)?;
                    copied_any = true;
                }
                fs::copy(&path, dst_core.join(entry.file_name()))?;
            }
        }
    }

    validate_staged_portable_tree(&dist_dir, &stage_dir, first_party_only)?;

    let zip_name = format!("lawnlauncher-{tag}-win64-portable.zip");
    let zip_path = dist_dir.join(&zip_name);
    let file = File::create(&zip_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    for entry in WalkDir::new(&stage_dir).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let rel = entry.path().strip_prefix(&stage_dir)?;
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            zip.start_file(rel_str, opts)?;
            let mut src_file = File::open(entry.path())?;
            io::copy(&mut src_file, &mut zip)?;
        }
    }
    zip.finish()?;

    let zip_size = fs::metadata(&zip_path)?.len();
    if zip_size > MAX_PORTABLE_ZIP_BYTES {
        bail!(
            "portable ZIP '{}' is {} bytes, exceeding the 150 MiB portable bundle cap",
            zip_name,
            zip_size
        );
    }

    let sha = sha256_file(&zip_path)?;
    fs::write(
        dist_dir.join("SHA256SUMS.txt"),
        format!("{sha}  {zip_name}\n"),
    )?;
    println!("Packaged portable ZIP cleanly: {}", zip_path.display());
    Ok(())
}

fn verify_portable_isolation(root: &Path, skip_package: bool) -> Result<()> {
    if !skip_package {
        package_portable(root, "smoke", false)?;
    }
    let wdio_conf = root
        .join("apps")
        .join("desktop")
        .join("tests")
        .join("wdio.conf.mjs");
    if !wdio_conf.is_file() {
        bail!("missing WebdriverIO config at {}", wdio_conf.display());
    }
    let wdio_str = wdio_conf.to_string_lossy().into_owned();
    run_step(
        &root.join("apps").join("desktop"),
        "npx",
        &[
            "--yes",
            "--package",
            "@wdio/cli",
            "--package",
            "@wdio/local-runner",
            "--package",
            "@wdio/mocha-framework",
            "--package",
            "@wdio/spec-reporter",
            "wdio",
            "run",
            &wdio_str,
        ],
    )?;
    Ok(())
}

fn validate_redistribution_entry(
    id: &str,
    sha256: &str,
    download_policy: &str,
    redistribution: Option<&gw1_assets::manifest::RedistributionMetadata>,
) -> Result<()> {
    if let Some(meta) = redistribution {
        if !gw1_assets::manifest::VALID_REDISTRIBUTION_STATUSES
            .contains(&meta.permission_status.as_str())
        {
            bail!(
                "asset '{id}' has unrecognized redistribution.permission_status '{}'",
                meta.permission_status
            );
        }
        let blocked_for_hosting = matches!(
            meta.permission_status.as_str(),
            "prohibited" | "denied" | "local_import_only"
        );
        if blocked_for_hosting
            && download_policy != "external_nexus"
            && sha256 != "pending_staging"
            && sha256 != "bundled"
        {
            bail!(
                "asset '{id}' is marked redistribution.permission_status='{}' and cannot be staged or hosted",
                meta.permission_status
            );
        }
    }
    Ok(())
}

fn validate_asset_filename(id: &str, asset_filename: &str) -> Result<()> {
    if asset_filename.trim().is_empty() || asset_filename.chars().any(char::is_whitespace) {
        bail!(
            "asset '{id}' has invalid asset_filename '{asset_filename}' (whitespace breaks GitHub Release asset URLs)"
        );
    }
    Ok(())
}

fn validate_external_url(id: &str, url: Option<&str>) -> Result<()> {
    if let Some(u) = url {
        let allowed = u.starts_with("https://www.nexusmods.com/")
            || u.starts_with("https://gamebanana.com/")
            || u.starts_with("https://github.com/");
        if !allowed {
            bail!("asset '{id}' has non-allowlisted external_url '{u}'");
        }
    }
    Ok(())
}

fn ensure_allowed_for_staging(
    id: &str,
    redistribution: Option<&gw1_assets::manifest::RedistributionMetadata>,
) -> Result<()> {
    if let Some(meta) = redistribution {
        if !gw1_assets::manifest::ALLOWED_FOR_HOSTING_STATUSES
            .contains(&meta.permission_status.as_str())
        {
            bail!(
                "refusing to stage asset '{id}' with redistribution.permission_status='{}' (explicit hosting permission required)",
                meta.permission_status
            );
        }
    }
    Ok(())
}

fn gen_manifest(root: &Path, staged_dir: Option<&Path>, check_only: bool) -> Result<()> {
    let manifest_path = root.join("mods-manifest.json");
    let mut manifest = ModsManifest::load(&manifest_path)?;

    let mut seen_ids = HashSet::new();
    let mut mod_ids = HashSet::new();
    for t in &manifest.tools {
        if !seen_ids.insert(t.id.as_str()) {
            bail!("duplicate asset id '{}' in mods-manifest.json", t.id);
        }
        validate_asset_filename(&t.id, &t.asset_filename)?;
        if t.size_bytes >= MAX_RELEASE_ASSET_BYTES {
            bail!(
                "tool '{}' exceeds 2,000,000,000-byte GitHub Release cap",
                t.id
            );
        }
        validate_redistribution_entry(
            &t.id,
            &t.sha256,
            &t.download_policy,
            t.redistribution.as_ref(),
        )?;
    }
    for m in &manifest.mods {
        if !seen_ids.insert(m.id.as_str()) {
            bail!("duplicate asset id '{}' in mods-manifest.json", m.id);
        }
        validate_asset_filename(&m.id, &m.asset_filename)?;
        validate_external_url(&m.id, m.external_url.as_deref())?;
        mod_ids.insert(m.id.as_str());
        if m.size_bytes >= MAX_RELEASE_ASSET_BYTES {
            bail!(
                "mod '{}' exceeds 2,000,000,000-byte GitHub Release cap",
                m.id
            );
        }
        validate_redistribution_entry(
            &m.id,
            &m.sha256,
            &m.download_policy,
            m.redistribution.as_ref(),
        )?;
    }
    for m in &manifest.mods {
        for conflict_id in &m.guardrails.conflicts_with {
            if !mod_ids.contains(conflict_id.as_str()) {
                bail!(
                    "mod '{}' references unknown conflicts_with id '{}'",
                    m.id,
                    conflict_id
                );
            }
        }
    }

    if check_only || staged_dir.is_none() {
        println!(
            "Validated mods-manifest.json (schema v{}, {} tools, {} mods).",
            manifest.schema_version,
            manifest.tools.len(),
            manifest.mods.len()
        );
        return Ok(());
    }

    let dir = staged_dir.unwrap();
    let repo_tools = root.join("sidecars").join("tools");
    let repo_core_mods = root.join("assets").join("mods").join("core");

    for tool in &mut manifest.tools {
        let install_name = Path::new(&tool.install_relpath)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&tool.asset_filename);
        let candidate = [
            dir.join(&tool.asset_filename),
            repo_tools.join(install_name),
        ]
        .into_iter()
        .find(|p| p.is_file());
        if let Some(p) = candidate {
            if p.starts_with(dir) {
                ensure_allowed_for_staging(&tool.id, tool.redistribution.as_ref())?;
            }
            let len = fs::metadata(&p)?.len();
            if len >= MAX_RELEASE_ASSET_BYTES {
                bail!(
                    "tool {} exceeds 2,000,000,000-byte cap",
                    tool.asset_filename
                );
            }
            tool.size_bytes = len;
            tool.sha256 = sha256_file(&p)?;
            tool.verification_status = if p.starts_with(&repo_tools) {
                "bundled".into()
            } else {
                "verified_staged".into()
            };
        }
    }
    for m in &mut manifest.mods {
        let install_name = Path::new(&m.install_relpath)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&m.asset_filename);
        let candidate = [
            dir.join(&m.asset_filename),
            repo_core_mods.join(install_name),
        ]
        .into_iter()
        .find(|p| p.is_file());
        if let Some(p) = candidate {
            if p.starts_with(dir) {
                ensure_allowed_for_staging(&m.id, m.redistribution.as_ref())?;
            }
            let len = fs::metadata(&p)?.len();
            if len >= MAX_RELEASE_ASSET_BYTES {
                bail!("mod {} exceeds 2,000,000,000-byte cap", m.asset_filename);
            }
            m.size_bytes = len;
            m.sha256 = sha256_file(&p)?;
            m.verification_status = if p.starts_with(&repo_core_mods) {
                "bundled".into()
            } else {
                "verified_staged".into()
            };
        }
    }

    fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;
    println!(
        "Updated mods-manifest.json checksums from {}",
        dir.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn portable_staging_allows_bundled_tools_and_small_mods_but_blocks_installers_and_first_party_violations(
    ) {
        let tmp = tempdir().unwrap();
        let dist = tmp.path().join("dist");
        let stage = dist.join("stage");
        fs::create_dir_all(stage.join("tools")).unwrap();
        fs::create_dir_all(stage.join("mods").join("core")).unwrap();

        fs::write(stage.join("tools").join("GardenGate_GW1.dll"), b"MZ").unwrap();
        fs::write(
            stage
                .join("mods")
                .join("core")
                .join("GW1_fasterloadingtimes.fbmod"),
            b"FROSTY",
        )
        .unwrap();

        // Standard portable bundle allows bundled tool DLLs and < 100 MiB core mods
        assert!(validate_staged_portable_tree(&dist, &stage, false).is_ok());

        // --first-party-only mode still strictly blocks third-party tool DLLs and .fbmods
        assert!(validate_staged_portable_tree(&dist, &stage, true).is_err());

        // Installers are always forbidden
        fs::write(dist.join("bad-setup.exe"), b"MZ").unwrap();
        assert!(validate_staged_portable_tree(&dist, &stage, false).is_err());
    }

    #[test]
    fn manifest_filename_validator_rejects_spaces() {
        assert!(validate_asset_filename("ok", "UI-Remastered-v1.0F.fbmod").is_ok());
        assert!(validate_asset_filename("bad", "UI Remastered v1.0F.fbmod").is_err());
    }
}
