// LawnLauncher — Local Mod Importer, Automated Curated-Card Matching & Downloads Auto-Scanner
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::manifest::LEGACY_CORE_MOD_RENAMES;
use crate::{AssetsError, Result};
use gw1_core::db::StateStore;
use gw1_core::models::{ModGuardrails, ModRecord};
use gw1_core::paths::PortablePaths;
use gw1_fbmod::{inspect_fbmod_file, FbmodMetadata};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use zip::ZipArchive;

/// Supports Heavy GW1 mods such as Graveyard Ops (905 MB) while guarding against zip bombs.
const MAX_SINGLE_FBMOD_BYTES: u64 = 1536 * 1024 * 1024; // 1.5 GiB
const MAX_TOTAL_ZIP_EXTRACT_BYTES: u64 = 3 * 1024 * 1024 * 1024; // 3 GiB

#[derive(Debug, Clone)]
pub struct InspectedExtractedMod {
    pub staged_path: PathBuf,
    pub original_filename: String,
    pub metadata: FbmodMetadata,
}

/// Performs all disk-heavy archive extraction, `.fbmod` v4/v5 parsing, and SHA-256 hashing
/// without touching SQLite so callers (e.g. async Tauri commands) can run this on a blocking
/// thread before acquiring the `StateStore` lock.
pub fn extract_and_inspect_mod_source(
    paths: &PortablePaths,
    source_path: &Path,
) -> Result<Vec<InspectedExtractedMod>> {
    if !source_path.is_file() {
        return Err(AssetsError::Import(format!(
            "file does not exist: {}",
            source_path.display()
        )));
    }

    fs::create_dir_all(&paths.mods_local_dir)?;

    let ext = source_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let (extracted_fbmods, cleanup_on_err): (Vec<PathBuf>, bool) = match ext.as_str() {
        "fbmod" => {
            // Validate and hash .fbmod once BEFORE copying into mods/local so corrupt/non-GW1
            // files never linger and large archives are not SHA-256 hashed twice.
            let meta = inspect_fbmod_file(source_path)?;
            let mut file_name = sanitize_filename(source_path)?;
            let mut dest = paths.mods_local_dir.join(&file_name);
            if source_path != dest
                && dest.is_file()
                && gw1_core::hash::sha256_file(&dest)
                    .map(|existing| !existing.eq_ignore_ascii_case(&meta.sha256))
                    .unwrap_or(true)
            {
                let stem = Path::new(&file_name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("mod");
                file_name = format!("{stem}_{}.fbmod", &meta.sha256[..8]);
                dest = paths.mods_local_dir.join(&file_name);
            }
            if source_path != dest {
                fs::copy(source_path, &dest)?;
            }
            return Ok(vec![InspectedExtractedMod {
                staged_path: dest,
                original_filename: file_name,
                metadata: meta,
            }]);
        }
        "zip" => (
            extract_fbmods_from_zip(source_path, &paths.mods_local_dir)?,
            true,
        ),
        "rar" | "7z" => (
            extract_fbmods_with_windows_tar(source_path, &paths.mods_local_dir)?,
            true,
        ),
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

    let mut inspected: Vec<InspectedExtractedMod> = Vec::with_capacity(extracted_fbmods.len());
    for (idx, fbmod_path) in extracted_fbmods.iter().enumerate() {
        let meta = match inspect_fbmod_file(fbmod_path) {
            Ok(m) => m,
            Err(err) => {
                if cleanup_on_err {
                    for p in &extracted_fbmods[idx..] {
                        let _ = fs::remove_file(p);
                    }
                    for prev in &inspected {
                        let _ = fs::remove_file(&prev.staged_path);
                    }
                }
                return Err(err.into());
            }
        };
        let original_filename = fbmod_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "mod.fbmod".into());
        inspected.push(InspectedExtractedMod {
            staged_path: fbmod_path.clone(),
            original_filename,
            metadata: meta,
        });
    }
    Ok(inspected)
}

/// Commits extracted `.fbmod` files into SQLite, matching curated catalog entries strictly by
/// exact SHA-256 digest or exact normalized canonical filename (including legacy renames) so
/// similarly named custom local mods never overwrite curated cards.
pub fn commit_inspected_mods(
    paths: &PortablePaths,
    store: &StateStore,
    inspected: Vec<InspectedExtractedMod>,
) -> Result<Vec<ModRecord>> {
    let existing_mods = store.list_mods()?;
    let curated_mods: Vec<&ModRecord> = existing_mods.iter().filter(|m| !m.local_import).collect();
    let mut imported = Vec::with_capacity(inspected.len());

    for item in inspected {
        if let Some(curated) = match_curated_mod(&item, &curated_mods) {
            let canonical_dest = paths.root.join(&curated.source_relpath);
            if let Some(parent) = canonical_dest.parent() {
                fs::create_dir_all(parent)?;
            }
            if item.staged_path != canonical_dest
                && fs::rename(&item.staged_path, &canonical_dest).is_err()
            {
                fs::copy(&item.staged_path, &canonical_dest)?;
                let _ = fs::remove_file(&item.staged_path);
            }

            let mut updated = (*curated).clone();
            updated.installed = true;
            updated.local_import = false;
            updated.fbmod_version = Some(item.metadata.format_version);
            updated.size_bytes = item.metadata.file_size_bytes;
            let expected_sha = curated.sha256.trim();
            updated.update_available = expected_sha.len() == 64
                && expected_sha.bytes().all(|b| b.is_ascii_hexdigit())
                && !expected_sha.eq_ignore_ascii_case(&item.metadata.sha256);
            updated.sha256 = item.metadata.sha256;
            if !item.metadata.touched_assets.is_empty() {
                updated.touched_assets = item.metadata.touched_assets;
            }
            store.upsert_mod(&updated)?;
            let _ = store.clear_build_fingerprints_for_mod(&updated.id);
            imported.push(updated);
            continue;
        }

        let stem = Path::new(&item.original_filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("local-mod");
        let slug = stem
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        let mod_id = format!("local-{slug}-{}", &item.metadata.sha256[..8]);
        let relpath = format!("mods/local/{}", item.original_filename);

        let record = ModRecord {
            id: mod_id,
            name: if item.metadata.title.trim().is_empty() {
                stem.to_string()
            } else {
                item.metadata.title
            },
            version: if item.metadata.version.trim().is_empty() {
                "1.0".to_string()
            } else {
                item.metadata.version
            },
            tier: "local".into(),
            category: if item.metadata.category.trim().is_empty() {
                "local".into()
            } else {
                item.metadata.category.to_ascii_lowercase()
            },
            format: "fbmod".into(),
            fbmod_version: Some(item.metadata.format_version),
            source_relpath: relpath,
            size_bytes: item.metadata.file_size_bytes,
            sha256: item.metadata.sha256,
            download_policy: "local".into(),
            installed: true,
            update_available: false,
            local_import: true,
            opt_in_mutator: false,
            description: item.metadata.description,
            external_url: None,
            guardrails: ModGuardrails::default(),
            touched_assets: item.metadata.touched_assets,
        };
        store.upsert_mod(&record)?;
        imported.push(record);
    }

    Ok(imported)
}

/// Imports a local `.fbmod`, `.zip`, `.rar`, or `.7z` mod archive, automatically matching curated
/// catalog entries when possible or registering custom mods under `mods/local/`.
pub fn import_local_mod(
    paths: &PortablePaths,
    store: &StateStore,
    source_path: &Path,
) -> Result<Vec<ModRecord>> {
    let inspected = extract_and_inspect_mod_source(paths, source_path)?;
    commit_inspected_mods(paths, store, inspected)
}

/// Locates the current user's default Downloads folder (`%USERPROFILE%\Downloads` on Windows,
/// `$HOME/Downloads` on Unix).
pub fn resolve_user_downloads_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let downloads = PathBuf::from(home).join("Downloads");
    downloads.is_dir().then_some(downloads)
}

/// Discovers candidate `.fbmod`/`.zip`/`.rar`/`.7z` files inside `downloads_dir` whose filename
/// matches any uninstalled curated mod in `curated_mods` (avoiding unpacking unrelated archives).
pub fn find_curated_download_candidates(
    downloads_dir: &Path,
    uninstalled_curated: &[ModRecord],
) -> Vec<PathBuf> {
    if uninstalled_curated.is_empty() || !downloads_dir.is_dir() {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(downloads_dir) else {
        return Vec::new();
    };

    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "fbmod" | "zip" | "rar" | "7z") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if uninstalled_curated
            .iter()
            .any(|curated| filename_looks_like_curated(stem, curated))
        {
            candidates.push(path);
        }
    }
    candidates.sort();
    candidates
}

/// Scans `downloads_dir` (or the OS Downloads folder if `None`) for downloaded archives/files
/// belonging to uninstalled curated mods, extracts & matches them automatically, and commits
/// any curated matches directly into their canonical catalog cards.
pub fn scan_downloads_for_curated_mods(
    paths: &PortablePaths,
    store: &StateStore,
    custom_dir: Option<&Path>,
) -> Result<Vec<ModRecord>> {
    let downloads_dir = match custom_dir {
        Some(dir) => dir.to_path_buf(),
        None => match resolve_user_downloads_dir() {
            Some(dir) => dir,
            None => return Ok(Vec::new()),
        },
    };

    let uninstalled: Vec<ModRecord> = store
        .list_mods()?
        .into_iter()
        .filter(|m| !m.local_import && !m.installed)
        .collect();

    let candidates = find_curated_download_candidates(&downloads_dir, &uninstalled);
    let mut matched_records = Vec::new();

    for candidate in candidates {
        let Ok(inspected) = extract_and_inspect_mod_source(paths, &candidate) else {
            continue;
        };
        let curated_only: Vec<InspectedExtractedMod> = inspected
            .into_iter()
            .filter(|item| {
                let curated_refs: Vec<&ModRecord> = uninstalled.iter().collect();
                let is_match = match_curated_mod(item, &curated_refs).is_some();
                if !is_match {
                    let _ = fs::remove_file(&item.staged_path);
                }
                is_match
            })
            .collect();
        if curated_only.is_empty() {
            continue;
        }
        if let Ok(committed) = commit_inspected_mods(paths, store, curated_only) {
            matched_records.extend(committed);
        }
    }

    Ok(matched_records)
}

fn normalize_stem_key(stem: &str) -> String {
    stem.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn canonical_stem_keys(curated: &ModRecord) -> Vec<String> {
    let target_filename = Path::new(&curated.source_relpath)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let target_stem = Path::new(target_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let mut keys = Vec::new();
    let canonical = normalize_stem_key(target_stem);
    if !canonical.is_empty() {
        keys.push(canonical);
    }
    for (legacy_name, static_name) in LEGACY_CORE_MOD_RENAMES {
        if static_name.eq_ignore_ascii_case(target_filename) {
            let legacy_stem = Path::new(legacy_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let legacy_key = normalize_stem_key(legacy_stem);
            if !legacy_key.is_empty() && !keys.contains(&legacy_key) {
                keys.push(legacy_key);
            }
        }
    }
    keys
}

fn filename_looks_like_curated(candidate_stem: &str, curated: &ModRecord) -> bool {
    let cand_key = normalize_stem_key(candidate_stem);
    if cand_key.is_empty() {
        return false;
    }
    canonical_stem_keys(curated).contains(&cand_key)
}

fn match_curated_mod<'a>(
    item: &InspectedExtractedMod,
    curated_mods: &[&'a ModRecord],
) -> Option<&'a ModRecord> {
    // 1. Exact cryptographic SHA-256 match
    if let Some(m) = curated_mods.iter().copied().find(|c| {
        c.sha256.len() == 64
            && c.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            && c.sha256.eq_ignore_ascii_case(&item.metadata.sha256)
    }) {
        return Some(m);
    }

    // 2. Exact normalized filename stem match against canonical install_relpath (or legacy rename)
    let item_stem = Path::new(&item.original_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    curated_mods
        .iter()
        .copied()
        .find(|c| filename_looks_like_curated(item_stem, c))
}

fn is_windows_reserved_stem(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn sanitize_filename(path: &Path) -> Result<String> {
    if !path.has_root()
        && path
            .components()
            .any(|c| matches!(c, std::path::Component::Prefix(_)))
    {
        return Err(AssetsError::Import("unsafe filename".into()));
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AssetsError::Import("invalid filename".into()))?;
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || name.ends_with('.')
        || name.ends_with(' ')
        || name.chars().any(|c| c.is_control())
    {
        return Err(AssetsError::Import("unsafe filename".into()));
    }
    let stem = name.split('.').next().unwrap_or(name);
    if is_windows_reserved_stem(stem) {
        return Err(AssetsError::Import("reserved Windows filename".into()));
    }
    Ok(name.to_string())
}

fn unique_extracted_filename(file_name: &str, used_names: &mut HashSet<String>) -> String {
    let lower = file_name.to_ascii_lowercase();
    if used_names.insert(lower) {
        return file_name.to_string();
    }
    let path = Path::new(file_name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("mod");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("fbmod");
    let mut counter = 1u32;
    loop {
        let candidate = format!("{stem}_{counter}.{ext}");
        if used_names.insert(candidate.to_ascii_lowercase()) {
            return candidate;
        }
        counter = counter.saturating_add(1);
    }
}

fn extract_fbmods_from_zip(zip_path: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>> {
    use std::io::Read;

    fs::create_dir_all(dest_dir)?;
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    archive.validate_header_consistency()?;
    let mut out_files = Vec::new();
    let mut used_names = HashSet::new();
    let mut total_written: u64 = 0;

    let cleanup_extracted = |paths: &[PathBuf]| {
        for p in paths {
            let _ = fs::remove_file(p);
        }
    };

    for i in 0..archive.len() {
        let entry = match archive.by_index(i) {
            Ok(e) => e,
            Err(err) => {
                cleanup_extracted(&out_files);
                return Err(err.into());
            }
        };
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
            let base_name = match sanitize_filename(&enclosed) {
                Ok(n) => n,
                Err(err) => {
                    cleanup_extracted(&out_files);
                    return Err(err);
                }
            };
            let file_name = unique_extracted_filename(&base_name, &mut used_names);
            let out_path = dest_dir.join(&file_name);
            let mut out_file = match File::create(&out_path) {
                Ok(f) => f,
                Err(err) => {
                    cleanup_extracted(&out_files);
                    return Err(err.into());
                }
            };
            let mut limited = entry.take(MAX_SINGLE_FBMOD_BYTES + 1);
            let written = match io::copy(&mut limited, &mut out_file) {
                Ok(w) => w,
                Err(err) => {
                    drop(out_file);
                    let _ = fs::remove_file(&out_path);
                    cleanup_extracted(&out_files);
                    return Err(err.into());
                }
            };
            if written > MAX_SINGLE_FBMOD_BYTES {
                drop(out_file);
                let _ = fs::remove_file(&out_path);
                cleanup_extracted(&out_files);
                return Err(AssetsError::Import(format!(
                    "{file_name} exceeds the 1.5 GB single-file import limit"
                )));
            }
            total_written = total_written.saturating_add(written);
            if total_written > MAX_TOTAL_ZIP_EXTRACT_BYTES {
                drop(out_file);
                let _ = fs::remove_file(&out_path);
                cleanup_extracted(&out_files);
                return Err(AssetsError::Import(
                    "archive exceeds the 3 GB total extraction limit".into(),
                ));
            }
            out_files.push(out_path);
        }
    }

    Ok(out_files)
}

/// Best-effort Windows 11/10 built-in `tar.exe` (libarchive) extraction fallback for local `.rar`/`.7z` files.
fn extract_fbmods_with_windows_tar(archive_path: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(dest_dir)?;
    let tmp_extract = tempfile::tempdir_in(dest_dir)?;

    let mut cmd = Command::new("tar.exe");
    cmd.arg("-xf")
        .arg(archive_path)
        .arg("-C")
        .arg(tmp_extract.path());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let status = cmd.status().map_err(|e| {
        AssetsError::Import(format!(
            "tar.exe unavailable for .rar/.7z extraction ({e}); extract manually and import the .fbmod file"
        ))
    })?;

    if !status.success() {
        return Err(AssetsError::Import(
            "Windows tar.exe could not extract this .rar/.7z archive; unpack manually and import the .fbmod file.".into(),
        ));
    }

    let mut out_files = Vec::new();
    let mut used_names = HashSet::new();
    let mut total_written: u64 = 0;
    for entry in WalkDir::new(tmp_extract.path())
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.path_is_symlink() || !entry.file_type().is_file() {
            continue;
        }
        if entry
            .path()
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("fbmod"))
            .unwrap_or(false)
        {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if size > MAX_SINGLE_FBMOD_BYTES {
                for p in &out_files {
                    let _ = fs::remove_file(p);
                }
                return Err(AssetsError::Import(
                    "extracted .fbmod exceeds the 1.5 GB single-file import limit".into(),
                ));
            }
            total_written = total_written.saturating_add(size);
            if total_written > MAX_TOTAL_ZIP_EXTRACT_BYTES {
                for p in &out_files {
                    let _ = fs::remove_file(p);
                }
                return Err(AssetsError::Import(
                    "archive exceeds the 3 GB total extraction limit".into(),
                ));
            }
            let base_name = sanitize_filename(entry.path())?;
            let fname = unique_extracted_filename(&base_name, &mut used_names);
            let dest = dest_dir.join(fname);
            fs::copy(entry.path(), &dest)?;
            out_files.push(dest);
        }
    }
    Ok(out_files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw1_fbmod::parser::{build_synthetic_fbmod, GW1_GAME_PROFILE};
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn seed_curated_heavy_mod(store: &StateStore) {
        store
            .upsert_mod(&ModRecord {
                id: "fresh-bloom".into(),
                name: "Fresh-Bloom Remastered".into(),
                version: "1.0.4".into(),
                tier: "heavy".into(),
                category: "visuals".into(),
                format: "fbmod".into(),
                fbmod_version: Some(5),
                source_relpath: "mods/heavy/FreshBloom.fbmod".into(),
                size_bytes: 186_272_419,
                sha256: "pending_staging".into(),
                download_policy: "external_nexus".into(),
                installed: false,
                update_available: false,
                local_import: false,
                opt_in_mutator: false,
                description: "Lighting overhaul".into(),
                external_url: Some(
                    "https://www.nexusmods.com/plantsvszombiesgardenwarfare/mods/13".into(),
                ),
                guardrails: ModGuardrails::default(),
                touched_assets: vec![],
            })
            .unwrap();
    }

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
        assert!(imported[0].local_import);
        assert_eq!(imported[0].name, "My Local Test Mod");
        assert_eq!(imported[0].fbmod_version, Some(5));
        assert!(paths.mods_local_dir.join("MyTestMod.fbmod").is_file());
    }

    #[test]
    fn auto_matches_imported_archive_directly_into_curated_heavy_card() {
        let dir = tempdir().unwrap();
        let paths = PortablePaths::from_root(dir.path().join("portable"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();
        seed_curated_heavy_mod(&store);

        let downloads = dir.path().join("Downloads");
        fs::create_dir_all(&downloads).unwrap();

        // Simulate a Downloads ZIP archive whose exact canonical filename matches FreshBloom.fbmod
        let nexus_zip = downloads.join("FreshBloom.zip");
        let fbmod_bytes = build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "Fresh-Bloom Remastered",
            "Author",
            "Visuals",
            "1.0.4",
            "Lighting overhaul",
            Some(""),
            &["levels/lighting/global_env.ebx"],
        );
        {
            let mut z = ZipWriter::new(File::create(&nexus_zip).unwrap());
            z.start_file("FreshBloom.fbmod", SimpleFileOptions::default())
                .unwrap();
            z.write_all(&fbmod_bytes).unwrap();
            z.finish().unwrap();
        }
        fs::write(
            downloads.join("unrelated-vacation-photos.zip"),
            b"not-a-mod",
        )
        .unwrap();

        let matched = scan_downloads_for_curated_mods(&paths, &store, Some(&downloads)).unwrap();
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].id, "fresh-bloom");
        assert!(!matched[0].local_import);
        assert!(matched[0].installed);
        assert!(paths.root.join("mods/heavy/FreshBloom.fbmod").is_file());
        // Should NOT leave a duplicate local row in SQLite
        let all_mods = store.list_mods().unwrap();
        assert_eq!(all_mods.len(), 1);
        assert!(all_mods[0].installed);
    }

    #[test]
    fn does_not_overwrite_curated_mod_on_similar_name_or_title() {
        let dir = tempdir().unwrap();
        let paths = PortablePaths::from_root(dir.path().join("portable"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();

        store
            .upsert_mod(&ModRecord {
                id: "unlock-all-achievements".into(),
                name: "Unlock All Achievements".into(),
                version: "1.0".into(),
                tier: "core".into(),
                category: "utility".into(),
                format: "fbmod".into(),
                fbmod_version: Some(5),
                source_relpath: "mods/core/unlock-all-achievements.fbmod".into(),
                size_bytes: 12000,
                sha256: "a".repeat(64),
                download_policy: "auto_on_setup".into(),
                installed: true,
                update_available: false,
                local_import: false,
                opt_in_mutator: false,
                description: "Curated achievement unlocker".into(),
                external_url: None,
                guardrails: ModGuardrails::default(),
                touched_assets: vec![],
            })
            .unwrap();

        let custom_fbmod = dir.path().join("UnlockAll.fbmod");
        let bytes = build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "Unlock All",
            "Creator",
            "Utility",
            "1.0",
            "Custom unlock all mod",
            Some(""),
            &["levels/custom/unlock.ebx"],
        );
        fs::write(&custom_fbmod, bytes).unwrap();

        let imported = import_local_mod(&paths, &store, &custom_fbmod).unwrap();
        assert_eq!(imported.len(), 1);
        assert!(imported[0].local_import);
        assert_eq!(imported[0].name, "Unlock All");
        assert!(imported[0].id.starts_with("local-unlockall-"));
        assert!(paths.mods_local_dir.join("UnlockAll.fbmod").is_file());

        let all_mods = store.list_mods().unwrap();
        assert_eq!(all_mods.len(), 2);
        let curated = all_mods
            .iter()
            .find(|m| m.id == "unlock-all-achievements")
            .unwrap();
        assert_eq!(curated.sha256, "a".repeat(64));
        assert!(!curated.update_available);
    }

    #[test]
    fn matches_exact_legacy_core_filename_rename() {
        let dir = tempdir().unwrap();
        let paths = PortablePaths::from_root(dir.path().join("portable"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();
        store
            .upsert_mod(&ModRecord {
                id: "gw2-abilities-in-gw1".into(),
                name: "GW2 Abilities in GW1".into(),
                version: "3.0".into(),
                tier: "core".into(),
                category: "gameplay".into(),
                format: "fbmod".into(),
                fbmod_version: Some(5),
                source_relpath: "mods/core/gw2-abilities-in-gw1.fbmod".into(),
                size_bytes: 50000,
                sha256: "b".repeat(64),
                download_policy: "manual".into(),
                installed: false,
                update_available: false,
                local_import: false,
                opt_in_mutator: false,
                description: "Legacy rename fixture".into(),
                external_url: None,
                guardrails: ModGuardrails::default(),
                touched_assets: vec![],
            })
            .unwrap();

        let legacy_file = dir.path().join("gw2-abilities-in-gw1-v3.fbmod");
        let bytes = build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "GW2 Abilities",
            "Author",
            "Gameplay",
            "3.0",
            "Legacy",
            Some(""),
            &["levels/gw2/abilities.ebx"],
        );
        fs::write(&legacy_file, bytes).unwrap();

        let imported = import_local_mod(&paths, &store, &legacy_file).unwrap();
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].id, "gw2-abilities-in-gw1");
        assert!(!imported[0].local_import);
    }

    #[test]
    fn corrupt_fbmod_import_leaves_no_orphan_in_mods_local() {
        let dir = tempdir().unwrap();
        let paths = PortablePaths::from_root(dir.path().join("portable"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();

        let corrupt = dir.path().join("corrupt_mod.fbmod");
        fs::write(&corrupt, b"NOT_A_VALID_FROSTY_MOD").unwrap();

        assert!(import_local_mod(&paths, &store, &corrupt).is_err());
        assert!(
            !paths.mods_local_dir.join("corrupt_mod.fbmod").exists(),
            "corrupt .fbmod must not be left orphaned in mods/local"
        );
    }

    #[test]
    fn sanitize_filename_rejects_reserved_and_unsafe_names() {
        assert_eq!(
            sanitize_filename(Path::new("Valid_Mod-1.0.fbmod")).unwrap(),
            "Valid_Mod-1.0.fbmod"
        );
        for bad in [
            "CON.fbmod",
            "nul.fbmod",
            "COM1.fbmod",
            "trailing-dot.fbmod.",
            "has\nnewline.fbmod",
            "C:drive.fbmod",
        ] {
            assert!(
                sanitize_filename(Path::new(bad)).is_err(),
                "expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn extract_fbmods_from_zip_deduplicates_colliding_filenames() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("local");
        let zip_path = dir.path().join("nested.zip");
        let mod_a = build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "Mod A",
            "Author",
            "Visuals",
            "1.0",
            "A",
            Some(""),
            &["a.ebx"],
        );
        let mod_b = build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "Mod B",
            "Author",
            "Visuals",
            "1.0",
            "B",
            Some(""),
            &["b.ebx"],
        );
        {
            let mut z = ZipWriter::new(File::create(&zip_path).unwrap());
            let opts = SimpleFileOptions::default();
            z.start_file("variantA/Same.fbmod", opts).unwrap();
            z.write_all(&mod_a).unwrap();
            z.start_file("variantB/Same.fbmod", opts).unwrap();
            z.write_all(&mod_b).unwrap();
            z.finish().unwrap();
        }
        let extracted = extract_fbmods_from_zip(&zip_path, &dest).unwrap();
        assert_eq!(extracted.len(), 2);
        assert!(dest.join("Same.fbmod").is_file());
        assert!(dest.join("Same_1.fbmod").is_file());
    }

    #[test]
    fn importing_updated_local_fbmod_with_same_filename_preserves_existing_file() {
        let dir = tempdir().unwrap();
        let paths = PortablePaths::from_root(dir.path().join("portable"));
        paths.ensure_layout().unwrap();
        let store = StateStore::open_in_memory().unwrap();

        let src_dir_a = dir.path().join("v1");
        let src_dir_b = dir.path().join("v2");
        fs::create_dir_all(&src_dir_a).unwrap();
        fs::create_dir_all(&src_dir_b).unwrap();

        let path_a = src_dir_a.join("CustomMod.fbmod");
        let path_b = src_dir_b.join("CustomMod.fbmod");
        fs::write(
            &path_a,
            build_synthetic_fbmod(
                5,
                GW1_GAME_PROFILE,
                "Custom Mod v1",
                "Author",
                "Visuals",
                "1.0",
                "First",
                Some(""),
                &["a.ebx"],
            ),
        )
        .unwrap();
        fs::write(
            &path_b,
            build_synthetic_fbmod(
                5,
                GW1_GAME_PROFILE,
                "Custom Mod v2",
                "Author",
                "Visuals",
                "2.0",
                "Second",
                Some(""),
                &["b.ebx"],
            ),
        )
        .unwrap();

        let first = import_local_mod(&paths, &store, &path_a).unwrap();
        let second = import_local_mod(&paths, &store, &path_b).unwrap();
        assert_ne!(first[0].id, second[0].id);
        assert_ne!(first[0].source_relpath, second[0].source_relpath);
        assert!(paths.root.join(&first[0].source_relpath).is_file());
        assert!(paths.root.join(&second[0].source_relpath).is_file());
    }
}
