// LawnLauncher — Unified Local & CI Task Runner (`cargo xtask`)
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{bail, Context, Result};
use gw1_assets::manifest::ModsManifest;
use gw1_assets::MAX_RELEASE_ASSET_BYTES;
use gw1_core::hash::sha256_file;
use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let root = workspace_root()?;

    match cmd {
        "ci" => run_ci(&root),
        "build-sidecars" => build_sidecars(&root),
        "package-portable" => {
            let tag = flag_value(&args, "--tag").unwrap_or_else(|| "dev".to_string());
            package_portable(&root, &tag)
        }
        "verify-portable-isolation" => verify_portable_isolation(&root),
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
                 - cargo xtask package-portable --tag <vX.Y.Z>\n\
                 - cargo xtask verify-portable-isolation\n\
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

fn run_step(cwd: &Path, program: &str, args: &[&str]) -> Result<()> {
    println!(">> [{program} {}]", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .with_context(|| format!("failed to launch '{program}'"))?;
    if !status.success() {
        bail!("step failed: {program} {}", args.join(" "));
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

fn package_portable(root: &Path, tag: &str) -> Result<()> {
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

    // Enforce zero installer artifacts in dist/
    for entry in WalkDir::new(&dist_dir).into_iter().filter_map(|e| e.ok()) {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".msi") || name.ends_with("-setup.exe") {
            bail!(
                "forbidden installer artifact detected in dist/: {}",
                entry.path().display()
            );
        }
    }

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

    let sha = sha256_file(&zip_path)?;
    fs::write(
        dist_dir.join("SHA256SUMS.txt"),
        format!("{sha}  {zip_name}\n"),
    )?;
    println!("Packaged portable ZIP cleanly: {}", zip_path.display());
    Ok(())
}

fn verify_portable_isolation(root: &Path) -> Result<()> {
    package_portable(root, "smoke")?;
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

fn gen_manifest(root: &Path, staged_dir: Option<&Path>, check_only: bool) -> Result<()> {
    let manifest_path = root.join("mods-manifest.json");
    let mut manifest = ModsManifest::load(&manifest_path)?;

    if check_only || staged_dir.is_none() {
        for m in &manifest.mods {
            if m.size_bytes >= MAX_RELEASE_ASSET_BYTES {
                bail!(
                    "mod '{}' exceeds 2,000,000,000-byte GitHub Release cap",
                    m.id
                );
            }
        }
        println!(
            "Validated mods-manifest.json (schema v{}, {} tools, {} mods).",
            manifest.schema_version,
            manifest.tools.len(),
            manifest.mods.len()
        );
        return Ok(());
    }

    let dir = staged_dir.unwrap();
    for tool in &mut manifest.tools {
        let p = dir.join(&tool.asset_filename);
        if p.is_file() {
            let len = fs::metadata(&p)?.len();
            if len >= MAX_RELEASE_ASSET_BYTES {
                bail!(
                    "tool {} exceeds 2,000,000,000-byte cap",
                    tool.asset_filename
                );
            }
            tool.size_bytes = len;
            tool.sha256 = sha256_file(&p)?;
            tool.verification_status = "verified_staged".into();
        }
    }
    for m in &mut manifest.mods {
        let p = dir.join(&m.asset_filename);
        if p.is_file() {
            let len = fs::metadata(&p)?.len();
            if len >= MAX_RELEASE_ASSET_BYTES {
                bail!("mod {} exceeds 2,000,000,000-byte cap", m.asset_filename);
            }
            m.size_bytes = len;
            m.sha256 = sha256_file(&p)?;
            m.verification_status = "verified_staged".into();
        }
    }

    fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;
    println!(
        "Updated mods-manifest.json checksums from {}",
        dir.display()
    );
    Ok(())
}
