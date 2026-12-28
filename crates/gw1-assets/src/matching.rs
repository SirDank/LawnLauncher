// LawnLauncher — Pure Curated-Mod Matching & Safe Filename Rules
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::manifest::LEGACY_CORE_MOD_RENAMES;
use crate::{AssetsError, Result};
use gw1_core::models::ModRecord;
use std::collections::HashSet;
use std::path::{Component, Path};

/// Normalizes a filename stem to lowercase ASCII alphanumeric characters for exact stem comparison.
pub fn normalize_stem_key(stem: &str) -> String {
    stem.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Returns the normalized canonical filename stem plus any legacy v1.0.0/v1.0.1 rename stems
/// associated with a curated catalog entry.
pub fn canonical_stem_keys(curated: &ModRecord) -> Vec<String> {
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

/// Returns `true` only when `candidate_stem` matches the curated mod's exact normalized canonical
/// filename stem (or an exact legacy rename stem).
pub fn filename_looks_like_curated(candidate_stem: &str, curated: &ModRecord) -> bool {
    let cand_key = normalize_stem_key(candidate_stem);
    if cand_key.is_empty() {
        return false;
    }
    canonical_stem_keys(curated).contains(&cand_key)
}

/// Matches an imported mod strictly by exact SHA-256 digest or exact normalized canonical
/// filename (including legacy v1.0.0/v1.0.1 renames) so similarly named local mods never
/// overwrite curated catalog cards.
pub fn match_curated_mod_key<'a>(
    sha256: &str,
    filename: &str,
    curated_mods: &[&'a ModRecord],
) -> Option<&'a ModRecord> {
    // 1. Exact cryptographic SHA-256 match
    if sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        if let Some(m) = curated_mods.iter().copied().find(|c| {
            c.sha256.len() == 64
                && c.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                && c.sha256.eq_ignore_ascii_case(sha256)
        }) {
            return Some(m);
        }
    }

    // 2. Exact normalized filename stem match against canonical source_relpath (or legacy rename)
    let item_stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    curated_mods
        .iter()
        .copied()
        .find(|c| filename_looks_like_curated(item_stem, c))
}

/// Returns `true` if `stem` is a reserved Windows device filename (`CON`, `PRN`, `AUX`, `NUL`,
/// `COM1..=COM9`, `LPT1..=LPT9`).
pub fn is_windows_reserved_stem(stem: &str) -> bool {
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

/// Validates a bare filename component against path traversal, separators, drive colons,
/// control characters, trailing dots/spaces, and Windows reserved device names.
pub fn sanitize_filename_str(name: &str) -> Result<String> {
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

/// Validates the terminal filename of `path` while rejecting relative Windows prefix paths.
pub fn sanitize_filename(path: &Path) -> Result<String> {
    if !path.has_root()
        && path
            .components()
            .any(|c| matches!(c, Component::Prefix(_)))
    {
        return Err(AssetsError::Import("unsafe filename".into()));
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AssetsError::Import("invalid filename".into()))?;
    sanitize_filename_str(name)
}

/// Generates a case-insensitively unique extracted filename within `used_names`.
pub fn unique_extracted_filename(file_name: &str, used_names: &mut HashSet<String>) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use gw1_core::models::ModGuardrails;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct GoldenCuratedMod {
        id: String,
        source_relpath: String,
    }

    #[derive(Deserialize)]
    struct GoldenCase {
        filename: String,
        expected_id: Option<String>,
    }

    #[derive(Deserialize)]
    struct GoldenVectorFile {
        curated_mods: Vec<GoldenCuratedMod>,
        cases: Vec<GoldenCase>,
    }

    fn stub_mod(id: &str, source_relpath: &str, sha256: &str) -> ModRecord {
        ModRecord {
            id: id.into(),
            name: id.into(),
            version: "1.0".into(),
            tier: "core".into(),
            category: "utility".into(),
            format: "fbmod".into(),
            fbmod_version: Some(5),
            source_relpath: source_relpath.into(),
            size_bytes: 1024,
            sha256: sha256.into(),
            download_policy: "manual".into(),
            installed: false,
            update_available: false,
            local_import: false,
            opt_in_mutator: false,
            description: String::new(),
            external_url: None,
            guardrails: ModGuardrails::default(),
            touched_assets: Vec::new(),
        }
    }

    #[test]
    fn shared_golden_curated_match_vectors() {
        let raw = include_str!("../tests/golden/curated_match_vectors.json");
        let golden: GoldenVectorFile = serde_json::from_str(raw).unwrap();
        let records: Vec<ModRecord> = golden
            .curated_mods
            .iter()
            .map(|m| stub_mod(&m.id, &m.source_relpath, "pending_staging"))
            .collect();
        let refs: Vec<&ModRecord> = records.iter().collect();

        for case in &golden.cases {
            let matched_id =
                match_curated_mod_key("", &case.filename, &refs).map(|m| m.id.as_str());
            assert_eq!(
                matched_id,
                case.expected_id.as_deref(),
                "mismatch for golden filename {:?}",
                case.filename
            );
        }
    }

    #[test]
    fn sha256_match_takes_precedence_and_ignores_non_hex_placeholders() {
        let target_sha = "c".repeat(64);
        let curated = [
            stub_mod("mod-a", "mods/core/alpha.fbmod", "pending_staging"),
            stub_mod("mod-b", "mods/core/beta.fbmod", &target_sha),
        ];
        let refs: Vec<&ModRecord> = curated.iter().collect();

        // Exact SHA-256 matches mod-b even with unrelated filename.
        assert_eq!(
            match_curated_mod_key(&target_sha.to_ascii_uppercase(), "renamed.fbmod", &refs)
                .map(|m| m.id.as_str()),
            Some("mod-b")
        );
        // Placeholder "pending_staging" must never collide with itself.
        assert!(
            match_curated_mod_key("pending_staging", "completely-custom.fbmod", &refs).is_none()
        );
    }

    #[test]
    fn sanitize_filename_rejects_reserved_and_unsafe_names() {
        assert_eq!(
            sanitize_filename(Path::new("Valid_Mod-1.0.fbmod")).unwrap(),
            "Valid_Mod-1.0.fbmod"
        );
        for bad in [
            "",
            ".",
            "..",
            "CON.fbmod",
            "nul.fbmod",
            "COM1.fbmod",
            "lpt9.fbmod",
            "trailing-dot.fbmod.",
            "trailing-space.fbmod ",
            "has\nnewline.fbmod",
            "C:drive.fbmod",
            "a/b.fbmod",
            r"a\b.fbmod",
            "weird..name.fbmod",
        ] {
            assert!(
                sanitize_filename_str(bad).is_err(),
                "expected rejection for {bad:?}"
            );
        }
    }

    fn next_u64(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        x
    }

    #[test]
    fn deterministic_property_checks_for_filename_sanitization_and_normalization() {
        const ALPHABET: &[char] = &[
            'a', 'Z', '0', '9', '_', '-', '.', ' ', '/', '\\', ':', '\n', '\0', '!',
        ];
        let mut seed = 0x5EED_CAFE_1234_5678u64;
        let mut used = HashSet::new();

        for _ in 0..512 {
            let len = (next_u64(&mut seed) % 24) as usize;
            let mut s = String::with_capacity(len);
            for _ in 0..len {
                let idx = (next_u64(&mut seed) as usize) % ALPHABET.len();
                s.push(ALPHABET[idx]);
            }

            // normalize_stem_key is idempotent and strictly lowercase ASCII alphanumeric.
            let norm = normalize_stem_key(&s);
            assert_eq!(normalize_stem_key(&norm), norm);
            assert!(norm
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));

            // Every accepted filename must uphold all safety invariants.
            if let Ok(clean) = sanitize_filename_str(&s) {
                assert!(!clean.is_empty());
                assert_ne!(clean, ".");
                assert_ne!(clean, "..");
                assert!(!clean.contains(".."));
                assert!(!clean.contains('/'));
                assert!(!clean.contains('\\'));
                assert!(!clean.contains(':'));
                assert!(!clean.ends_with('.'));
                assert!(!clean.ends_with(' '));
                assert!(!clean.chars().any(|c| c.is_control()));
                let stem = clean.split('.').next().unwrap_or(&clean);
                assert!(!is_windows_reserved_stem(stem));

                let unique = unique_extracted_filename(&clean, &mut used);
                assert!(used.contains(&unique.to_ascii_lowercase()));
            }
        }
    }
}
