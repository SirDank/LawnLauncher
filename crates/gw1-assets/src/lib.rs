// LawnLauncher — Asset Manifest Loader, Resumable Fetcher, Local Importer & Pure-Rust Atomic Self-Updater
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

pub mod downloader;
pub mod importer;
pub mod manifest;
pub mod matching;
pub mod updater;

use thiserror::Error;

pub const MAX_RELEASE_ASSET_BYTES: u64 = 2_000_000_000;

#[derive(Debug, Error)]
pub enum AssetsError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("fbmod parse error: {0}")]
    Fbmod(#[from] gw1_fbmod::FbmodError),
    #[error("core error: {0}")]
    Core(#[from] gw1_core::CoreError),
    #[error("sha-256 verification failed for {asset}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        asset: String,
        expected: String,
        actual: String,
    },
    #[error("asset not ready for download (pending staging): {0}")]
    PendingStaging(String),
    #[error("insufficient free disk space for {asset}: need {required_bytes} bytes (2x asset size), only {available_bytes} bytes free")]
    InsufficientDiskSpace {
        asset: String,
        required_bytes: u64,
        available_bytes: u64,
    },
    #[error("unsupported archive or import error: {0}")]
    Import(String),
    #[error("update error: {0}")]
    Update(String),
}

pub type Result<T> = std::result::Result<T, AssetsError>;
