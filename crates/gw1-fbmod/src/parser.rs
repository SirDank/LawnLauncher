// LawnLauncher — Native Rust Frosty .fbmod (v4 & v5) Binary Header & Resource Parser
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// Format compatibility aligned with FrostyToolsuite (CadeEvs / GalaxyEham / Twig6943, GPL-3.0).
// SPDX-License-Identifier: GPL-3.0-only

use crate::{FbmodError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

/// 8-byte Frosty mod file magic: ASCII "FROSTY" followed by 0x00, 0x01.
pub const FROSTY_MAGIC: [u8; 8] = [0x46, 0x52, 0x4F, 0x53, 0x54, 0x59, 0x00, 0x01];

/// Canonical GW1 profile string stored inside verified `.fbmod` v4 & v5 files.
pub const GW1_GAME_PROFILE: &str = "PVZ.Main_Win64_Retail";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FbmodResourceType {
    Embedded = 0,
    Ebx = 1,
    Res = 2,
    Chunk = 3,
    Bundle = 4,
    Unknown = 255,
}

impl From<u8> for FbmodResourceType {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Embedded,
            1 => Self::Ebx,
            2 => Self::Res,
            3 => Self::Chunk,
            4 => Self::Bundle,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FbmodResourceEntry {
    pub resource_type: FbmodResourceType,
    pub resource_index: i32,
    pub name: String,
    pub size: i64,
    pub flags: u8,
    pub handler_hash: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FbmodMetadata {
    pub format_version: u32,
    pub data_offset: u64,
    pub data_count: u32,
    pub game_profile: String,
    pub is_gw1_profile: bool,
    pub game_version: u32,
    pub title: String,
    pub author: String,
    pub category: String,
    pub version: String,
    pub description: String,
    pub link: Option<String>,
    pub icon_resource_index: Option<i32>,
    pub icon_bytes: Option<Vec<u8>>,
    pub resources: Vec<FbmodResourceEntry>,
    pub touched_assets: Vec<String>,
    pub file_size_bytes: u64,
    pub sha256: String,
}

struct BinaryReader<R> {
    inner: R,
}

impl<R: Read + Seek> BinaryReader<R> {
    fn new(inner: R) -> Self {
        Self { inner }
    }

    fn read_exact_bytes(&mut self, buf: &mut [u8], field: &'static str) -> Result<()> {
        self.inner
            .read_exact(buf)
            .map_err(|_| FbmodError::UnexpectedEof(field))
    }

    fn read_u8(&mut self, field: &'static str) -> Result<u8> {
        let mut b = [0u8; 1];
        self.read_exact_bytes(&mut b, field)?;
        Ok(b[0])
    }

    fn read_u32_le(&mut self, field: &'static str) -> Result<u32> {
        let mut b = [0u8; 4];
        self.read_exact_bytes(&mut b, field)?;
        Ok(u32::from_le_bytes(b))
    }

    fn read_i32_le(&mut self, field: &'static str) -> Result<i32> {
        let mut b = [0u8; 4];
        self.read_exact_bytes(&mut b, field)?;
        Ok(i32::from_le_bytes(b))
    }

    fn read_u64_le(&mut self, field: &'static str) -> Result<u64> {
        let mut b = [0u8; 8];
        self.read_exact_bytes(&mut b, field)?;
        Ok(u64::from_le_bytes(b))
    }

    fn read_i64_le(&mut self, field: &'static str) -> Result<i64> {
        let mut b = [0u8; 8];
        self.read_exact_bytes(&mut b, field)?;
        Ok(i64::from_le_bytes(b))
    }

    /// Reads a 1-byte length-prefixed string (`NativeReader.ReadSizedString(ReadByte())` in
    /// FrostyToolsuite's `FrostyModReader.cs`).
    fn read_u8_sized_string(&mut self, field: &'static str) -> Result<String> {
        let len = self.read_u8(field)? as usize;
        let mut buf = vec![0u8; len];
        self.read_exact_bytes(&mut buf, field)?;
        String::from_utf8(buf).map_err(|_| FbmodError::InvalidUtf8(field))
    }

    /// Reads a NUL-terminated UTF-8/ASCII string (used by Frosty's `NativeReader.ReadNullTerminatedString`).
    fn read_null_terminated_string(&mut self, field: &'static str) -> Result<String> {
        let mut buf = Vec::new();
        loop {
            let b = self.read_u8(field)?;
            if b == 0 {
                break;
            }
            buf.push(b);
            if buf.len() > 1024 * 1024 {
                return Err(FbmodError::UnexpectedEof(field));
            }
        }
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }
}

pub fn inspect_fbmod_file(path: &Path) -> Result<FbmodMetadata> {
    let file = File::open(path)?;
    let file_size_bytes = file.metadata()?.len();

    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        hasher.update(&chunk[..n]);
    }
    let sha256 = hex::encode(hasher.finalize());

    reader.seek(SeekFrom::Start(0))?;
    parse_fbmod_stream(reader, file_size_bytes, sha256)
}

pub fn inspect_fbmod_bytes(bytes: &[u8]) -> Result<FbmodMetadata> {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let sha256 = hex::encode(hasher.finalize());
    let cursor = Cursor::new(bytes);
    parse_fbmod_stream(cursor, bytes.len() as u64, sha256)
}

fn parse_fbmod_stream<R: Read + Seek>(
    stream: R,
    file_size_bytes: u64,
    sha256: String,
) -> Result<FbmodMetadata> {
    let mut r = BinaryReader::new(stream);

    // 1. Validate magic: FROSTY\0\x01
    let mut magic = [0u8; 8];
    r.read_exact_bytes(&mut magic, "magic")?;
    if magic != FROSTY_MAGIC {
        return Err(FbmodError::InvalidMagic);
    }

    // 2. Validate format version (explicitly supports BOTH v4 and v5)
    let format_version = r.read_u32_le("format_version")?;
    if format_version != 4 && format_version != 5 {
        return Err(FbmodError::UnsupportedVersion(format_version));
    }

    let data_offset = r.read_u64_le("data_offset")?;
    let data_count = r.read_u32_le("data_count")?;
    let game_profile = r.read_u8_sized_string("game_profile")?;
    let is_gw1_profile = game_profile.eq_ignore_ascii_case(GW1_GAME_PROFILE);
    let game_version = r.read_u32_le("game_version")?;

    // 3. Mod details metadata block
    let title = r.read_null_terminated_string("title")?;
    let author = r.read_null_terminated_string("author")?;
    let category = r.read_null_terminated_string("category")?;
    let version = r.read_null_terminated_string("version")?;
    let description = r.read_null_terminated_string("description")?;
    let link = if format_version >= 5 {
        let s = r.read_null_terminated_string("link")?;
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    } else {
        None
    };

    // 4. Resource table parsing matching FrostyToolsuite's BaseModResource.Read() & subclasses:
    //    - When `resource_index == -1` (e.g. empty Icon/Screenshot Embedded slots or Bundles),
    //      sha1, size, flags, handler_hash, and user_data are ALL omitted from the stream.
    //    - Added bundles count (i32) + bundle hash array (count * i32) follow for ALL entries.
    let mut resources = Vec::new();
    let mut touched_assets = Vec::new();
    let mut seen_touched_assets = HashSet::new();
    let mut icon_resource_index = None;

    if let Ok(resource_count) = r.read_u32_le("resource_count") {
        let capped = resource_count.min(250_000);
        for entry_idx in 0..capped {
            let Ok(raw_type) = r.read_u8("resource_type") else {
                break;
            };
            let resource_type = FbmodResourceType::from(raw_type);
            let Ok(resource_index) = r.read_i32_le("resource_index") else {
                break;
            };
            let Ok(mut name) = r.read_null_terminated_string("resource_name") else {
                break;
            };

            let (size, flags, handler_hash) = if resource_index != -1 {
                let mut sha1_buf = [0u8; 20];
                if r.read_exact_bytes(&mut sha1_buf, "resource_sha1").is_err() {
                    break;
                }
                let Ok(size) = r.read_i64_le("resource_size") else {
                    break;
                };
                let Ok(flags) = r.read_u8("resource_flags") else {
                    break;
                };
                let Ok(handler_hash) = r.read_i32_le("handler_hash") else {
                    break;
                };
                // UserData NUL-terminated string is only written when resource_index != -1
                if r.read_null_terminated_string("user_data").is_err() {
                    break;
                }
                (size, flags, handler_hash)
            } else {
                (0i64, 0u8, 0i32)
            };

            // Added bundles count (v4/v5) — present even when resource_index == -1
            if let Ok(bundle_count) = r.read_u32_le("added_bundles_count") {
                if bundle_count > 65_536 {
                    break;
                }
                let skip_bytes = (bundle_count as i64) * 4;
                if r.inner.seek(SeekFrom::Current(skip_bytes)).is_err() {
                    break;
                }
            } else {
                break;
            }

            // Type-specific trailing metadata matching upstream FrostyMod subclasses
            match resource_type {
                FbmodResourceType::Res => {
                    if r.read_u32_le("res_type").is_err() || r.read_u64_le("res_rid").is_err() {
                        break;
                    }
                    let Ok(meta_len) = r.read_u32_le("res_meta_len") else {
                        break;
                    };
                    if meta_len > 16 * 1024 * 1024 {
                        break;
                    }
                    if r.inner.seek(SeekFrom::Current(meta_len as i64)).is_err() {
                        break;
                    }
                }
                FbmodResourceType::Chunk => {
                    if r.read_u32_le("range_start").is_err()
                        || r.read_u32_le("range_end").is_err()
                        || r.read_u32_le("logical_offset").is_err()
                        || r.read_u32_le("logical_size").is_err()
                        || r.read_i32_le("h32").is_err()
                        || r.read_i32_le("first_mip").is_err()
                    {
                        break;
                    }
                }
                FbmodResourceType::Bundle => {
                    // BundleResource.Read() reads a second NUL-terminated bundle name before superBundleName
                    let Ok(bundle_name) = r.read_null_terminated_string("bundle_name") else {
                        break;
                    };
                    if name.is_empty() && !bundle_name.is_empty() {
                        name = bundle_name;
                    }
                    if r.read_i32_le("super_bundle_name").is_err() {
                        break;
                    }
                }
                FbmodResourceType::Embedded => {
                    // FrostyMod.cs stores the mod icon in resources[0] (regardless of empty name)
                    if resource_index >= 0
                        && (entry_idx == 0 || name.eq_ignore_ascii_case("Icon"))
                        && icon_resource_index.is_none()
                    {
                        icon_resource_index = Some(resource_index);
                    }
                }
                _ => {}
            }

            if matches!(
                resource_type,
                FbmodResourceType::Ebx | FbmodResourceType::Res | FbmodResourceType::Chunk
            ) && !name.is_empty()
            {
                let prefix = match resource_type {
                    FbmodResourceType::Ebx => "ebx:",
                    FbmodResourceType::Res => "res:",
                    FbmodResourceType::Chunk => "chunk:",
                    _ => "",
                };
                let asset_key = format!("{prefix}{name}");
                if seen_touched_assets.insert(asset_key.clone()) {
                    touched_assets.push(asset_key);
                }
            }

            resources.push(FbmodResourceEntry {
                resource_type,
                resource_index,
                name,
                size,
                flags,
                handler_hash,
            });
        }
    }

    // 5. Extract embedded Icon payload if present within bounds
    let icon_bytes = if let Some(idx) = icon_resource_index {
        extract_embedded_payload(&mut r.inner, data_offset, data_count, idx as u32)
    } else {
        None
    };

    Ok(FbmodMetadata {
        format_version,
        data_offset,
        data_count,
        game_profile,
        is_gw1_profile,
        game_version,
        title,
        author,
        category,
        version,
        description,
        link,
        icon_resource_index,
        icon_bytes,
        resources,
        touched_assets,
        file_size_bytes,
        sha256,
    })
}

fn extract_embedded_payload<R: Read + Seek>(
    reader: &mut R,
    data_offset: u64,
    data_count: u32,
    target_index: u32,
) -> Option<Vec<u8>> {
    if target_index >= data_count {
        return None;
    }
    let table_entry_pos = data_offset.checked_add((target_index as u64).checked_mul(16)?)?;
    reader.seek(SeekFrom::Start(table_entry_pos)).ok()?;
    let mut off_buf = [0u8; 8];
    let mut size_buf = [0u8; 8];
    reader.read_exact(&mut off_buf).ok()?;
    reader.read_exact(&mut size_buf).ok()?;
    let rel_offset = u64::from_le_bytes(off_buf);
    let payload_size = u64::from_le_bytes(size_buf);
    if payload_size == 0 || payload_size > 2 * 1024 * 1024 {
        return None;
    }
    let payload_start = data_offset
        .checked_add((data_count as u64).checked_mul(16)?)?
        .checked_add(rel_offset)?;
    reader.seek(SeekFrom::Start(payload_start)).ok()?;
    let mut buf = vec![0u8; payload_size as usize];
    reader.read_exact(&mut buf).ok()?;
    Some(buf)
}

/// Helper to build synthetic `.fbmod` v4 or v5 byte buffers matching upstream FrostyModWriter
/// layout (including empty `-1` Embedded screenshot slots and data-backed EBX resources)
/// for hermetic unit/CI testing without committing copyrighted GW1 mod files.
#[allow(clippy::too_many_arguments)]
pub fn build_synthetic_fbmod(
    format_version: u32,
    game_profile: &str,
    title: &str,
    author: &str,
    category: &str,
    version: &str,
    description: &str,
    link: Option<&str>,
    ebx_assets: &[&str],
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&FROSTY_MAGIC);
    out.extend_from_slice(&format_version.to_le_bytes());
    let data_offset_pos = out.len();
    out.extend_from_slice(&0u64.to_le_bytes());
    let data_count = ebx_assets.len() as u32;
    out.extend_from_slice(&data_count.to_le_bytes());
    // 1-byte length-prefixed profile (FrostyModReader.ReadSizedString(ReadByte()))
    assert!(game_profile.len() <= u8::MAX as usize);
    out.push(game_profile.len() as u8);
    out.extend_from_slice(game_profile.as_bytes());
    out.extend_from_slice(&1u32.to_le_bytes()); // game_version

    for s in [title, author, category, version, description] {
        out.extend_from_slice(s.as_bytes());
        out.push(0);
    }
    if format_version >= 5 {
        if let Some(l) = link {
            out.extend_from_slice(l.as_bytes());
        }
        out.push(0);
    }

    // Emit 5 empty Embedded slots (Icon + 4 screenshots, resource_index == -1) exactly like
    // real Frosty Editor exports, followed by the EBX resource entries.
    let total_resources = 5u32 + ebx_assets.len() as u32;
    out.extend_from_slice(&total_resources.to_le_bytes());
    for slot_name in ["Icon", "", "", "", ""] {
        out.push(FbmodResourceType::Embedded as u8);
        out.extend_from_slice(&(-1i32).to_le_bytes());
        out.extend_from_slice(slot_name.as_bytes());
        out.push(0);
        // resource_index == -1 omits sha1/size/flags/handler_hash/user_data; only bundle count follows
        out.extend_from_slice(&0u32.to_le_bytes());
    }

    for (idx, asset) in ebx_assets.iter().enumerate() {
        out.push(FbmodResourceType::Ebx as u8);
        out.extend_from_slice(&(idx as i32).to_le_bytes());
        out.extend_from_slice(asset.as_bytes());
        out.push(0);
        out.extend_from_slice(&[0xABu8; 20]); // sha1
        out.extend_from_slice(&256i64.to_le_bytes()); // size
        out.push(0u8); // flags
        out.extend_from_slice(&0i32.to_le_bytes()); // handler_hash
        out.push(0u8); // empty user_data
        out.extend_from_slice(&0u32.to_le_bytes()); // added_bundles_count
    }

    let final_offset = out.len() as u64;
    out[data_offset_pos..data_offset_pos + 8].copy_from_slice(&final_offset.to_le_bytes());
    // Emit placeholder data table entries matching data_count
    for _ in 0..data_count {
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_fbmod_v4_and_v5_headers() {
        let v4_bytes = build_synthetic_fbmod(
            4,
            GW1_GAME_PROFILE,
            "Synthetic v4 Mod",
            "AuthorA",
            "Visuals",
            "1.0F",
            "Crisp 1080p+ HUD",
            None,
            &["ui/hud/main.ebx", "ui/menus/lobby.ebx"],
        );
        let parsed_v4 = inspect_fbmod_bytes(&v4_bytes).unwrap();
        assert_eq!(parsed_v4.format_version, 4);
        assert!(parsed_v4.is_gw1_profile);
        assert_eq!(parsed_v4.title, "Synthetic v4 Mod");
        assert!(parsed_v4.link.is_none());
        assert_eq!(parsed_v4.touched_assets.len(), 2);
        assert_eq!(parsed_v4.touched_assets[0], "ebx:ui/hud/main.ebx");
        assert_eq!(parsed_v4.touched_assets[1], "ebx:ui/menus/lobby.ebx");

        let v5_bytes = build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "Fresh-Bloom Remastered",
            "AuthorB",
            "Visuals",
            "1.0.4",
            "Native Frosty lighting overhaul",
            Some("https://example.invalid/fresh-bloom"),
            &["levels/lighting/sun.ebx"],
        );
        let parsed_v5 = inspect_fbmod_bytes(&v5_bytes).unwrap();
        assert_eq!(parsed_v5.format_version, 5);
        assert!(parsed_v5.is_gw1_profile);
        assert_eq!(parsed_v5.title, "Fresh-Bloom Remastered");
        assert_eq!(
            parsed_v5.link.as_deref(),
            Some("https://example.invalid/fresh-bloom")
        );
        assert_eq!(
            parsed_v5.touched_assets,
            vec!["ebx:levels/lighting/sun.ebx"]
        );
    }

    #[test]
    fn parses_full_frosty_resource_mix_with_icon_empty_slots_bundle_res_and_chunk() {
        let icon_png = b"\x89PNG\r\n\x1a\nFAKEICON";
        let mut out = Vec::new();
        out.extend_from_slice(&FROSTY_MAGIC);
        out.extend_from_slice(&5u32.to_le_bytes()); // v5
        let data_offset_pos = out.len();
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&3u32.to_le_bytes()); // 3 data payloads (icon, res, chunk)
        out.push(GW1_GAME_PROFILE.len() as u8);
        out.extend_from_slice(GW1_GAME_PROFILE.as_bytes());
        out.extend_from_slice(&12345u32.to_le_bytes());
        for s in ["MixMod", "Tester", "Gameplay", "2.0", "Desc", ""] {
            out.extend_from_slice(s.as_bytes());
            out.push(0);
        }

        // 5 resources: Embedded icon (idx 0, empty name!), Empty Embedded (-1), Bundle (-1), Res (idx 1), Chunk (idx 2)
        out.extend_from_slice(&5u32.to_le_bytes());

        // 0: Embedded Icon with empty name (exact FrostyMod.cs behavior: resources[0])
        out.push(FbmodResourceType::Embedded as u8);
        out.extend_from_slice(&0i32.to_le_bytes());
        out.push(0); // empty name
        out.extend_from_slice(&[1u8; 20]); // sha1
        out.extend_from_slice(&(icon_png.len() as i64).to_le_bytes());
        out.push(0u8); // flags
        out.extend_from_slice(&0i32.to_le_bytes()); // handler_hash
        out.push(0); // user_data
        out.extend_from_slice(&0u32.to_le_bytes()); // added bundles

        // 1: Empty screenshot slot (resource_index == -1)
        out.push(FbmodResourceType::Embedded as u8);
        out.extend_from_slice(&(-1i32).to_le_bytes());
        out.push(0);
        out.extend_from_slice(&0u32.to_le_bytes());

        // 2: Bundle resource (resource_index == -1, reads extra bundle name + superBundleName)
        out.push(FbmodResourceType::Bundle as u8);
        out.extend_from_slice(&(-1i32).to_le_bytes());
        out.push(0); // base name empty
        out.extend_from_slice(&0u32.to_le_bytes()); // added bundles
        out.extend_from_slice(b"win32/pvz/levels/mainstreet\0"); // BundleResource.name
        out.extend_from_slice(&42i32.to_le_bytes()); // superBundleName

        // 3: Res resource (resource_index == 1)
        out.push(FbmodResourceType::Res as u8);
        out.extend_from_slice(&1i32.to_le_bytes());
        out.extend_from_slice(b"ui/textures/hud\0");
        out.extend_from_slice(&[2u8; 20]);
        out.extend_from_slice(&512i64.to_le_bytes());
        out.push(0u8);
        out.extend_from_slice(&0i32.to_le_bytes());
        out.push(0);
        out.extend_from_slice(&1u32.to_le_bytes()); // 1 added bundle
        out.extend_from_slice(&999i32.to_le_bytes()); // bundle hash
        out.extend_from_slice(&0x1234u32.to_le_bytes()); // res_type
        out.extend_from_slice(&0x5678u64.to_le_bytes()); // res_rid
        out.extend_from_slice(&4u32.to_le_bytes()); // res_meta_len
        out.extend_from_slice(&[0u8; 4]); // res_meta

        // 4: Chunk resource (resource_index == 2)
        out.push(FbmodResourceType::Chunk as u8);
        out.extend_from_slice(&2i32.to_le_bytes());
        out.extend_from_slice(b"chunk_deadbeef\0");
        out.extend_from_slice(&[3u8; 20]);
        out.extend_from_slice(&1024i64.to_le_bytes());
        out.push(0u8);
        out.extend_from_slice(&0i32.to_le_bytes());
        out.push(0);
        out.extend_from_slice(&0u32.to_le_bytes());
        for _ in 0..6 {
            out.extend_from_slice(&0u32.to_le_bytes());
        }

        // Data table (3 * 16 bytes) + payload for icon at relative offset 0
        let data_offset = out.len() as u64;
        out[data_offset_pos..data_offset_pos + 8].copy_from_slice(&data_offset.to_le_bytes());
        // Entry 0: icon
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&(icon_png.len() as u64).to_le_bytes());
        // Entry 1 & 2: placeholders
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        // Payload bytes
        out.extend_from_slice(icon_png);

        let parsed = inspect_fbmod_bytes(&out).unwrap();
        assert_eq!(parsed.resources.len(), 5);
        assert_eq!(parsed.icon_resource_index, Some(0));
        assert_eq!(parsed.icon_bytes.as_deref(), Some(icon_png.as_slice()));
        assert_eq!(parsed.resources[2].name, "win32/pvz/levels/mainstreet");
        assert_eq!(
            parsed.touched_assets,
            vec!["res:ui/textures/hud", "chunk:chunk_deadbeef"]
        );
    }

    #[test]
    fn rejects_invalid_magic_and_unsupported_versions() {
        assert!(matches!(
            inspect_fbmod_bytes(b"NOTFROST0000"),
            Err(FbmodError::InvalidMagic)
        ));
        let mut v6 = build_synthetic_fbmod(5, GW1_GAME_PROFILE, "t", "a", "c", "1", "d", None, &[]);
        v6[8..12].copy_from_slice(&6u32.to_le_bytes());
        assert!(matches!(
            inspect_fbmod_bytes(&v6),
            Err(FbmodError::UnsupportedVersion(6))
        ));
    }

    #[test]
    fn deduplicates_repeated_touched_assets_in_order() {
        let bytes = build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "DupAssets",
            "Tester",
            "Visuals",
            "1.0",
            "Desc",
            None,
            &["ui/a.ebx", "ui/b.ebx", "ui/a.ebx"],
        );
        let parsed = inspect_fbmod_bytes(&bytes).unwrap();
        assert_eq!(parsed.touched_assets, vec!["ebx:ui/a.ebx", "ebx:ui/b.ebx"]);
    }

    #[test]
    fn handles_truncated_and_mutated_fbmod_bytes_without_panicking() {
        let valid = build_synthetic_fbmod(
            5,
            GW1_GAME_PROFILE,
            "BoundaryTest",
            "Tester",
            "Visuals",
            "1.0",
            "Desc",
            Some(""),
            &["ui/a.ebx"],
        );
        // Every strict prefix truncation must fail cleanly with Err rather than panicking.
        for cut in 0..valid.len() {
            let _ = inspect_fbmod_bytes(&valid[..cut]);
        }

        // Deterministic xorshift64 single-byte & length-field mutations never panic.
        let mut state = 0xFB0D_2026_1234_5678u64;
        for _ in 0..256 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let mut mutated = valid.clone();
            let pos = (state as usize) % mutated.len();
            mutated[pos] ^= (state >> 32) as u8;
            let _ = inspect_fbmod_bytes(&mutated);
        }
    }
}
