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
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub asset_id: String,
    pub filename: String,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub status: String,
}

/// Constructs an HTTP client with explicit User-Agent and timeouts for GitHub Releases fetches.
pub fn build_http_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent("LawnLauncher/0.1")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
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
    if expected_sha256.eq_ignore_ascii_case("pending_staging") {
        return Err(AssetsError::PendingStaging(asset_id.to_string()));
    }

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
    let existing_len = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);

    let mut req = client.get(url).header("User-Agent", "LawnLauncher/0.1");
    if existing_len > 0 {
        req = req.header("Range", format!("bytes={existing_len}-"));
    }

    let resp = req.send().await?.error_for_status()?;
    let resumed = resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let content_len = resp.content_length().unwrap_or(0);
    let total_bytes = if resumed {
        existing_len + content_len
    } else {
        content_len
    };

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

    let mut stream = resp.bytes_stream();
    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res?;
        file.write_all(&chunk)?;
        downloaded += chunk.len() as u64;
        on_progress(DownloadProgress {
            asset_id: asset_id.to_string(),
            filename: filename.clone(),
            bytes_downloaded: downloaded,
            total_bytes,
            status: "downloading".into(),
        });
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

    fs::rename(&part_path, dest_path)?;
    on_progress(DownloadProgress {
        asset_id: asset_id.to_string(),
        filename,
        bytes_downloaded: downloaded,
        total_bytes: total_bytes.max(downloaded),
        status: "verified".into(),
    });
    Ok(())
}
