// LawnLauncher — Pure-Rust Atomic App-Only Self-Updater & `*.bak` Rollback
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// Never uses tauri-plugin-updater. Preserves mods/, profiles/, and data/ untouched.
// SPDX-License-Identifier: GPL-3.0-only

use crate::{AssetsError, Result};
use gw1_core::hash::sha256_file;
use gw1_core::paths::PortablePaths;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

/// Strictly App-Owned files eligible for atomic replacement and `*.bak` rollback.
/// User-preserved folders (`mods/`, `profiles/`, `data/`, 3rd-party DLLs in `tools/`) are never touched.
pub const APP_OWNED_RELPATHS: &[&str] = &[
    "lawnlauncher.exe",
    "mods-manifest.json",
    "LICENSE",
    "THIRD-PARTY-NOTICES.md",
    "tools/dinput8.dll",
    "tools/gw1-frosty-worker.exe",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateCheck {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub zip_url: Option<String>,
    pub sha256sums_url: Option<String>,
    pub release_notes: Option<String>,
    pub rollback_available: bool,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

pub fn has_app_rollback_backups(paths: &PortablePaths) -> bool {
    paths.root.join("lawnlauncher.exe.bak").is_file()
        || paths.tools_dir.join("dinput8.dll.bak").is_file()
}

pub async fn check_github_app_update(
    client: &reqwest::Client,
    repo_slug: &str,
    current_version: &str,
    paths: &PortablePaths,
) -> Result<AppUpdateCheck> {
    let url = format!("https://api.github.com/repos/{repo_slug}/releases");
    let releases: Vec<GitHubRelease> = client
        .get(&url)
        .header(
            "User-Agent",
            concat!("LawnLauncher-Updater/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let current_ver = Version::parse(current_version.trim_start_matches('v'))
        .map_err(|e| AssetsError::Update(format!("invalid current version: {e}")))?;

    let mut best: Option<(Version, &GitHubRelease)> = None;
    for rel in &releases {
        if rel.draft || rel.prerelease || rel.tag_name == "mod-assets" {
            continue;
        }
        let trimmed = rel.tag_name.trim_start_matches('v');
        if let Ok(ver) = Version::parse(trimmed) {
            if best.as_ref().map(|(b, _)| ver > *b).unwrap_or(true) {
                best = Some((ver, rel));
            }
        }
    }

    let rollback_available = has_app_rollback_backups(paths);
    let Some((latest_ver, rel)) = best else {
        return Ok(AppUpdateCheck {
            current_version: current_version.to_string(),
            latest_version: None,
            update_available: false,
            zip_url: None,
            sha256sums_url: None,
            release_notes: None,
            rollback_available,
        });
    };

    let zip_url = rel
        .assets
        .iter()
        .find(|a| a.name.ends_with("-win64-portable.zip"))
        .map(|a| a.browser_download_url.clone());
    let sha256sums_url = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .map(|a| a.browser_download_url.clone());

    Ok(AppUpdateCheck {
        current_version: current_version.to_string(),
        latest_version: Some(format!("v{latest_ver}")),
        update_available: latest_ver > current_ver && zip_url.is_some(),
        zip_url,
        sha256sums_url,
        release_notes: rel.body.clone(),
        rollback_available,
    })
}

/// Parses a `SHA256SUMS.txt` file and verifies the downloaded portable ZIP checksum.
pub fn verify_zip_against_sha256sums(zip_path: &Path, sha256sums_text: &str) -> Result<()> {
    let zip_name = zip_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AssetsError::Update("invalid zip filename".into()))?;

    let expected = sha256sums_text
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?.trim_start_matches('*');
            if name.eq_ignore_ascii_case(zip_name) {
                Some(hash.to_string())
            } else {
                None
            }
        })
        .ok_or_else(|| AssetsError::Update(format!("SHA256SUMS.txt does not list {zip_name}")))?;

    let actual = sha256_file(zip_path)?;
    if !actual.eq_ignore_ascii_case(&expected) {
        return Err(AssetsError::ChecksumMismatch {
            asset: zip_name.to_string(),
            expected,
            actual,
        });
    }
    Ok(())
}

/// Extracts strictly App-Owned files from a verified portable release ZIP into `data/update-staging/unpacked/`.
pub fn stage_app_update_zip(paths: &PortablePaths, verified_zip: &Path) -> Result<PathBuf> {
    let unpacked_dir = paths.update_staging_dir.join("unpacked");
    if unpacked_dir.exists() {
        fs::remove_dir_all(&unpacked_dir)?;
    }
    fs::create_dir_all(&unpacked_dir)?;

    let file = File::open(verified_zip)?;
    let mut archive = ZipArchive::new(file)?;
    archive.validate_header_consistency()?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let norm = enclosed.to_string_lossy().replace('\\', "/");
        // Strip optional top-level release folder prefix if present
        let stripped = norm.strip_prefix("LawnLauncher/").unwrap_or(norm.as_str());

        if APP_OWNED_RELPATHS
            .iter()
            .any(|allowed| stripped.eq_ignore_ascii_case(allowed))
        {
            let target = unpacked_dir.join(stripped);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = File::create(&target)?;
            io::copy(&mut entry, &mut out)?;
        }
    }

    Ok(unpacked_dir)
}

/// Applies staged App-Owned files with `*.bak` backups while leaving `mods/`, `profiles/`, and `data/` untouched.
/// Used directly in tests and invoked by the detached Windows swapper script after `lawnlauncher.exe` exits.
pub fn apply_staged_app_update_in_place(
    paths: &PortablePaths,
    unpacked_dir: &Path,
) -> Result<Vec<String>> {
    let mut swapped = Vec::new();
    for rel in APP_OWNED_RELPATHS {
        let src = unpacked_dir.join(rel);
        if !src.is_file() {
            continue;
        }
        let dst = paths.root.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        if dst.is_file() {
            let bak = PathBuf::from(format!("{}.bak", dst.display()));
            fs::copy(&dst, &bak)?;
        }
        fs::copy(&src, &dst)?;
        swapped.push((*rel).to_string());
    }
    Ok(swapped)
}

/// Restores previous App-Owned binaries from `*.bak` files for 1-click app-version rollback.
pub fn rollback_app_from_backups(paths: &PortablePaths) -> Result<Vec<String>> {
    let mut restored = Vec::new();
    for rel in APP_OWNED_RELPATHS {
        let dst = paths.root.join(rel);
        let bak = PathBuf::from(format!("{}.bak", dst.display()));
        if bak.is_file() {
            fs::copy(&bak, &dst)?;
            let _ = fs::remove_file(&bak);
            restored.push((*rel).to_string());
        }
    }
    if restored.is_empty() {
        return Err(AssetsError::Update(
            "no *.bak app rollback backups found".into(),
        ));
    }
    Ok(restored)
}

fn escape_ps_single_quoted(value: &str) -> String {
    value.replace('\'', "''")
}

/// Writes the detached PowerShell swapper script into `data/update-staging/apply-update.ps1`
/// so Windows can replace running `lawnlauncher.exe` cleanly after process exit and relaunch.
pub fn write_detached_swapper_script(
    paths: &PortablePaths,
    unpacked_dir: &Path,
    parent_pid: u32,
) -> Result<PathBuf> {
    let script_path = paths.update_staging_dir.join("apply-update.ps1");
    let root = escape_ps_single_quoted(&paths.root.display().to_string());
    let staged = escape_ps_single_quoted(&unpacked_dir.display().to_string());
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$ParentPid = {parent_pid}
while (Get-Process -Id $ParentPid -ErrorAction SilentlyContinue) {{
    Start-Sleep -Milliseconds 250
}}
$AppOwned = @('lawnlauncher.exe', 'mods-manifest.json', 'LICENSE', 'THIRD-PARTY-NOTICES.md', 'tools\dinput8.dll', 'tools\gw1-frosty-worker.exe')
foreach ($rel in $AppOwned) {{
    $src = Join-Path '{staged}' $rel
    if (Test-Path -LiteralPath $src) {{
        $dst = Join-Path '{root}' $rel
        $dstDir = Split-Path $dst -Parent
        if (-not (Test-Path -LiteralPath $dstDir)) {{ New-Item -ItemType Directory -Path $dstDir -Force | Out-Null }}
        if (Test-Path -LiteralPath $dst) {{ Copy-Item -LiteralPath $dst -Destination "$dst.bak" -Force }}
        Copy-Item -LiteralPath $src -Destination $dst -Force
    }}
}}
Start-Process -FilePath (Join-Path '{root}' 'lawnlauncher.exe')
"#
    );
    fs::write(&script_path, script)?;
    Ok(script_path)
}

/// Writes a detached PowerShell rollback script into `data/update-staging/rollback-update.ps1`
/// so Windows can restore `lawnlauncher.exe.bak` over the running executable without
/// `ERROR_SHARING_VIOLATION`, then relaunch LawnLauncher.
pub fn write_detached_rollback_script(paths: &PortablePaths, parent_pid: u32) -> Result<PathBuf> {
    if !has_app_rollback_backups(paths) {
        return Err(AssetsError::Update(
            "no *.bak app rollback backups found".into(),
        ));
    }
    let script_path = paths.update_staging_dir.join("rollback-update.ps1");
    let root = escape_ps_single_quoted(&paths.root.display().to_string());
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$ParentPid = {parent_pid}
while (Get-Process -Id $ParentPid -ErrorAction SilentlyContinue) {{
    Start-Sleep -Milliseconds 250
}}
$AppOwned = @('lawnlauncher.exe', 'mods-manifest.json', 'LICENSE', 'THIRD-PARTY-NOTICES.md', 'tools\dinput8.dll', 'tools\gw1-frosty-worker.exe')
foreach ($rel in $AppOwned) {{
    $dst = Join-Path '{root}' $rel
    $bak = "$dst.bak"
    if (Test-Path -LiteralPath $bak) {{
        Copy-Item -LiteralPath $bak -Destination $dst -Force
        Remove-Item -LiteralPath $bak -Force
    }}
}}
Start-Process -FilePath (Join-Path '{root}' 'lawnlauncher.exe')
"#
    );
    fs::write(&script_path, script)?;
    Ok(script_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    #[test]
    fn simulated_portable_update_and_bak_rollback_preserves_user_data() {
        let dir = tempdir().unwrap();
        let paths = PortablePaths::from_root(dir.path().join("LawnLauncher"));
        paths.ensure_layout().unwrap();

        // Initial v1.0.0 app binary + user data
        fs::write(paths.root.join("lawnlauncher.exe"), b"v1.0.0").unwrap();
        fs::write(paths.data_dir.join("app.db"), b"user-sqlite-data").unwrap();
        fs::write(paths.mods_local_dir.join("my_custom.fbmod"), b"user-mod").unwrap();

        // Build synthetic v1.0.1 portable zip
        let zip_path = paths
            .update_staging_dir
            .join("lawnlauncher-v1.0.1-win64-portable.zip");
        {
            let mut z = ZipWriter::new(File::create(&zip_path).unwrap());
            let opts = SimpleFileOptions::default();
            z.start_file("lawnlauncher.exe", opts).unwrap();
            z.write_all(b"v1.0.1").unwrap();
            z.start_file("data/app.db", opts).unwrap(); // must be IGNORED by app-only updater
            z.write_all(b"corrupted").unwrap();
            z.finish().unwrap();
        }

        let sha = sha256_file(&zip_path).unwrap();
        let sums = format!("{sha}  lawnlauncher-v1.0.1-win64-portable.zip\n");
        verify_zip_against_sha256sums(&zip_path, &sums).unwrap();

        let unpacked = stage_app_update_zip(&paths, &zip_path).unwrap();
        apply_staged_app_update_in_place(&paths, &unpacked).unwrap();

        assert_eq!(
            fs::read(paths.root.join("lawnlauncher.exe")).unwrap(),
            b"v1.0.1"
        );
        assert_eq!(
            fs::read(paths.data_dir.join("app.db")).unwrap(),
            b"user-sqlite-data"
        );
        assert_eq!(
            fs::read(paths.mods_local_dir.join("my_custom.fbmod")).unwrap(),
            b"user-mod"
        );
        assert!(has_app_rollback_backups(&paths));

        rollback_app_from_backups(&paths).unwrap();
        assert_eq!(
            fs::read(paths.root.join("lawnlauncher.exe")).unwrap(),
            b"v1.0.0"
        );
    }
}
