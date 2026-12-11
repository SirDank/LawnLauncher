// LawnLauncher — Unified Local & CI Task Runner (`cargo xtask`)
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{bail, Context, Result};
use gw1_assets::manifest::{is_safe_static_asset_filename, ModsManifest, LEGACY_CORE_MOD_RENAMES};
use gw1_assets::MAX_RELEASE_ASSET_BYTES;
use gw1_core::hash::sha256_file;
use std::collections::HashSet;
use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

// 150 MiB portable ZIP cap (app + Frosty SDK + 4 tool DLLs; Core Pack .fbmod files are
// delivered individually from the standing `mod-assets` release on first setup / SHA update).
const MAX_PORTABLE_ZIP_BYTES: u64 = 150 * 1024 * 1024;
const GIT_LFS_POINTER_PREFIX: &[u8] = b"version https://git-lfs.github.com/spec/v1";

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
            let skip_sidecars = args.iter().any(|a| a == "--skip-sidecars");
            package_portable(&root, &tag, first_party_only, skip_sidecars)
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
        "stage-mod-assets" => {
            let out_dir = PathBuf::from(
                flag_value(&args, "--out-dir").unwrap_or_else(|| "dist/mod-assets".to_string()),
            );
            let source_dir = flag_value(&args, "--source-dir").map(PathBuf::from);
            stage_mod_assets(&root, source_dir.as_deref(), &out_dir)
        }
        _ => {
            println!(
                "LawnLauncher xtask commands:\n\
                 - cargo xtask ci\n\
                 - cargo xtask build-sidecars\n\
                 - cargo xtask package-portable --tag <vX.Y.Z> [--first-party-only] [--skip-sidecars]\n\
                 - cargo xtask verify-portable-isolation [--skip-package]\n\
                 - cargo xtask gen-manifest [--staged-dir <dir>] [--check-only]\n\
                 - cargo xtask stage-mod-assets [--source-dir <dir>] [--out-dir <dir>]"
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
    let mut failures = Vec::new();
    let mut check = |label: &str, res: Result<()>| {
        if let Err(err) = res {
            eprintln!("!! CI gate failed [{label}]: {err:#}");
            failures.push(format!("{label}: {err}"));
        }
    };

    let clippy_args = [
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ];
    check(
        "cargo fmt",
        run_step(root, "cargo", &["fmt", "--all", "--check"]),
    );
    check("cargo clippy", run_step(root, "cargo", &clippy_args));
    check("cargo deny", run_step(root, "cargo", &["deny", "check"]));
    check(
        "npm format:check",
        run_step(root, "npm", &["run", "format:check"]),
    );
    check("npm lint", run_step(root, "npm", &["run", "lint"]));
    check("npm test", run_step(root, "npm", &["test"]));
    check("npm build", run_step(root, "npm", &["run", "build"]));
    check(
        "cargo nextest",
        run_step(root, "cargo", &["nextest", "run", "--workspace"]),
    );
    check("build-sidecars", build_sidecars(root));
    check("gen-manifest", gen_manifest(root, None, true));

    if !failures.is_empty() {
        let summary = failures.join("\n - ");
        bail!("{} CI gate(s) failed:\n - {summary}", failures.len());
    }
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
            bail!(
                "forbidden .fbmod detected inside portable ZIP staging tree: {} (Core Pack mods must be hosted individually on the standing mod-assets release, never bundled into the portable ZIP)",
                entry.path().display()
            );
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

fn package_portable(
    root: &Path,
    tag: &str,
    first_party_only: bool,
    skip_sidecars: bool,
) -> Result<()> {
    verify_production_tauri_hardening(root)?;
    if !skip_sidecars {
        build_sidecars(root)?;
    }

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

    // Copy bundled Frosty SDK runtime DLLs, Profiles/, Plugins/, and ThirdParty/ into tools/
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
            } else if path.is_dir() && name.to_string_lossy().eq_ignore_ascii_case("Plugins") {
                copy_dir_recursive(&path, &stage_dir.join("tools").join("Plugins"))?;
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

    // Core Pack .fbmod files are intentionally NOT bundled into the portable ZIP.
    // They are hosted individually on the standing `mod-assets` release and synced on demand
    // via SHA-256 verification so app updates stay lightweight (~25-35 MB).
    validate_staged_portable_tree(&dist_dir, &stage_dir, first_party_only)?;

    let zip_name = format!("lawnlauncher-{tag}-win64-portable.zip");
    let zip_path = dist_dir.join(&zip_name);
    let file = File::create(&zip_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut staged_files: Vec<(String, PathBuf)> = WalkDir::new(&stage_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|entry| {
            let rel = entry.path().strip_prefix(&stage_dir)?;
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            Ok((rel_str, entry.into_path()))
        })
        .collect::<Result<Vec<_>>>()?;
    staged_files.sort_by(|a, b| a.0.cmp(&b.0));

    for (rel_str, full_path) in staged_files {
        zip.start_file(rel_str, opts)?;
        let mut src_file = File::open(&full_path)?;
        io::copy(&mut src_file, &mut zip)?;
    }
    zip.finish()?;

    let zip_size = fs::metadata(&zip_path)?.len();
    if zip_size > MAX_PORTABLE_ZIP_BYTES {
        bail!(
            "portable ZIP '{}' is {} bytes, exceeding the 150 MiB lightweight portable bundle cap",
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
        package_portable(root, "smoke", false, false)?;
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

fn is_git_lfs_pointer(path: &Path) -> Result<bool> {
    let mut file = File::open(path)?;
    let mut buf = [0u8; 64];
    let n = file.read(&mut buf)?;
    Ok(buf[..n].starts_with(GIT_LFS_POINTER_PREFIX))
}

fn find_mod_source_file(dir: &Path, asset_filename: &str) -> Option<PathBuf> {
    let direct = dir.join(asset_filename);
    if direct.is_file() {
        return Some(direct);
    }
    for (legacy_name, static_name) in LEGACY_CORE_MOD_RENAMES {
        if static_name.eq_ignore_ascii_case(asset_filename) {
            let legacy = dir.join(legacy_name);
            if legacy.is_file() {
                return Some(legacy);
            }
        }
    }
    None
}

fn stage_mod_assets(root: &Path, source_dir: Option<&Path>, out_dir: &Path) -> Result<()> {
    let manifest_path = root.join("mods-manifest.json");
    let mut manifest = ModsManifest::load(&manifest_path)?;

    let src_dir = source_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| root.join("assets").join("mods").join("core"));
    if !src_dir.is_dir() {
        bail!("mod source directory does not exist: {}", src_dir.display());
    }

    if out_dir.exists() {
        fs::remove_dir_all(out_dir)?;
    }
    fs::create_dir_all(out_dir)?;

    let mut staged_count = 0usize;
    for m in &mut manifest.mods {
        validate_asset_filename(&m.id, &m.asset_filename)?;
        if !is_safe_static_asset_filename(&m.asset_filename) {
            bail!(
                "mod '{}' has unsafe static asset_filename '{}'",
                m.id,
                m.asset_filename
            );
        }
        validate_redistribution_entry(
            &m.id,
            &m.sha256,
            &m.download_policy,
            m.redistribution.as_ref(),
        )?;

        if m.download_policy == "external_nexus" {
            continue;
        }

        let Some(src_path) = find_mod_source_file(&src_dir, &m.asset_filename) else {
            bail!(
                "missing source mod file for '{}' (expected '{}' in {})",
                m.id,
                m.asset_filename,
                src_dir.display()
            );
        };

        if is_git_lfs_pointer(&src_path)? {
            bail!(
                "mod '{}' at {} is an unhydrated Git LFS pointer; checkout with `lfs: true` or run `git lfs pull` before staging",
                m.id,
                src_path.display()
            );
        }

        let len = fs::metadata(&src_path)?.len();
        if len >= MAX_RELEASE_ASSET_BYTES {
            bail!(
                "mod '{}' ({len} bytes) exceeds 2,000,000,000-byte GitHub Release cap",
                m.asset_filename
            );
        }

        let sha = sha256_file(&src_path)?;
        m.size_bytes = len;
        m.sha256 = sha;
        m.verification_status = "verified_staged".into();

        let dest_path = out_dir.join(&m.asset_filename);
        fs::copy(&src_path, &dest_path).with_context(|| {
            format!(
                "failed copying {} to {}",
                src_path.display(),
                dest_path.display()
            )
        })?;
        staged_count += 1;
    }

    manifest.validate_remote()?;
    let serialized = format!("{}\n", serde_json::to_string_pretty(&manifest)?);
    fs::write(out_dir.join("mods-manifest.json"), &serialized)?;

    println!(
        "Staged {staged_count} individual .fbmod asset(s) + mods-manifest.json into {} (no ZIP).",
        out_dir.display()
    );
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
        if !is_safe_static_asset_filename(&t.asset_filename) {
            bail!(
                "tool '{}' has unsafe static asset_filename '{}'",
                t.id,
                t.asset_filename
            );
        }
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
        if !is_safe_static_asset_filename(&m.asset_filename) {
            bail!(
                "mod '{}' has unsafe static asset_filename '{}'",
                m.id,
                m.asset_filename
            );
        }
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

    if check_only {
        manifest.validate_remote()?;
        println!(
            "Validated mods-manifest.json (schema v{}, {} tools, {} mods).",
            manifest.schema_version,
            manifest.tools.len(),
            manifest.mods.len()
        );
        return Ok(());
    }

    let repo_tools = root.join("sidecars").join("tools");
    let repo_core_mods = root.join("assets").join("mods").join("core");
    let mut updated_tools = 0usize;
    let mut updated_mods = 0usize;

    for tool in &mut manifest.tools {
        let install_name = Path::new(&tool.install_relpath)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&tool.asset_filename);
        let candidate = [
            staged_dir.map(|d| d.join(&tool.asset_filename)),
            Some(repo_tools.join(install_name)),
            Some(repo_tools.join(&tool.asset_filename)),
        ]
        .into_iter()
        .flatten()
        .find(|p| p.is_file());
        if let Some(p) = candidate {
            if staged_dir.is_some_and(|dir| p.starts_with(dir)) {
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
            updated_tools += 1;
        }
    }
    for m in &mut manifest.mods {
        let candidate = staged_dir
            .and_then(|d| find_mod_source_file(d, &m.asset_filename))
            .or_else(|| find_mod_source_file(&repo_core_mods, &m.asset_filename));
        if let Some(p) = candidate {
            if is_git_lfs_pointer(&p)? {
                bail!(
                    "mod '{}' at {} is an unhydrated Git LFS pointer; run `git lfs pull` before hashing",
                    m.id,
                    p.display()
                );
            }
            let len = fs::metadata(&p)?.len();
            if len >= MAX_RELEASE_ASSET_BYTES {
                bail!("mod {} exceeds 2,000,000,000-byte cap", m.asset_filename);
            }
            m.size_bytes = len;
            m.sha256 = sha256_file(&p)?;
            m.verification_status = if m.download_policy == "bundled" {
                "bundled".into()
            } else {
                "verified_staged".into()
            };
            updated_mods += 1;
        }
    }

    if updated_tools > 0 || updated_mods > 0 {
        let serialized = format!("{}\n", serde_json::to_string_pretty(&manifest)?);
        fs::write(&manifest_path, serialized)?;
        let source_label = staged_dir
            .map(|d| format!("{} + repo sidecars/assets", d.display()))
            .unwrap_or_else(|| "sidecars/tools & assets/mods/core".to_string());
        println!(
            "Updated mods-manifest.json checksums ({updated_tools} tools, {updated_mods} mods hashed from {source_label})."
        );
    } else {
        println!(
            "Validated mods-manifest.json (schema v{}, {} tools, {} mods; 0 local files found in sidecars/tools or assets/mods/core).",
            manifest.schema_version,
            manifest.tools.len(),
            manifest.mods.len()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn portable_staging_allows_bundled_tools_but_always_blocks_fbmods_installers_and_first_party_violations(
    ) {
        let tmp = tempdir().unwrap();
        let dist = tmp.path().join("dist");
        let stage = dist.join("stage");
        fs::create_dir_all(stage.join("tools")).unwrap();

        fs::write(stage.join("tools").join("GardenGate_GW1.dll"), b"MZ").unwrap();

        // Standard lightweight portable bundle allows bundled tool DLLs (no .fbmod files)
        assert!(validate_staged_portable_tree(&dist, &stage, false).is_ok());

        // --first-party-only mode strictly blocks third-party tool DLLs
        assert!(validate_staged_portable_tree(&dist, &stage, true).is_err());

        // Any .fbmod inside portable ZIP staging must ALWAYS fail
        fs::create_dir_all(stage.join("mods").join("core")).unwrap();
        let leaked_mod = stage
            .join("mods")
            .join("core")
            .join("GW1_fasterloadingtimes.fbmod");
        fs::write(&leaked_mod, b"FROSTY").unwrap();
        assert!(validate_staged_portable_tree(&dist, &stage, false).is_err());
        fs::remove_file(&leaked_mod).unwrap();

        // Installers are always forbidden
        fs::write(dist.join("bad-setup.exe"), b"MZ").unwrap();
        assert!(validate_staged_portable_tree(&dist, &stage, false).is_err());
    }

    #[test]
    fn manifest_filename_validator_rejects_spaces() {
        assert!(validate_asset_filename("ok", "pvz-gw1-graveyard-ops.fbmod").is_ok());
        assert!(validate_asset_filename("bad", "pvz gw1 graveyard ops.fbmod").is_err());
    }

    #[test]
    fn stage_mod_assets_maps_legacy_filenames_and_rejects_lfs_pointers() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        let src_dir = root.join("assets").join("mods").join("core");
        let out_dir = root.join("dist").join("mod-assets");
        fs::create_dir_all(&src_dir).unwrap();

        let mod_bytes = b"FROSTY-test-gw2-abilities";
        let legacy_src = src_dir.join("gw2-abilities-in-gw1-v3.fbmod");
        fs::write(&legacy_src, mod_bytes).unwrap();

        let fixture_manifest = r#"{
  "schema_version": 1,
  "manifest_revision": "2026.12.08.test",
  "assets_release_base_url": "https://github.com/SirDank/LawnLauncher/releases/download/mod-assets",
  "tools": [],
  "mods": [
    {
      "id": "gw2-abilities-in-gw1",
      "name": "GW2 Abilities in GW1",
      "version": "3.0",
      "tier": "core",
      "format": "fbmod",
      "fbmod_version": 5,
      "asset_filename": "gw2-abilities-in-gw1.fbmod",
      "install_relpath": "mods/core/gw2-abilities-in-gw1.fbmod",
      "size_bytes": 0,
      "sha256": "pending_staging",
      "download_policy": "auto_on_setup",
      "default_enabled": false,
      "opt_in_mutator": true,
      "category": "gameplay",
      "description": "Test",
      "guardrails": {
        "warn_in_modes": [],
        "conflicts_with": [],
        "requires_tools": [],
        "warning_message": null,
        "runtime_notes": []
      },
      "verification_status": "pending_staging"
    }
  ]
}"#;
        fs::write(root.join("mods-manifest.json"), fixture_manifest).unwrap();

        stage_mod_assets(root, None, &out_dir).unwrap();

        // Staged output uses static filename and writes matching mods-manifest.json
        let staged_mod = out_dir.join("gw2-abilities-in-gw1.fbmod");
        assert!(staged_mod.is_file());
        let staged_manifest = ModsManifest::load(&out_dir.join("mods-manifest.json")).unwrap();
        assert_eq!(staged_manifest.mods[0].size_bytes, mod_bytes.len() as u64);
        assert_eq!(
            staged_manifest.mods[0].sha256,
            sha256_file(&legacy_src).unwrap()
        );
        assert_eq!(
            staged_manifest.mods[0].verification_status,
            "verified_staged"
        );

        // Git LFS pointer files must be rejected loudly
        fs::write(
            &legacy_src,
            b"version https://git-lfs.github.com/spec/v1\noid sha256:0000\nsize 1234\n",
        )
        .unwrap();
        assert!(stage_mod_assets(root, None, &out_dir).is_err());
    }

    #[test]
    fn gen_manifest_hashes_repo_bundled_tools_and_core_mods_without_staged_dir() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("sidecars").join("tools")).unwrap();
        fs::create_dir_all(root.join("assets").join("mods").join("core")).unwrap();

        let dll_bytes = b"MZ-test-tool-binary";
        let mod_bytes = b"FROSTY-test-core-mod";
        let dll_path = root
            .join("sidecars")
            .join("tools")
            .join("PvZ-GW-Map-Loader.dll");
        let mod_path = root
            .join("assets")
            .join("mods")
            .join("core")
            .join("global-matchmaking.fbmod");
        fs::write(&dll_path, dll_bytes).unwrap();
        fs::write(&mod_path, mod_bytes).unwrap();

        let fixture_manifest = r#"{
  "schema_version": 1,
  "manifest_revision": "2026.12.05.test",
  "assets_release_base_url": "https://github.com/SirDank/LawnLauncher/releases/download/mod-assets",
  "tools": [
    {
      "id": "pvz-gw-map-loader",
      "name": "PvZ GW1 Map Loader",
      "version": "1.1.0",
      "license": "Third-Party",
      "asset_filename": "PVZGardenWarfareMapLoader.v1.1.0.dll",
      "install_relpath": "tools/PvZ-GW-Map-Loader.dll",
      "size_bytes": 0,
      "sha256": "pending_staging",
      "download_policy": "bundled",
      "verification_status": "verified_size"
    }
  ],
  "mods": [
    {
      "id": "global-matchmaking",
      "name": "Global Matchmaking",
      "version": "1.0",
      "tier": "core",
      "format": "fbmod",
      "fbmod_version": 5,
      "asset_filename": "global-matchmaking.fbmod",
      "install_relpath": "mods/core/global-matchmaking.fbmod",
      "size_bytes": 0,
      "sha256": "pending_staging",
      "download_policy": "auto_on_setup",
      "default_enabled": false,
      "opt_in_mutator": false,
      "category": "qol",
      "description": "Test",
      "guardrails": {
        "warn_in_modes": [],
        "conflicts_with": [],
        "requires_tools": [],
        "warning_message": null,
        "runtime_notes": []
      },
      "verification_status": "pending_staging"
    }
  ]
}"#;
        let manifest_path = root.join("mods-manifest.json");
        fs::write(&manifest_path, fixture_manifest).unwrap();

        gen_manifest(root, None, false).unwrap();

        let updated = ModsManifest::load(&manifest_path).unwrap();
        assert_eq!(updated.tools[0].size_bytes, dll_bytes.len() as u64);
        assert_eq!(updated.tools[0].sha256, sha256_file(&dll_path).unwrap());
        assert_eq!(updated.tools[0].verification_status, "bundled");

        assert_eq!(updated.mods[0].size_bytes, mod_bytes.len() as u64);
        assert_eq!(updated.mods[0].sha256, sha256_file(&mod_path).unwrap());
        assert_eq!(updated.mods[0].verification_status, "verified_staged");

        // Follow-up --check-only must also pass
        gen_manifest(root, None, true).unwrap();
    }
}
