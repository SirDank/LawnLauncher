// LawnLauncher — Native Rust Frosty .fbmod (v4 & v5) Inspector
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// Based on FrostyToolsuite .fbmod format definitions (GPL-3.0).
// SPDX-License-Identifier: GPL-3.0-only

pub mod conflicts;
pub mod parser;

pub use conflicts::{detect_asset_overlaps, AssetOverlap};
pub use parser::{
    inspect_fbmod_bytes, inspect_fbmod_file, FbmodMetadata, FbmodResourceEntry, FbmodResourceType,
    GW1_GAME_PROFILE,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum FbmodError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid .fbmod magic header (expected FROSTY\\0\\x01)")]
    InvalidMagic,
    #[error("unsupported .fbmod format version {0} (supported: v4, v5)")]
    UnsupportedVersion(u32),
    #[error("unexpected end of file while parsing {0}")]
    UnexpectedEof(&'static str),
    #[error("invalid utf-8 string in {0}")]
    InvalidUtf8(&'static str),
}

pub type Result<T> = std::result::Result<T, FbmodError>;
