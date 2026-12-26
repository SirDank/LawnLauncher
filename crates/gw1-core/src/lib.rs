// LawnLauncher — Portable GW1 Mod Manager & Launch Hub
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

pub mod config;
pub mod db;
pub mod guardrails;
pub mod hash;
pub mod models;
pub mod paths;

#[cfg(test)]
#[path = "../../gw1-dinput8-proxy/src/manifest.rs"]
#[allow(dead_code)]
pub(crate) mod proxy_manifest;

use thiserror::Error;

pub const LKG_STABILITY_SECS: u64 = 45;
pub const GW1_EXE_NAME: &str = "PVZ.Main_Win64_Retail.exe";

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("portable root error: {0}")]
    PortablePath(String),
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    SerdeJson(#[from] serde_json::Error),
    #[error("config parse error: {0}")]
    TomlDe(#[from] toml::de::Error),
    #[error("config serialize error: {0}")]
    TomlSer(#[from] toml::ser::Error),
    #[error("entity not found: {0}")]
    NotFound(String),
    #[error("invalid launch manifest: {0}")]
    InvalidManifest(String),
    #[error("{0}")]
    InvalidInput(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;
