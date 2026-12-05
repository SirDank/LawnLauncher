// LawnLauncher — Local Mod Importer (.fbmod & .zip native Rust + Windows tar.exe .rar/.7z fallback)
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::{AssetsError, Result};
use gw1_core::db::StateStore;
use gw1_core::models::{ModGuardrails, ModRecord};
use gw1_core::paths::PortablePaths;
use gw1_fbmod::inspect_fbmod_file;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use zip::ZipArchive;

/// Imports a local `.fbmod`, `.zip`, `.rar`, or `.7z` mod archive into `mods/local/`,
/// parses `.fbmod` v4/v5 metadata & touched EBX/Res/Chunk assets, and registers in SQLite.
pub fn import_local_mod(
    paths: &PortablePaths,
    store: &StateStore,
    source_path: &Path,
) -> Result<Vec<ModRecord>> {
    if !source_path.is_file() {
        return Err(AssetsError::Import(format!(
            "file does not exist: {}",
            source_path.display()
        )));
    }

    let ext = source_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let extracted_fbmods: Vec<PathBuf> = match ext.as_str() {
        "fbmod" => {
            let file_name = sanitize_filename(source_path)?;
            let dest = paths.mods_local_dir.join(&file_name);
            fs::copy(source_path, &dest)?;
            vec![dest]
        }
        "zip" => extract_fbmods_from_zip(source_path, &paths.mods_local_dir)?,
        "rar" | "7z" => extract_fbmods_with_windows_tar(source_path, &paths.mods_local_dir)?,
        other => {
            return Err(AssetsError::Import(format!(
                "unsupported mod extension '.{other}' (expected .fbmod, .zip, .rar, or .7z)"
            )));
        }
    };

    if extracted_fbmods.is_empty() {
        return Err(AssetsError::Import(
            "archive did not contain any .fbmod files".into(),
        ));
    }

    let mut imported = Vec::new();
    for fbmod_path in extracted_fbmods {
        let meta = inspect_fbmod_file(&fbmod_path)?;
        let stem = fbmod_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("local-mod");
        let slug = stem
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        let mod_id = format!("local-{slug}-{}", &meta.sha256[..8]);
        let relpath = format!(
            "mods/local/{}",
            fbmod_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "mod.fbmod".into())
        );

        let record = ModRecord {
            id: mod_id,
            name: if meta.title.trim().is_empty() {
                stem.to_string()
            } else {
                meta.title.clone()
            },
            version: if meta.version.trim().is_empty() {
                "1.0".to_string()
            } else {
                meta.version.clone()
            },
            tier: "local".into(),
            category: if meta.category.trim().is_empty() {
                "local".into()
            } else {
                meta.category.to_ascii_lowercase()
            },
            format: "fbmod".into(),
            fbmod_version: Some(meta.format_version),
            source_relpath: relpath,
            size_bytes: meta.file_size_bytes,
            sha256: meta.sha256,
            download_policy: "local".into(),
            installed: true,
            local_import: true,
            opt_in_mutator: false,
            description: meta.description,
            guardrails: ModGuardrails::default(),
            touched_assets: meta.touched_assets,
        };
        store.upsert_mod(&record)?;
        imported.push(record);
    }

    Ok(imported)
}

fn sanitize_filename(path: &Path) -> Result<String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AssetsError::Import("invalid filename".into()))?;
    if name.contains("..") || name.contains('/') || name.contains('\\') {
        return Err(AssetsError::Import("unsafe filename".into()));
    }
    Ok(name.to_string())
}

const MAX_SINGLE_FBMOD_BYTES: u64 = 512 * 1024 * 1024;
const MAX_TOTAL_ZIP_EXTRACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

fn extract_fbmods_from_zip(zip_path: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>> {
    use std::io::Read;

    fs::create_dir_all(dest_dir)?;
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    archive.validate_header_consistency()?;
    let mut out_files = Vec::new();
    let mut total_written: u64 = 0;

    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        if enclosed
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("fbmod"))
            .unwrap_or(false)
        {
            let file_name = sanitize_filename(&enclosed)?;
            let out_path = dest_dir.join(&file_name);
            let mut out_file = File::create(&out_path)?;
            let mut limited = entry.take(MAX_SINGLE_FBMOD_BYTES + 1);
            let written = io::copy(&mut limited, &mut out_file)?;
            if written > MAX_SINGLE_FBMOD_BYTES {
                let _ = fs::remove_file(&out_path);
                return Err(AssetsError::Import(format!(
                    "{file_name} exceeds the 512 MB single-file import limit"
                )));
            }
            total_written = total_written.saturating_add(written);
            if total_written > MAX_TOTAL_ZIP_EXTRACT_BYTES {
                let _ = fs::remove_file(&out_path);
                return Err(AssetsError::Import(
                    "archive exceeds the 2 GB total extraction limit".into(),
                ));
            }
            out_files.push(out_path);
        }
    }

    Ok(out_files)
}

/// Best-effort Windows 11/10 built-in `tar.exe` (libarchive) extraction fallback for local `.rar`/`.7z` files.
fn extract_fbmods_with_windows_tar(archive_path: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>> {
    let tmp_extract = dest_dir.join(".tmp_tar_extract");
    if tmp_extract.exists() {
        let _ = fs::remove_dir_all(&tmp_extract);
    }
    fs::create_dir_all(&tmp_extract)?;

    let status = Command::new("tar.exe")
        .arg("-xf")
        .arg(archive_path)
        .arg("-C")
        .arg(&tmp_extract)
        .status()
        .map_err(|e| {
            AssetsError::Import(format!(
                "tar.exe unavailable for .rar/.7z extraction ({e}); extract manually and import the .fbmod file"
            ))
        })?;

    if !status.success() {
        let _ = fs::remove_dir_all(&tmp_extract);
        return Err(AssetsError::Import(
            "Windows tar.exe could not extract this .rar/.7z archive; unpack manually and import the .fbmod file.".into(),
        ));
    }

    let mut out_files = Vec::new();
    for entry in WalkDir::new(&tmp_extract)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file()
            && entry
                .path()
                .extension()
                .and_then(|s| s.to_str())
                .map(|e| e.eq_ignore_ascii_case("fbmod"))
                .unwrap_or(false)
        {
            let fname = sanitize_filename(entry.path())?;
            let dest = dest_dir.join(fname);
            fs::copy(entry.path(), &dest)?;
            out_files.push(dest);
        }
    }
    let _ = fs::remove_dir_all(&tmp_extract);
    Ok(out_files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw1_fbmod::parser::{build_synthetic_fbmod, GW1_GAME_PROFILE};
    use tempfile::tempdir;

    #[test]
    fn imports_local_fbmod_and_indexes_metadata() {
        let dir = tempdir().unwrap();
        let paths = PortablePaths::from_root(dir.path().join("portable"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();

        let src_fbmod = dir.path().join("MyTestMod.fbmod");
        let bytes = build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "My Local Test Mod",
            "Tester",
            "Visuals",
            "1.2",
            "Local fixture",
            Some(""),
            &["levels/test/sky.ebx"],
        );
        fs::write(&src_fbmod, bytes).unwrap();

        let imported = import_local_mod(&paths, &store, &src_fbmod).unwrap();
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].name, "My Local Test Mod");
        assert_eq!(imported[0].fbmod_version, Some(5));
        assert!(paths.mods_local_dir.join("MyTestMod.fbmod").is_file());
    }
}
