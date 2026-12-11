// LawnLauncher — Resumable SHA-256 Verified Asset Fetcher (Standing `mod-assets` Release)
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::{AssetsError, Result};
use futures_util::StreamExt;
use gw1_core::hash::{sha256_file, verify_sha256_file};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(80);
const PROGRESS_EMIT_BYTES_DELTA: u64 = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub asset_id: String,
    pub filename: String,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub status: String,
}

fn should_emit_progress(
    last_emit: Option<(Instant, u64)>,
    now: Instant,
    bytes_downloaded: u64,
    total_bytes: u64,
) -> bool {
    if total_bytes > 0 && bytes_downloaded >= total_bytes {
        return true;
    }
    match last_emit {
        None => true,
        Some((prev_at, prev_bytes)) => {
            now.duration_since(prev_at) >= PROGRESS_EMIT_INTERVAL
                || bytes_downloaded.saturating_sub(prev_bytes) >= PROGRESS_EMIT_BYTES_DELTA
        }
    }
}

/// Constructs an HTTP client with explicit User-Agent, HTTPS-only enforcement, and stall timeouts
/// (instead of a fixed total timeout that breaks large downloads on slower links).
pub fn build_http_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!("LawnLauncher/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()?)
}

/// Downloads a single asset from the standing `mod-assets` GitHub Release with HTTP Range resume,
/// atomic rename into `dest_path`, and strict SHA-256 verification.
pub async fn download_verified_asset<F>(
    client: &reqwest::Client,
    asset_id: &str,
    url: &str,
    dest_path: &Path,
    expected_sha256: &str,
    mut on_progress: F,
) -> Result<()>
where
    F: FnMut(DownloadProgress),
{
    if !crate::manifest::is_sha256_hex(expected_sha256) {
        return Err(AssetsError::PendingStaging(asset_id.to_string()));
    }
    let validated_url = crate::updater::validate_github_release_asset_url(url)?;

    if dest_path.is_file() && verify_sha256_file(dest_path, expected_sha256)? {
        let len = fs::metadata(dest_path)?.len();
        on_progress(DownloadProgress {
            asset_id: asset_id.to_string(),
            filename: dest_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            bytes_downloaded: len,
            total_bytes: len,
            status: "verified".into(),
        });
        return Ok(());
    }

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut part_os = dest_path.as_os_str().to_os_string();
    part_os.push(".part");
    let part_path = PathBuf::from(part_os);
    let mut existing_len = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);

    let resp = if existing_len > 0 {
        let range_resp = client
            .get(&validated_url)
            .header("Range", format!("bytes={existing_len}-"))
            .send()
            .await?;
        if range_resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            let _ = fs::remove_file(&part_path);
            existing_len = 0;
            client
                .get(&validated_url)
                .send()
                .await?
                .error_for_status()?
        } else {
            range_resp.error_for_status()?
        }
    } else {
        client
            .get(&validated_url)
            .send()
            .await?
            .error_for_status()?
    };

    let resumed = existing_len > 0 && resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let content_len = resp.content_length().unwrap_or(0);
    let total_bytes = if resumed {
        existing_len.saturating_add(content_len)
    } else {
        content_len
    };
    if total_bytes > crate::MAX_RELEASE_ASSET_BYTES {
        return Err(AssetsError::Update(format!(
            "asset '{asset_id}' ({total_bytes} bytes) exceeds maximum allowed asset size"
        )));
    }

    let mut file = if resumed {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part_path)?
    } else {
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&part_path)?
    };

    let mut downloaded = if resumed { existing_len } else { 0 };
    let filename = dest_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut last_emit: Option<(Instant, u64)> = None;
    let mut stream = resp.bytes_stream();
    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res?;
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > crate::MAX_RELEASE_ASSET_BYTES {
            drop(file);
            let _ = fs::remove_file(&part_path);
            return Err(AssetsError::Update(format!(
                "asset '{asset_id}' exceeded maximum allowed download size"
            )));
        }
        file.write_all(&chunk)?;
        let now = Instant::now();
        if should_emit_progress(last_emit, now, downloaded, total_bytes) {
            last_emit = Some((now, downloaded));
            on_progress(DownloadProgress {
                asset_id: asset_id.to_string(),
                filename: filename.clone(),
                bytes_downloaded: downloaded,
                total_bytes,
                status: "downloading".into(),
            });
        }
    }
    file.flush()?;
    drop(file);

    let actual_sha = sha256_file(&part_path)?;
    if !actual_sha.eq_ignore_ascii_case(expected_sha256.trim()) {
        let _ = fs::remove_file(&part_path);
        return Err(AssetsError::ChecksumMismatch {
            asset: asset_id.to_string(),
            expected: expected_sha256.to_string(),
            actual: actual_sha,
        });
    }

    replace_file_from_part(&part_path, dest_path)?;
    on_progress(DownloadProgress {
        asset_id: asset_id.to_string(),
        filename,
        bytes_downloaded: downloaded,
        total_bytes: total_bytes.max(downloaded),
        status: "verified".into(),
    });
    Ok(())
}

pub(crate) fn replace_file_from_part(part_path: &Path, dest_path: &Path) -> std::io::Result<()> {
    let mut last_err = None;
    for attempt in 0..4u64 {
        match fs::rename(part_path, dest_path) {
            Ok(()) => return Ok(()),
            Err(err) => {
                if dest_path.exists() {
                    #[cfg(windows)]
                    if let Ok(meta) = fs::metadata(dest_path) {
                        let mut perms = meta.permissions();
                        if perms.readonly() {
                            #[allow(clippy::permissions_set_readonly_false)]
                            perms.set_readonly(false);
                            let _ = fs::set_permissions(dest_path, perms);
                        }
                    }
                    if fs::remove_file(dest_path).is_ok()
                        && fs::rename(part_path, dest_path).is_ok()
                    {
                        return Ok(());
                    }
                }
                last_err = Some(err);
                if attempt < 3 {
                    std::thread::sleep(Duration::from_millis(25 * (attempt + 1)));
                }
            }
        }
    }
    Err(last_err
        .unwrap_or_else(|| std::io::Error::other("failed to replace destination file from .part")))
}

/// Checks that the volume backing `target_dir` has at least `2x` the expected asset size
/// available before starting a Tier 2 Heavy download (reserving room for `.part` + final copy).
pub fn check_free_disk_space_2x(
    target_dir: &Path,
    asset_id: &str,
    expected_size_bytes: u64,
) -> Result<()> {
    if expected_size_bytes == 0 {
        return Ok(());
    }
    let required = expected_size_bytes.saturating_mul(2);
    if let Some(avail) = available_disk_bytes(target_dir) {
        if avail < required {
            return Err(AssetsError::InsufficientDiskSpace {
                asset: asset_id.to_string(),
                required_bytes: required,
                available_bytes: avail,
            });
        }
    }
    Ok(())
}

fn available_disk_bytes(target_dir: &Path) -> Option<u64> {
    let probe = if target_dir.exists() {
        target_dir
    } else {
        target_dir.parent().unwrap_or(target_dir)
    };

    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let wide: Vec<u16> = probe
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut free_bytes_available: u64 = 0;
        let mut total_bytes: u64 = 0;
        let mut total_free: u64 = 0;
        // SAFETY: Valid NUL-terminated UTF-16 path and aligned u64 out-pointers.
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_bytes_available,
                &mut total_bytes,
                &mut total_free,
            )
        };
        if ok != 0 {
            return Some(free_bytes_available);
        }
        None
    }

    #[cfg(not(windows))]
    {
        let output = std::process::Command::new("df")
            .args(["-kP"])
            .arg(probe)
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let data_line = stdout.lines().nth(1)?;
        let avail_kb: u64 = data_line.split_whitespace().nth(3)?.parse().ok()?;
        Some(avail_kb.saturating_mul(1024))
    }
}

const MAX_TOOL_ZIP_EXTRACT_BYTES: u64 = 512 * 1024 * 1024;

/// Extracts a SHA-256-verified `.zip` tool package (such as `frosty-gw1-sdk.zip`) into `dest_dir`
/// with strict ZipSlip path confinement and bounded extraction limits.
pub fn extract_verified_tool_zip(zip_path: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>> {
    use std::io::{self, Read};
    use zip::ZipArchive;

    fs::create_dir_all(dest_dir)?;
    let canon_dest = fs::canonicalize(dest_dir)?;
    let file = fs::File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    archive.validate_header_consistency()?;

    let mut extracted = Vec::new();
    let mut total_written: u64 = 0;

    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let entry_name = entry
            .name()
            .map(|n| n.into_owned())
            .unwrap_or_else(|_| format!("entry#{i}"));
        let Some(rel_path) = entry.enclosed_name() else {
            return Err(AssetsError::Import(format!(
                "blocked unsafe zip path traversal entry: {entry_name}"
            )));
        };

        // Reject absolute paths, parent dir segments, or Windows drive prefixes explicitly.
        if rel_path.is_absolute()
            || rel_path.components().any(|c| {
                matches!(
                    c,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            })
        {
            return Err(AssetsError::Import(format!(
                "blocked unsafe zip path entry: {entry_name}"
            )));
        }

        let target = canon_dest.join(&rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
            let canon_parent = fs::canonicalize(parent)?;
            if !canon_parent.starts_with(&canon_dest) {
                return Err(AssetsError::Import(format!(
                    "zip entry escaped destination directory: {entry_name}"
                )));
            }
        }

        let mut out = fs::File::create(&target)?;
        let remaining = MAX_TOOL_ZIP_EXTRACT_BYTES.saturating_sub(total_written);
        let mut limited = entry.take(remaining.saturating_add(1));
        let written = io::copy(&mut limited, &mut out)?;
        total_written = total_written.saturating_add(written);
        if total_written > MAX_TOOL_ZIP_EXTRACT_BYTES {
            let _ = fs::remove_file(&target);
            return Err(AssetsError::Import(
                "tool zip archive exceeds 512 MB extraction limit".into(),
            ));
        }
        extracted.push(target);
    }

    Ok(extracted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    #[test]
    fn extracts_valid_tool_zip_and_blocks_zipslip_traversal() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("tools");

        // 1. Valid archive with nested Profiles/ file
        let good_zip = dir.path().join("frosty-gw1-sdk.zip");
        {
            let mut z = ZipWriter::new(File::create(&good_zip).unwrap());
            let opts = SimpleFileOptions::default();
            z.start_file("FrostyCore.dll", opts).unwrap();
            z.write_all(b"MZ-frosty-core").unwrap();
            z.start_file("Profiles/PvZGW1Profile.dll", opts).unwrap();
            z.write_all(b"MZ-gw1-profile").unwrap();
            z.finish().unwrap();
        }
        let files = extract_verified_tool_zip(&good_zip, &dest).unwrap();
        assert_eq!(files.len(), 2);
        assert!(dest.join("FrostyCore.dll").is_file());
        assert!(dest.join("Profiles").join("PvZGW1Profile.dll").is_file());

        // 2. Malicious ZipSlip entry must be rejected
        let bad_zip = dir.path().join("evil.zip");
        {
            let mut z = ZipWriter::new(File::create(&bad_zip).unwrap());
            let opts = SimpleFileOptions::default();
            z.start_file("../escaped.dll", opts).unwrap();
            z.write_all(b"evil").unwrap();
            z.finish().unwrap();
        }
        assert!(extract_verified_tool_zip(&bad_zip, &dest).is_err());
        assert!(!dir.path().join("escaped.dll").exists());
    }

    #[test]
    fn rejects_2x_disk_space_overflow() {
        let dir = tempdir().unwrap();
        // Requesting 1 exabyte (2x = 2 EB) must fail on any real filesystem
        let res = check_free_disk_space_2x(dir.path(), "huge-mod", u64::MAX / 4);
        assert!(matches!(
            res,
            Err(AssetsError::InsufficientDiskSpace { .. })
        ));
    }

    #[test]
    fn progress_throttling_batches_small_rapid_chunks() {
        let t0 = Instant::now();
        assert!(should_emit_progress(None, t0, 16 * 1024, 1_000_000));
        // Small delta within interval is skipped
        assert!(!should_emit_progress(
            Some((t0, 16 * 1024)),
            t0 + Duration::from_millis(10),
            32 * 1024,
            1_000_000
        ));
        // Large byte delta emits even within interval
        assert!(should_emit_progress(
            Some((t0, 16 * 1024)),
            t0 + Duration::from_millis(10),
            16 * 1024 + PROGRESS_EMIT_BYTES_DELTA,
            1_000_000
        ));
        // Final completion chunk always emits
        assert!(should_emit_progress(
            Some((t0, 999_000)),
            t0 + Duration::from_millis(5),
            1_000_000,
            1_000_000
        ));
    }
}
