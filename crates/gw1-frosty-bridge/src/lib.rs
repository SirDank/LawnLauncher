// LawnLauncher — Hybrid Frosty Bridge (NDJSON Runner, Unprivileged NTFS Junctions, SHA-256 Cache)
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

pub mod cache;
pub mod junction;
pub mod runner;

pub use cache::{compute_build_fingerprint, BuildFingerprintInput, WORKER_PROTOCOL_VERSION};
pub use junction::{
    classify_leaf_dir_entry, classify_update_dir_entry, is_mutable_catalog, is_reparse_or_symlink,
    prepare_safe_moddata_tree, remove_junction_safe, verify_junction_capability,
    ModDataEntryAction,
};
pub use runner::{
    compile_profile_moddata, run_worker_self_test, FrostyBuildOutcome, FrostyProgressEvent,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum FrostyBridgeError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("core error: {0}")]
    Core(#[from] gw1_core::CoreError),
    #[error("frosty worker executable not found at {0}")]
    WorkerMissing(String),
    #[error("frosty worker exited with code {code}: {message}")]
    WorkerFailed { code: i32, message: String },
    #[error("ntfs junction error: {0}")]
    Junction(String),
}

pub type Result<T> = std::result::Result<T, FrostyBridgeError>;
