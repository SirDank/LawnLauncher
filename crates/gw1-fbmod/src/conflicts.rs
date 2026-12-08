// LawnLauncher — Static .fbmod EBX/Res/Chunk Asset Overlap Detector
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetOverlap {
    pub mod_a: String,
    pub mod_b: String,
    pub overlapping_assets: Vec<String>,
}

pub fn detect_asset_overlaps(mod_assets: &[(String, Vec<String>)]) -> Vec<AssetOverlap> {
    let mut index: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (mod_id, assets) in mod_assets {
        for asset in assets {
            index
                .entry(asset.as_str())
                .or_default()
                .push(mod_id.as_str());
        }
    }

    let mut pairs: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for (asset, owners) in index {
        if owners.len() < 2 {
            continue;
        }
        for i in 0..owners.len() {
            for j in (i + 1)..owners.len() {
                if owners[i] == owners[j] {
                    continue;
                }
                let key = if owners[i] < owners[j] {
                    (owners[i].to_string(), owners[j].to_string())
                } else {
                    (owners[j].to_string(), owners[i].to_string())
                };
                pairs.entry(key).or_default().push(asset.to_string());
            }
        }
    }

    pairs
        .into_iter()
        .map(|((mod_a, mod_b), mut overlapping_assets)| {
            overlapping_assets.sort();
            overlapping_assets.dedup();
            AssetOverlap {
                mod_a,
                mod_b,
                overlapping_assets,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{build_synthetic_fbmod, inspect_fbmod_bytes, GW1_GAME_PROFILE};

    #[test]
    fn detects_overlapping_ebx_assets_across_v4_and_v5_mods() {
        let m1 = inspect_fbmod_bytes(&build_synthetic_fbmod(
            4,
            GW1_GAME_PROFILE,
            "Lighting A",
            "A",
            "Visuals",
            "1.0",
            "desc",
            None,
            &["levels/env/sky.ebx", "levels/env/fog.ebx"],
        ))
        .unwrap();
        let m2 = inspect_fbmod_bytes(&build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "Lighting B",
            "B",
            "Visuals",
            "1.0",
            "desc",
            Some(""),
            &["levels/env/sky.ebx"],
        ))
        .unwrap();

        let overlaps = detect_asset_overlaps(&[
            ("mod-a".into(), m1.touched_assets),
            ("mod-b".into(), m2.touched_assets),
        ]);
        assert_eq!(overlaps.len(), 1);
        assert_eq!(
            overlaps[0].overlapping_assets,
            vec!["ebx:levels/env/sky.ebx"]
        );
    }
}
