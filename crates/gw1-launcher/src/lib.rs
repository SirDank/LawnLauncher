// LawnLauncher — GW1 Launch Orchestrator, Discovery, Session Guard & Diagnostics
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

pub mod diagnostics;
pub mod discovery;
pub mod presets;
pub mod process;
pub mod session_guard;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum LauncherError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("core error: {0}")]
    Core(#[from] gw1_core::CoreError),
    #[error("frosty bridge error: {0}")]
    Frosty(#[from] gw1_frosty_bridge::FrostyBridgeError),
    #[error("proxy manifest error: {0}")]
    Proxy(#[from] gw1_dinput8_proxy::ProxyError),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("gw1 installation not configured or missing PVZ.Main_Win64_Retail.exe: {0}")]
    InvalidGameDir(String),
    #[error("missing required tool binary: {0}")]
    MissingTool(String),
    #[error("launch process error: {0}")]
    Process(String),
}

pub type Result<T> = std::result::Result<T, LauncherError>;
