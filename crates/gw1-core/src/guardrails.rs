// LawnLauncher — Portable GW1 Mod Manager & Launch Hub
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::models::{GuardrailFinding, GuardrailSeverity, LaunchMode, ModRecord};
use std::collections::{BTreeMap, BTreeSet};

/// Warn-only pre-launch guardrail evaluator.
/// Never hard-blocks launches; every finding provides suggested automatic resolution
/// alongside the user's explicit "Launch anyway" override.
pub fn evaluate_guardrails(
    mode: LaunchMode,
    enabled_mods: &[&ModRecord],
    enable_cinematic_tools: bool,
) -> Vec<GuardrailFinding> {
    let mut findings = Vec::new();
    let enabled_ids: BTreeSet<&str> = enabled_mods.iter().map(|m| m.id.as_str()).collect();

    // 1. Mode risk & MP-lock warnings
    for m in enabled_mods {
        if m.guardrails.warn_in_modes.contains(&mode) {
            let severity = if mode == LaunchMode::OfficialEa || m.opt_in_mutator {
                GuardrailSeverity::Critical
            } else {
                GuardrailSeverity::Warning
            };
            let msg = m.guardrails.warning_message.clone().unwrap_or_else(|| {
                format!(
                    "{} is flagged as risky or incompatible in {} mode.",
                    m.name,
                    mode.display_name()
                )
            });
            findings.push(GuardrailFinding {
                code: format!("mode_mismatch:{}", m.id),
                severity,
                title: format!("{} in {} mode", m.name, mode.display_name()),
                message: msg,
                affected_mod_ids: vec![m.id.clone()],
                suggested_disable_ids: vec![m.id.clone()],
            });
        } else if m.opt_in_mutator {
            findings.push(GuardrailFinding {
                code: format!("opt_in_mutator:{}", m.id),
                severity: GuardrailSeverity::Warning,
                title: format!("Opt-in mutator active: {}", m.name),
                message: m.guardrails.warning_message.clone().unwrap_or_else(|| {
                    "This mod mutates save/progression or debug state.".to_string()
                }),
                affected_mod_ids: vec![m.id.clone()],
                suggested_disable_ids: vec![m.id.clone()],
            });
        }
    }

    // 2. Declared manifest conflicts (deduplicated pairs)
    let mut seen_pairs: BTreeSet<(String, String)> = BTreeSet::new();
    for m in enabled_mods {
        for conflict_id in &m.guardrails.conflicts_with {
            if enabled_ids.contains(conflict_id.as_str()) {
                let pair = if m.id < *conflict_id {
                    (m.id.clone(), conflict_id.clone())
                } else {
                    (conflict_id.clone(), m.id.clone())
                };
                if seen_pairs.insert(pair.clone()) {
                    let other = enabled_mods.iter().find(|o| o.id == *conflict_id).copied();
                    let other_name = other
                        .map(|o| o.name.as_str())
                        .unwrap_or(conflict_id.as_str());
                    let conflict_msg = [
                        m.guardrails.warning_message.as_deref(),
                        other.and_then(|o| o.guardrails.warning_message.as_deref()),
                    ]
                    .into_iter()
                    .flatten()
                    .find(|msg| {
                        let lower = msg.to_ascii_lowercase();
                        lower.contains("conflict")
                            || lower.contains("overlap")
                            || lower.contains(&other_name.to_ascii_lowercase())
                            || lower.contains(&m.name.to_ascii_lowercase())
                    })
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        format!(
                            "{} and {} modify conflicting GW1 systems and should not be enabled together.",
                            m.name, other_name
                        )
                    });
                    findings.push(GuardrailFinding {
                        code: format!("declared_conflict:{}:{}", pair.0, pair.1),
                        severity: GuardrailSeverity::Warning,
                        title: format!("Conflict: {} vs {}", m.name, other_name),
                        message: conflict_msg,
                        affected_mod_ids: vec![pair.0.clone(), pair.1.clone()],
                        suggested_disable_ids: vec![pair.1],
                    });
                }
            }
        }
    }

    // 3. Static .fbmod EBX/Res/Chunk asset-overlap detection (deduplicated per mod)
    let mut asset_owners: BTreeMap<&str, Vec<&ModRecord>> = BTreeMap::new();
    for m in enabled_mods {
        let unique_assets: BTreeSet<&str> = m.touched_assets.iter().map(String::as_str).collect();
        for asset in unique_assets {
            asset_owners.entry(asset).or_default().push(*m);
        }
    }

    let mut overlap_pairs: BTreeMap<(String, String), usize> = BTreeMap::new();
    for owners in asset_owners.values() {
        if owners.len() < 2 {
            continue;
        }
        for i in 0..owners.len() {
            for j in (i + 1)..owners.len() {
                let a = &owners[i].id;
                let b = &owners[j].id;
                if a == b {
                    continue;
                }
                let pair = if a < b {
                    (a.clone(), b.clone())
                } else {
                    (b.clone(), a.clone())
                };
                *overlap_pairs.entry(pair).or_insert(0) += 1;
            }
        }
    }

    for ((id_a, id_b), count) in overlap_pairs {
        if seen_pairs.contains(&(id_a.clone(), id_b.clone())) {
            continue;
        }
        let name_a = enabled_mods
            .iter()
            .find(|m| m.id == id_a)
            .map(|m| m.name.as_str())
            .unwrap_or(id_a.as_str());
        let name_b = enabled_mods
            .iter()
            .find(|m| m.id == id_b)
            .map(|m| m.name.as_str())
            .unwrap_or(id_b.as_str());
        findings.push(GuardrailFinding {
            code: format!("asset_overlap:{id_a}:{id_b}"),
            severity: GuardrailSeverity::Info,
            title: format!("Asset overlap: {name_a} and {name_b}"),
            message: format!(
                "{count} Frostbite EBX/Res/Chunk asset path(s) overlap between {name_a} and {name_b}. The mod later in load order will overwrite earlier assets."
            ),
            affected_mod_ids: vec![id_a, id_b.clone()],
            suggested_disable_ids: Vec::new(),
        });
    }

    // 4. Companion DLL warning in Official EA mode
    if mode == LaunchMode::OfficialEa && enable_cinematic_tools {
        findings.push(GuardrailFinding {
            code: "official_ea_dll_hook".into(),
            severity: GuardrailSeverity::Critical,
            title: "DLL tools disabled in Official EA mode".into(),
            message: "GW1 Cinematic Tools requires the dinput8.dll proxy, which LawnLauncher unstages completely during Official EA launches.".into(),
            affected_mod_ids: Vec::new(),
            suggested_disable_ids: Vec::new(),
        });
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ModGuardrails;

    fn sample_mod(
        id: &str,
        name: &str,
        warn_official: bool,
        conflicts: &[&str],
        assets: &[&str],
    ) -> ModRecord {
        ModRecord {
            id: id.into(),
            name: name.into(),
            version: "1.0".into(),
            tier: "core".into(),
            category: "gameplay".into(),
            format: "fbmod".into(),
            fbmod_version: Some(5),
            source_relpath: format!("mods/core/{id}.fbmod"),
            size_bytes: 1024,
            sha256: "abc".into(),
            download_policy: "auto_on_setup".into(),
            installed: true,
            update_available: false,
            local_import: false,
            opt_in_mutator: false,
            description: String::new(),
            external_url: None,
            guardrails: ModGuardrails {
                warn_in_modes: if warn_official {
                    vec![LaunchMode::OfficialEa]
                } else {
                    vec![]
                },
                conflicts_with: conflicts.iter().map(|s| (*s).to_string()).collect(),
                requires_tools: vec![],
                warning_message: None,
                runtime_notes: vec![],
            },
            touched_assets: assets.iter().map(|s| (*s).to_string()).collect(),
        }
    }

    #[test]
    fn detects_official_risk_conflicts_and_info_asset_overlaps() {
        let a = sample_mod(
            "pvz-gw1-graveyard-ops",
            "PvZ GW1 - Graveyard Ops",
            true,
            &[],
            &["gameplay/ops/shared.ebx"],
        );
        let b = sample_mod(
            "custom-visual",
            "Custom Visual",
            false,
            &[],
            &["gameplay/ops/shared.ebx"],
        );
        let c = sample_mod(
            "fresh-bloom",
            "Fresh-Bloom",
            false,
            &["performance-lighting"],
            &[],
        );
        let d = sample_mod(
            "performance-lighting",
            "Performance Lighting",
            false,
            &["fresh-bloom"],
            &[],
        );

        let findings = evaluate_guardrails(LaunchMode::OfficialEa, &[&a, &b, &c, &d], false);
        assert!(findings.iter().any(|f| {
            f.code == "mode_mismatch:pvz-gw1-graveyard-ops"
                && f.severity == GuardrailSeverity::Critical
        }));
        assert!(findings
            .iter()
            .any(|f| f.code.starts_with("declared_conflict:")));
        assert!(findings.iter().any(|f| {
            f.code.starts_with("asset_overlap:") && f.severity == GuardrailSeverity::Info
        }));
    }

    #[test]
    fn unlock_all_achievements_only_warns_in_official_ea() {
        let achievements = sample_mod(
            "unlock-all-achievements",
            "Unlock All Achievements",
            true,
            &[],
            &[],
        );
        assert!(evaluate_guardrails(LaunchMode::OfflineAi, &[&achievements], false).is_empty());
        assert!(evaluate_guardrails(LaunchMode::Gardengate, &[&achievements], false).is_empty());
        assert!(evaluate_guardrails(LaunchMode::Cypress, &[&achievements], false).is_empty());

        let official = evaluate_guardrails(LaunchMode::OfficialEa, &[&achievements], false);
        assert_eq!(official.len(), 1);
        assert_eq!(official[0].severity, GuardrailSeverity::Critical);
    }

    #[test]
    fn flags_privateplay_conflicts_with_gw2_abilities_and_graveyard_ops() {
        let private_play = sample_mod(
            "gw1-privateplay-ai",
            "GW1 PrivatePlay (with AI)",
            true,
            &["gw2-abilities-in-gw1", "pvz-gw1-graveyard-ops"],
            &[],
        );
        let gw2_abilities = sample_mod(
            "gw2-abilities-in-gw1",
            "GW2 Abilities in GW1",
            true,
            &["gw1-privateplay-ai", "pvz-gw1-graveyard-ops"],
            &[],
        );
        let graveyard_ops = sample_mod(
            "pvz-gw1-graveyard-ops",
            "PvZ GW1 - Graveyard Ops",
            true,
            &["gw1-privateplay-ai", "gw2-abilities-in-gw1"],
            &[],
        );

        let clean_private = evaluate_guardrails(LaunchMode::OfflineAi, &[&private_play], false);
        assert!(clean_private.is_empty());

        let combined = evaluate_guardrails(
            LaunchMode::OfflineAi,
            &[&private_play, &gw2_abilities, &graveyard_ops],
            false,
        );
        assert_eq!(combined.len(), 3);
        assert!(combined
            .iter()
            .all(|f| f.code.starts_with("declared_conflict:")
                && f.severity == GuardrailSeverity::Warning));
    }

    #[test]
    fn ignores_duplicate_touched_assets_within_a_single_mod() {
        let dup_mod = sample_mod(
            "single-mod",
            "Single Mod",
            false,
            &[],
            &["ebx:ui/hud/main.ebx", "ebx:ui/hud/main.ebx"],
        );
        let findings = evaluate_guardrails(LaunchMode::OfflineAi, &[&dup_mod], false);
        assert!(findings.is_empty());
    }
}
