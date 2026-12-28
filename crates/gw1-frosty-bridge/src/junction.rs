// LawnLauncher — Safe Unprivileged NTFS Directory Junction & Hardlink Mirroring
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// Never uses Win32 CreateSymbolicLink (which requires UAC or Developer Mode).
// NEVER junctions ModData\<Profile>\Data directly to <GameDir>\Data (which would corrupt stock files).
// SPDX-License-Identifier: GPL-3.0-only

use crate::{FrostyBridgeError, Result};
use std::fs;
use std::path::Path;

/// Mutable Frostbite catalog/superbundle/manifest filenames that Frosty writes fresh into ModData
/// and must NEVER be hardlinked directly to stock `<GameDir>\Data`, `<GameDir>\Patch`, or
/// `<GameDir>\Update\Patch\Data` (since `FileMode.Create` on a hardlink overwrites the stock inode).
const MUTABLE_CATALOG_NAMES: &[&str] = &["layout.toc", "initfs_win32", "cas.cat", "package.mft"];

/// Pure classification for an entry encountered while building a safe `ModData` skeleton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModDataEntryAction {
    /// Keep as a real directory and descend (never junctioned directly to stock `<GameDir>`).
    RealDirectory,
    /// Safe read-only leaf/DLC directory containing no mutable catalogs; may be NTFS-junctioned.
    JunctionLeaf,
    /// Immutable archive blob (e.g. `.cas`, `.bin`) safe to hardlink on NTFS.
    HardlinkImmutableFile,
    /// Mutable Frostbite catalog/superbundle/manifest file or non-regular entry; never link.
    Skip,
}

/// Returns `true` for Frostbite catalog/superbundle/manifest filenames that Frosty rewrites
/// fresh into `ModData` and must never be hardlinked directly to stock game files.
pub fn is_mutable_catalog(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    MUTABLE_CATALOG_NAMES.contains(&lower.as_str())
        || lower.ends_with(".toc")
        || lower.ends_with(".cat")
        || lower.ends_with(".mft")
        || lower.ends_with(".sb")
}

/// Pure safety classifier for direct children of `<GameDir>\Update`.
pub fn classify_update_dir_entry(
    name: &str,
    is_dir: bool,
    is_file: bool,
    contains_mutable_catalogs: bool,
) -> ModDataEntryAction {
    if is_dir {
        if name.eq_ignore_ascii_case("Patch") || contains_mutable_catalogs {
            ModDataEntryAction::RealDirectory
        } else {
            ModDataEntryAction::JunctionLeaf
        }
    } else if is_file && !is_mutable_catalog(name) {
        ModDataEntryAction::HardlinkImmutableFile
    } else {
        ModDataEntryAction::Skip
    }
}

/// Pure safety classifier for entries inside `Data/`, `Patch/`, `Update/Patch/Data/`, or
/// any non-junctionable DLC subtree.
pub fn classify_leaf_dir_entry(
    name: &str,
    is_dir: bool,
    is_file: bool,
    depth: usize,
    contains_mutable_catalogs: bool,
) -> ModDataEntryAction {
    if is_dir {
        if depth >= 1 && !contains_mutable_catalogs {
            ModDataEntryAction::JunctionLeaf
        } else {
            ModDataEntryAction::RealDirectory
        }
    } else if is_file && !is_mutable_catalog(name) {
        ModDataEntryAction::HardlinkImmutableFile
    } else {
        ModDataEntryAction::Skip
    }
}

/// Prepares `<GameDir>\ModData\<Profile>` safely without EVER exposing `<GameDir>\Data`,
/// `<GameDir>\Patch`, or GW1's `<GameDir>\Update\Patch\Data` to in-place overwrites:
/// 1. Ensures `Data`, `Patch`, `Update`, and `Update\Patch\Data` are REAL directories (not
///    reparse points/junctions). Any stale top-level junction is unlinked first.
/// 2. Mirrors untouched read-only leaf subdirectories (and non-`Patch` DLC folders under `Update\`)
///    via unprivileged NTFS Directory Junctions where safe, hardlinking only immutable `.cas`/`.bin`
///    blobs (never `.toc`/`.cat`/`.mft`/`.sb`/`initfs_Win32`).
pub fn prepare_safe_moddata_tree(game_dir: &Path, profile_moddata_dir: &Path) -> Result<()> {
    let source_data = game_dir.join("Data");
    if !source_data.is_dir() {
        return Err(FrostyBridgeError::Junction(format!(
            "base game Data directory not found at {}",
            source_data.display()
        )));
    }

    fs::create_dir_all(profile_moddata_dir)?;

    let dst_data = profile_moddata_dir.join("Data");
    ensure_real_directory(&dst_data)?;
    mirror_tree_read_only_leaves(&source_data, &dst_data, 0)?;

    let source_patch = game_dir.join("Patch");
    if source_patch.is_dir() {
        let dst_patch = profile_moddata_dir.join("Patch");
        ensure_real_directory(&dst_patch)?;
        mirror_tree_read_only_leaves(&source_patch, &dst_patch, 0)?;
    }

    // GW1 (ProfileVersion.PlantsVsZombiesGardenWarfare) stores its active patch tree at
    // `<GameDir>\Update\Patch\Data` alongside DLC folders under `<GameDir>\Update\<DLC>`.
    let source_update = game_dir.join("Update");
    if source_update.is_dir() {
        let dst_update = profile_moddata_dir.join("Update");
        ensure_real_directory(&dst_update)?;
        mirror_update_tree(&source_update, &dst_update)?;
    }

    Ok(())
}

/// Mirrors `<GameDir>\Update` cleanly for GW1:
/// - `Update\Patch` and `Update\Patch\Data` are always REAL directories so Frosty writes fresh
///   patched catalogs/superbundles without mutating stock GW1 files.
/// - Non-`Patch` DLC subfolders (e.g. `Update\GardenVariety`, `Update\ZombossDown`, etc.) that
///   contain no mutable catalogs anywhere in their subtree can be junctioned directly with 0-UAC.
fn mirror_update_tree(src_update: &Path, dst_update: &Path) -> Result<()> {
    for entry_res in fs::read_dir(src_update)? {
        let entry = entry_res?;
        let file_name = entry.file_name();
        let name_str = file_name.to_string_lossy();
        let src_path = entry.path();
        let dst_path = dst_update.join(&file_name);
        let file_type = entry.file_type()?;

        let is_dir = file_type.is_dir();
        let is_file = file_type.is_file();
        let contains_mutable = is_dir
            && !name_str.eq_ignore_ascii_case("Patch")
            && dir_contains_mutable_catalogs(&src_path);
        match classify_update_dir_entry(&name_str, is_dir, is_file, contains_mutable) {
            ModDataEntryAction::RealDirectory => {
                if name_str.eq_ignore_ascii_case("Patch") {
                    ensure_real_directory(&dst_path)?;
                    let src_patch_data = src_path.join("Data");
                    if src_patch_data.is_dir() {
                        let dst_patch_data = dst_path.join("Data");
                        ensure_real_directory(&dst_patch_data)?;
                        mirror_tree_read_only_leaves(&src_patch_data, &dst_patch_data, 0)?;
                    } else {
                        mirror_tree_read_only_leaves(&src_path, &dst_path, 0)?;
                    }
                } else {
                    ensure_real_directory(&dst_path)?;
                    mirror_tree_read_only_leaves(&src_path, &dst_path, 0)?;
                }
            }
            ModDataEntryAction::JunctionLeaf => {
                if dst_path.exists() || dst_path.symlink_metadata().is_ok() {
                    remove_junction_safe(&dst_path)?;
                }
                create_junction_impl(&src_path, &dst_path)?;
            }
            ModDataEntryAction::HardlinkImmutableFile => {
                if !dst_path.exists() && fs::hard_link(&src_path, &dst_path).is_err() {
                    fs::copy(&src_path, &dst_path)?;
                }
            }
            ModDataEntryAction::Skip => {}
        }
    }
    Ok(())
}

/// Ensures `dir` is a real directory — if a stale junction or symlink exists at `dir`,
/// unlinks it WITHOUT touching the link target, then creates a real directory.
fn ensure_real_directory(dir: &Path) -> Result<()> {
    if is_reparse_or_symlink(dir) {
        remove_junction_only(dir)?;
    }
    fs::create_dir_all(dir)?;
    Ok(())
}

/// Recursively builds a safe ModData skeleton:
/// - Depth 0 (`Data/`, `Patch/`, `Update/Patch/Data/`) and Depth 1 (`Data/Win32/`) are REAL
///   directories so Frosty can freely write patched `layout.toc`, `cas.cat`, `initfs_Win32`, and
///   modded superbundles.
/// - Immutable archive files (`.cas`, `.bin`, etc., excluding `.toc`/`.cat`/`.mft`/`.sb`/`initfs_Win32`)
///   are hardlinked on NTFS (0-UAC, zero extra disk space).
/// - Deeper read-only leaf subdirectories (e.g., `Data/Win32/loc`, `Data/Win32/installation`) that
///   contain no mutable catalogs/superbundles are linked via unprivileged NTFS Directory Junctions.
fn mirror_tree_read_only_leaves(src_dir: &Path, dst_dir: &Path, depth: usize) -> Result<()> {
    for entry_res in fs::read_dir(src_dir)? {
        let entry = entry_res?;
        let file_name = entry.file_name();
        let name_str = file_name.to_string_lossy();
        let src_path = entry.path();
        let dst_path = dst_dir.join(&file_name);
        let file_type = entry.file_type()?;

        let is_dir = file_type.is_dir();
        let is_file = file_type.is_file();
        let contains_mutable = is_dir && depth >= 1 && dir_contains_mutable_catalogs(&src_path);
        match classify_leaf_dir_entry(&name_str, is_dir, is_file, depth, contains_mutable) {
            ModDataEntryAction::JunctionLeaf => {
                if dst_path.exists() || dst_path.symlink_metadata().is_ok() {
                    remove_junction_safe(&dst_path)?;
                }
                create_junction_impl(&src_path, &dst_path)?;
            }
            ModDataEntryAction::RealDirectory => {
                ensure_real_directory(&dst_path)?;
                mirror_tree_read_only_leaves(&src_path, &dst_path, depth + 1)?;
            }
            ModDataEntryAction::HardlinkImmutableFile => {
                if !dst_path.exists() && fs::hard_link(&src_path, &dst_path).is_err() {
                    // Hardlink immutable archive blobs on same volume (0-UAC); fallback to copy across volumes.
                    fs::copy(&src_path, &dst_path)?;
                }
            }
            ModDataEntryAction::Skip => {}
        }
    }
    Ok(())
}

const MAX_CATALOG_SCAN_DEPTH: usize = 8;

fn dir_contains_mutable_catalogs(dir: &Path) -> bool {
    dir_contains_mutable_catalogs_depth(dir, 0)
}

fn dir_contains_mutable_catalogs_depth(dir: &Path, depth: usize) -> bool {
    if depth > MAX_CATALOG_SCAN_DEPTH {
        return true;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return true;
    };
    for entry_res in entries {
        let Ok(entry) = entry_res else {
            return true;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_mutable_catalog(&name) {
            return true;
        }
        let Ok(file_type) = entry.file_type() else {
            return true;
        };
        if file_type.is_symlink() {
            return true;
        }
        if file_type.is_dir() && dir_contains_mutable_catalogs_depth(&entry.path(), depth + 1) {
            return true;
        }
    }
    false
}

/// Checks whether `path` is an NTFS junction/reparse point (Windows) or symlink (Unix).
pub fn is_reparse_or_symlink(path: &Path) -> bool {
    #[cfg(windows)]
    {
        if junction::exists(path).unwrap_or(false) {
            return true;
        }
    }
    path.symlink_metadata()
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

#[cfg(windows)]
fn create_junction_impl(target: &Path, link: &Path) -> Result<()> {
    junction::create(target, link).map_err(|e| {
        FrostyBridgeError::Junction(format!(
            "failed to create unprivileged NTFS junction {} -> {}: {e}",
            link.display(),
            target.display()
        ))
    })
}

#[cfg(not(windows))]
fn create_junction_impl(target: &Path, link: &Path) -> Result<()> {
    std::os::unix::fs::symlink(target, link).map_err(|e| {
        FrostyBridgeError::Junction(format!(
            "failed to create link {} -> {}: {e}",
            link.display(),
            target.display()
        ))
    })
}

fn remove_junction_only(link: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        if junction::exists(link).unwrap_or(false) {
            junction::delete(link).map_err(|e| {
                FrostyBridgeError::Junction(format!(
                    "failed to delete NTFS junction {}: {e}",
                    link.display()
                ))
            })?;
            let _ = fs::remove_dir(link);
            return Ok(());
        }
    }

    if let Ok(meta) = link.symlink_metadata() {
        if meta.file_type().is_symlink() {
            fs::remove_file(link).or_else(|_| fs::remove_dir(link))?;
        }
    }
    Ok(())
}

/// Safely removes a directory tree (such as `<GameDir>\ModData` or a profile folder) by
/// unlinking every nested NTFS Directory Junction / symlink FIRST before deleting real files,
/// guaranteeing stock `<GameDir>\Data` and `<GameDir>\Update` files can NEVER be deleted.
pub fn remove_junction_safe(path: &Path) -> Result<()> {
    if is_reparse_or_symlink(path) {
        return remove_junction_only(path);
    }

    if let Ok(meta) = path.symlink_metadata() {
        if meta.is_dir() {
            for entry in fs::read_dir(path)? {
                let entry = entry?;
                remove_junction_safe(&entry.path())?;
            }
            fs::remove_dir(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// Live diagnostics probe confirming unprivileged NTFS junction creation works
/// inside the target directory without UAC elevation.
pub fn verify_junction_capability(probe_parent: &Path) -> Result<bool> {
    let target = probe_parent.join(".ll_junc_target");
    let link = probe_parent.join(".ll_junc_link");
    fs::create_dir_all(&target)?;
    let _ = remove_junction_safe(&link);
    let created = create_junction_impl(&target, &link).is_ok();
    let _ = remove_junction_safe(&link);
    let _ = fs::remove_dir_all(&target);
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn prepares_safe_moddata_without_junctioning_top_level_data_or_gw1_update_patch() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("GW1");
        let win32_dir = game_dir.join("Data").join("Win32");
        let installation_dir = win32_dir.join("installation");
        let update_patch_data = game_dir.join("Update").join("Patch").join("Data");
        let update_dlc = game_dir.join("Update").join("GardenVariety");
        fs::create_dir_all(&installation_dir).unwrap();
        fs::create_dir_all(&update_patch_data).unwrap();
        fs::create_dir_all(&update_dlc).unwrap();

        fs::write(game_dir.join("Data").join("layout.toc"), b"stock_toc").unwrap();
        fs::write(win32_dir.join("cas_01.cas"), b"stock_cas").unwrap();
        fs::write(win32_dir.join("globals.sb"), b"stock_sb").unwrap();
        fs::write(installation_dir.join("chunk.bin"), b"stock_bin").unwrap();
        fs::write(update_patch_data.join("layout.toc"), b"stock_patch_toc").unwrap();
        fs::write(update_patch_data.join("cas_01.cas"), b"stock_patch_cas").unwrap();
        fs::write(update_dlc.join("dlc_blob.cas"), b"stock_dlc").unwrap();

        let moddata_profile = game_dir.join("ModData").join("offline-ai");
        prepare_safe_moddata_tree(&game_dir, &moddata_profile).unwrap();

        // Top-level Data/, Update/, and Update/Patch/Data/ must be REAL directories
        assert!(!is_reparse_or_symlink(&moddata_profile.join("Data")));
        assert!(!is_reparse_or_symlink(&moddata_profile.join("Update")));
        assert!(!is_reparse_or_symlink(
            &moddata_profile.join("Update").join("Patch").join("Data")
        ));
        // Non-Patch DLC folder without mutable catalogs is safely junctioned
        assert!(is_reparse_or_symlink(
            &moddata_profile.join("Update").join("GardenVariety")
        ));
        // Mutable layout.toc and .sb files must NOT be hardlinked into ModData
        assert!(!moddata_profile.join("Data").join("layout.toc").exists());
        assert!(!moddata_profile
            .join("Data")
            .join("Win32")
            .join("globals.sb")
            .exists());
        assert!(!moddata_profile
            .join("Update")
            .join("Patch")
            .join("Data")
            .join("layout.toc")
            .exists());

        // Writing patched layout.toc into ModData must NOT overwrite stock files
        fs::write(
            moddata_profile
                .join("Update")
                .join("Patch")
                .join("Data")
                .join("layout.toc"),
            b"modded_patch_toc",
        )
        .unwrap();
        assert_eq!(
            fs::read(update_patch_data.join("layout.toc")).unwrap(),
            b"stock_patch_toc"
        );

        // Immutable archives & leaf installation/DLC dirs are mirrored
        assert!(moddata_profile
            .join("Data")
            .join("Win32")
            .join("cas_01.cas")
            .is_file());
        assert!(moddata_profile
            .join("Update")
            .join("Patch")
            .join("Data")
            .join("cas_01.cas")
            .is_file());
        assert!(moddata_profile
            .join("Data")
            .join("Win32")
            .join("installation")
            .join("chunk.bin")
            .is_file());

        // Safe recursive cleanup removes ModData without harming stock Data/ or Update/
        remove_junction_safe(&moddata_profile).unwrap();
        assert!(game_dir.join("Data").join("layout.toc").is_file());
        assert!(update_patch_data.join("layout.toc").is_file());
        assert!(update_dlc.join("dlc_blob.cas").is_file());
    }

    #[test]
    fn does_not_junction_dlc_directory_with_nested_mutable_catalog() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("GW1");
        let base_data = game_dir.join("Data");
        let dlc_data = game_dir.join("Update").join("GardenVariety").join("Data");
        fs::create_dir_all(&base_data).unwrap();
        fs::create_dir_all(&dlc_data).unwrap();
        fs::write(dlc_data.join("layout.toc"), b"stock_dlc_toc").unwrap();
        fs::write(dlc_data.join("cas_01.cas"), b"stock_dlc_cas").unwrap();

        let moddata_profile = game_dir.join("ModData").join("official-ea");
        prepare_safe_moddata_tree(&game_dir, &moddata_profile).unwrap();

        let mod_dlc = moddata_profile.join("Update").join("GardenVariety");
        assert!(!is_reparse_or_symlink(&mod_dlc));
        assert!(!mod_dlc.join("Data").join("layout.toc").exists());
        assert!(mod_dlc.join("Data").join("cas_01.cas").is_file());

        fs::write(mod_dlc.join("Data").join("layout.toc"), b"modded_dlc_toc").unwrap();
        assert_eq!(
            fs::read(dlc_data.join("layout.toc")).unwrap(),
            b"stock_dlc_toc"
        );

        remove_junction_safe(&moddata_profile).unwrap();
        assert!(dlc_data.join("layout.toc").is_file());
    }

    #[test]
    fn mutable_catalog_classifier_covers_frostbite_extensions_case_insensitively() {
        for mutable in [
            "layout.toc",
            "LAYOUT.TOC",
            "initfs_Win32",
            "INITFS_WIN32",
            "cas.cat",
            "CAS.CAT",
            "package.mft",
            "custom.toc",
            "delta.cat",
            "patch.mft",
            "globals.sb",
            "Levels.SB",
        ] {
            assert!(
                is_mutable_catalog(mutable),
                "expected {mutable} to be classified mutable"
            );
        }

        for immutable in [
            "cas_01.cas",
            "CAS_99.CAS",
            "chunk.bin",
            "readme.txt",
            "data",
        ] {
            assert!(
                !is_mutable_catalog(immutable),
                "expected {immutable} to be classified immutable"
            );
        }
    }

    #[test]
    fn pure_moddata_entry_classifiers_enforce_safety_invariants() {
        // Update/Patch must always stay a real directory regardless of casing or scan result.
        for patch_name in ["Patch", "patch", "PATCH"] {
            for has_mutable in [false, true] {
                assert_eq!(
                    classify_update_dir_entry(patch_name, true, false, has_mutable),
                    ModDataEntryAction::RealDirectory
                );
            }
        }

        // DLC dirs under Update/ are junctioned only when free of mutable catalogs.
        assert_eq!(
            classify_update_dir_entry("GardenVariety", true, false, false),
            ModDataEntryAction::JunctionLeaf
        );
        assert_eq!(
            classify_update_dir_entry("GardenVariety", true, false, true),
            ModDataEntryAction::RealDirectory
        );

        // Mutable files and non-regular entries (symlinks/specials) are never linked.
        assert_eq!(
            classify_update_dir_entry("layout.toc", false, true, false),
            ModDataEntryAction::Skip
        );
        assert_eq!(
            classify_update_dir_entry("cas_01.cas", false, true, false),
            ModDataEntryAction::HardlinkImmutableFile
        );
        assert_eq!(
            classify_update_dir_entry("symlink_blob", false, false, false),
            ModDataEntryAction::Skip
        );

        // Depth 0 dirs (e.g. Data/Win32) are always RealDirectory even without mutable files.
        assert_eq!(
            classify_leaf_dir_entry("Win32", true, false, 0, false),
            ModDataEntryAction::RealDirectory
        );
        // Depth >= 1 leaf dirs junction only when immutable.
        for depth in 1..=5 {
            assert_eq!(
                classify_leaf_dir_entry("installation", true, false, depth, false),
                ModDataEntryAction::JunctionLeaf
            );
            assert_eq!(
                classify_leaf_dir_entry("levels", true, false, depth, true),
                ModDataEntryAction::RealDirectory
            );
            assert_eq!(
                classify_leaf_dir_entry("globals.sb", false, true, depth, false),
                ModDataEntryAction::Skip
            );
            assert_eq!(
                classify_leaf_dir_entry("cas_02.cas", false, true, depth, false),
                ModDataEntryAction::HardlinkImmutableFile
            );
            assert_eq!(
                classify_leaf_dir_entry("other", false, false, depth, false),
                ModDataEntryAction::Skip
            );
        }
    }
}
