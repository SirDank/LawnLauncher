// LawnLauncher — Portable GW1 Mod Manager & Launch Hub
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::models::{
    recommended_mod_load_rank, LaunchMode, LkgSnapshot, ModGuardrails, ModProfile, ModRecord,
    ProfileModEntry, OFFICIAL_PROFILE_ID, PRIVATE_PROFILE_ID,
};
use crate::paths::validate_profile_id;
use crate::{CoreError, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use uuid::Uuid;

fn utc_now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

pub fn is_builtin_profile_id(profile_id: &str) -> bool {
    matches!(profile_id, OFFICIAL_PROFILE_ID | PRIVATE_PROFILE_ID)
}

fn validate_profile_name(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput(
            "Preset name cannot be empty.".into(),
        ));
    }
    if trimmed.chars().count() > 64 {
        return Err(CoreError::InvalidInput(
            "Preset name must be 64 characters or fewer.".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn slugify_profile_name(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
        if slug.len() >= 24 {
            break;
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "preset".to_string()
    } else {
        trimmed.to_string()
    }
}

pub struct StateStore {
    conn: Connection,
}

impl StateStore {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let store = Self { conn };
        store.migrate()?;
        store.seed_default_profiles()?;
        store.migrate_legacy_profiles()?;
        Ok(store)
    }

    fn with_transaction<T, F>(&self, op: F) -> Result<T>
    where
        F: FnOnce(&Connection) -> Result<T>,
    {
        self.conn.execute_batch("BEGIN IMMEDIATE;")?;
        match op(&self.conn) {
            Ok(val) => {
                self.conn.execute_batch("COMMIT;")?;
                Ok(val)
            }
            Err(err) => {
                let _ = self.conn.execute_batch("ROLLBACK;");
                Err(err)
            }
        }
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let store = Self { conn };
        store.migrate()?;
        store.seed_default_profiles()?;
        store.migrate_legacy_profiles()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS mods (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                version TEXT NOT NULL,
                tier TEXT NOT NULL,
                category TEXT NOT NULL,
                format TEXT NOT NULL,
                fbmod_version INTEGER,
                source_relpath TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                sha256 TEXT NOT NULL,
                download_policy TEXT NOT NULL,
                installed INTEGER NOT NULL DEFAULT 0,
                update_available INTEGER NOT NULL DEFAULT 0,
                local_import INTEGER NOT NULL DEFAULT 0,
                opt_in_mutator INTEGER NOT NULL DEFAULT 0,
                description TEXT NOT NULL DEFAULT '',
                external_url TEXT,
                guardrails_json TEXT NOT NULL DEFAULT '{}',
                touched_assets_json TEXT NOT NULL DEFAULT '[]'
            );

            CREATE TABLE IF NOT EXISTS profiles (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS profile_mods (
                profile_id TEXT NOT NULL,
                mod_id TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 0,
                load_order INTEGER NOT NULL,
                PRIMARY KEY (profile_id, mod_id),
                FOREIGN KEY (profile_id) REFERENCES profiles(id) ON DELETE CASCADE,
                FOREIGN KEY (mod_id) REFERENCES mods(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS lkg_snapshots (
                id TEXT PRIMARY KEY,
                profile_id TEXT NOT NULL,
                mode TEXT NOT NULL,
                captured_at TEXT NOT NULL,
                session_duration_secs INTEGER NOT NULL,
                enabled_mod_ids_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS build_cache (
                profile_id TEXT PRIMARY KEY,
                fingerprint TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            "#,
        )?;
        // Idempotent migrations for existing portable SQLite databases
        let _ = self
            .conn
            .execute("ALTER TABLE mods ADD COLUMN external_url TEXT", []);
        let _ = self.conn.execute(
            "ALTER TABLE mods ADD COLUMN update_available INTEGER NOT NULL DEFAULT 0",
            [],
        );
        Ok(())
    }

    fn seed_default_profiles(&self) -> Result<()> {
        let defaults = [
            (
                OFFICIAL_PROFILE_ID,
                "Official",
                "Safe client-side quality-of-life and visual mods for Official EA play.",
            ),
            (
                PRIVATE_PROFILE_ID,
                "Private",
                "Shared mod preset for Offline AI, GardenGate, and Cypress play.",
            ),
        ];

        for (id, name, desc) in defaults {
            self.conn.execute(
                r#"
                INSERT INTO profiles (id, name, description)
                VALUES (?1, ?2, ?3)
                ON CONFLICT(id) DO UPDATE SET name = excluded.name, description = excluded.description
                "#,
                params![id, name, desc],
            )?;
        }
        Ok(())
    }

    /// Idempotently consolidates legacy 4-preset databases (`offline-ai`, `gardengate-coop`,
    /// `cypress-host`) into the single shared `private` preset while preserving enabled mods
    /// and Last-Known-Good snapshots.
    fn migrate_legacy_profiles(&self) -> Result<()> {
        const LEGACY_PRIVATE_IDS: [&str; 3] = ["offline-ai", "gardengate-coop", "cypress-host"];

        self.with_transaction(|conn| {
            let private_mod_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM profile_mods WHERE profile_id = ?1",
                params![PRIVATE_PROFILE_ID],
                |r| r.get(0),
            )?;

            if private_mod_count == 0 {
                for legacy_id in LEGACY_PRIVATE_IDS {
                    let legacy_count: i64 = conn.query_row(
                        "SELECT COUNT(*) FROM profile_mods WHERE profile_id = ?1",
                        params![legacy_id],
                        |r| r.get(0),
                    )?;
                    if legacy_count > 0 {
                        conn.execute(
                            r#"
                            INSERT OR IGNORE INTO profile_mods (profile_id, mod_id, enabled, load_order)
                            SELECT ?1, mod_id, enabled, load_order
                            FROM profile_mods
                            WHERE profile_id = ?2
                            "#,
                            params![PRIVATE_PROFILE_ID, legacy_id],
                        )?;
                        break;
                    }
                }
            }

            conn.execute(
                r#"
                UPDATE lkg_snapshots
                SET profile_id = ?1
                WHERE profile_id IN ('offline-ai', 'gardengate-coop', 'cypress-host')
                "#,
                params![PRIVATE_PROFILE_ID],
            )?;

            for legacy_id in LEGACY_PRIVATE_IDS {
                conn.execute(
                    "DELETE FROM build_cache WHERE profile_id = ?1",
                    params![legacy_id],
                )?;
                conn.execute(
                    "DELETE FROM profile_mods WHERE profile_id = ?1",
                    params![legacy_id],
                )?;
                conn.execute("DELETE FROM profiles WHERE id = ?1", params![legacy_id])?;
            }
            Ok(())
        })
    }

    pub fn upsert_mod(&self, record: &ModRecord) -> Result<()> {
        let guardrails_json = serde_json::to_string(&record.guardrails)?;
        let assets_json = serde_json::to_string(&record.touched_assets)?;
        self.conn.execute(
            r#"
            INSERT INTO mods (
                id, name, version, tier, category, format, fbmod_version, source_relpath,
                size_bytes, sha256, download_policy, installed, update_available, local_import,
                opt_in_mutator, description, external_url, guardrails_json, touched_assets_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                version = excluded.version,
                tier = excluded.tier,
                category = excluded.category,
                format = excluded.format,
                fbmod_version = COALESCE(excluded.fbmod_version, mods.fbmod_version),
                source_relpath = excluded.source_relpath,
                size_bytes = CASE
                    WHEN excluded.size_bytes > 0 THEN excluded.size_bytes
                    ELSE mods.size_bytes
                END,
                sha256 = CASE
                    WHEN excluded.sha256 != 'pending_staging' AND excluded.sha256 != '' THEN excluded.sha256
                    ELSE mods.sha256
                END,
                download_policy = excluded.download_policy,
                installed = excluded.installed,
                update_available = excluded.update_available,
                local_import = excluded.local_import,
                opt_in_mutator = excluded.opt_in_mutator,
                description = excluded.description,
                external_url = COALESCE(excluded.external_url, mods.external_url),
                guardrails_json = excluded.guardrails_json,
                touched_assets_json = CASE
                    WHEN excluded.touched_assets_json != '[]' THEN excluded.touched_assets_json
                    ELSE mods.touched_assets_json
                END
            "#,
            params![
                record.id,
                record.name,
                record.version,
                record.tier,
                record.category,
                record.format,
                record.fbmod_version.map(i64::from),
                record.source_relpath,
                record.size_bytes as i64,
                record.sha256,
                record.download_policy,
                i32::from(record.installed),
                i32::from(record.update_available),
                i32::from(record.local_import),
                i32::from(record.opt_in_mutator),
                record.description,
                record.external_url,
                guardrails_json,
                assets_json,
            ],
        )?;
        Ok(())
    }

    pub fn list_mods(&self) -> Result<Vec<ModRecord>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, name, version, tier, category, format, fbmod_version, source_relpath,
                   size_bytes, sha256, download_policy, installed, update_available, local_import,
                   opt_in_mutator, description, external_url, guardrails_json, touched_assets_json
            FROM mods
            ORDER BY CASE tier WHEN 'core' THEN 0 WHEN 'heavy' THEN 1 ELSE 2 END, name ASC
            "#,
        )?;

        let rows = stmt.query_map([], |row| {
            let guardrails_str: String = row.get(17)?;
            let assets_str: String = row.get(18)?;
            let guardrails: ModGuardrails =
                serde_json::from_str(&guardrails_str).unwrap_or_default();
            let touched_assets: Vec<String> = serde_json::from_str(&assets_str).unwrap_or_default();
            Ok(ModRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                version: row.get(2)?,
                tier: row.get(3)?,
                category: row.get(4)?,
                format: row.get(5)?,
                fbmod_version: row.get::<_, Option<i64>>(6)?.map(|v| v as u32),
                source_relpath: row.get(7)?,
                size_bytes: row.get::<_, i64>(8)? as u64,
                sha256: row.get(9)?,
                download_policy: row.get(10)?,
                installed: row.get::<_, i32>(11)? != 0,
                update_available: row.get::<_, i32>(12)? != 0,
                local_import: row.get::<_, i32>(13)? != 0,
                opt_in_mutator: row.get::<_, i32>(14)? != 0,
                description: row.get(15)?,
                external_url: row.get(16)?,
                guardrails,
                touched_assets,
            })
        })?;

        let mut mods = Vec::new();
        for row in rows {
            mods.push(row?);
        }
        Ok(mods)
    }

    pub fn get_mod(&self, mod_id: &str) -> Result<Option<ModRecord>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, name, version, tier, category, format, fbmod_version, source_relpath,
                   size_bytes, sha256, download_policy, installed, update_available, local_import,
                   opt_in_mutator, description, external_url, guardrails_json, touched_assets_json
            FROM mods
            WHERE id = ?1
            "#,
        )?;
        stmt.query_row(params![mod_id], |row| {
            let guardrails_str: String = row.get(17)?;
            let assets_str: String = row.get(18)?;
            let guardrails: ModGuardrails =
                serde_json::from_str(&guardrails_str).unwrap_or_default();
            let touched_assets: Vec<String> = serde_json::from_str(&assets_str).unwrap_or_default();
            Ok(ModRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                version: row.get(2)?,
                tier: row.get(3)?,
                category: row.get(4)?,
                format: row.get(5)?,
                fbmod_version: row.get::<_, Option<i64>>(6)?.map(|v| v as u32),
                source_relpath: row.get(7)?,
                size_bytes: row.get::<_, i64>(8)? as u64,
                sha256: row.get(9)?,
                download_policy: row.get(10)?,
                installed: row.get::<_, i32>(11)? != 0,
                update_available: row.get::<_, i32>(12)? != 0,
                local_import: row.get::<_, i32>(13)? != 0,
                opt_in_mutator: row.get::<_, i32>(14)? != 0,
                description: row.get(15)?,
                external_url: row.get(16)?,
                guardrails,
                touched_assets,
            })
        })
        .optional()
        .map_err(CoreError::from)
    }

    /// Uninstalls a curated mod (keeping its catalog row with `installed = false` and disabling it
    /// across all profiles) or deletes a local import row outright (cascading `profile_mods`).
    /// Invalidates cached Frosty build fingerprints for affected profiles.
    /// Returns `(record, deleted_row)`.
    pub fn uninstall_or_delete_mod(&self, mod_id: &str) -> Result<Option<(ModRecord, bool)>> {
        let Some(mut record) = self.get_mod(mod_id)? else {
            return Ok(None);
        };
        let deleted_row = self.with_transaction(|conn| {
            conn.execute(
                "DELETE FROM build_cache WHERE profile_id IN (SELECT profile_id FROM profile_mods WHERE mod_id = ?1)",
                params![mod_id],
            )?;
            if record.local_import {
                conn.execute("DELETE FROM mods WHERE id = ?1", params![mod_id])?;
                Ok(true)
            } else {
                conn.execute(
                    "UPDATE mods SET installed = 0, update_available = 0 WHERE id = ?1",
                    params![mod_id],
                )?;
                conn.execute(
                    "UPDATE profile_mods SET enabled = 0 WHERE mod_id = ?1",
                    params![mod_id],
                )?;
                Ok(false)
            }
        })?;
        if !deleted_row {
            record.installed = false;
            record.update_available = false;
        }
        Ok(Some((record, deleted_row)))
    }

    fn generate_custom_profile_id(&self, name: &str) -> Result<String> {
        let slug = slugify_profile_name(name);
        for _ in 0..8 {
            let suffix = &Uuid::new_v4().simple().to_string()[..4];
            let candidate = format!("custom-{slug}-{suffix}");
            validate_profile_id(&candidate)?;
            let exists: Option<i32> = self
                .conn
                .query_row(
                    "SELECT 1 FROM profiles WHERE id = ?1",
                    params![&candidate],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Ok(candidate);
            }
        }
        Err(CoreError::InvalidInput(
            "Unable to allocate a unique preset ID.".into(),
        ))
    }

    pub fn create_profile(&self, name: &str, description: &str) -> Result<ModProfile> {
        let clean_name = validate_profile_name(name)?;
        let clean_desc = description.trim();
        let id = self.generate_custom_profile_id(&clean_name)?;
        self.conn.execute(
            "INSERT INTO profiles (id, name, description) VALUES (?1, ?2, ?3)",
            params![&id, &clean_name, clean_desc],
        )?;
        self.get_profile(&id)
    }

    pub fn duplicate_profile(&self, source_id: &str, new_name: &str) -> Result<ModProfile> {
        validate_profile_id(source_id)?;
        let source = self.get_profile(source_id)?;
        let clean_name = validate_profile_name(new_name)?;
        let new_id = self.generate_custom_profile_id(&clean_name)?;
        let desc = if source.description.is_empty() {
            format!("Copied from {}.", source.name)
        } else {
            source.description.clone()
        };
        self.with_transaction(|conn| {
            conn.execute(
                "INSERT INTO profiles (id, name, description) VALUES (?1, ?2, ?3)",
                params![&new_id, &clean_name, &desc],
            )?;
            conn.execute(
                r#"
                INSERT INTO profile_mods (profile_id, mod_id, enabled, load_order)
                SELECT ?1, mod_id, enabled, load_order
                FROM profile_mods
                WHERE profile_id = ?2
                "#,
                params![&new_id, source_id],
            )?;
            Ok(())
        })?;
        self.get_profile(&new_id)
    }

    pub fn rename_profile(
        &self,
        profile_id: &str,
        new_name: &str,
        description: Option<&str>,
    ) -> Result<ModProfile> {
        validate_profile_id(profile_id)?;
        if is_builtin_profile_id(profile_id) {
            return Err(CoreError::InvalidInput(
                "Built-in Official and Private presets cannot be renamed.".into(),
            ));
        }
        let clean_name = validate_profile_name(new_name)?;
        let affected = match description {
            Some(desc) => self.conn.execute(
                "UPDATE profiles SET name = ?1, description = ?2 WHERE id = ?3",
                params![&clean_name, desc.trim(), profile_id],
            )?,
            None => self.conn.execute(
                "UPDATE profiles SET name = ?1 WHERE id = ?2",
                params![&clean_name, profile_id],
            )?,
        };
        if affected == 0 {
            return Err(CoreError::NotFound(format!("profile '{profile_id}'")));
        }
        self.get_profile(profile_id)
    }

    pub fn delete_profile(&self, profile_id: &str) -> Result<()> {
        validate_profile_id(profile_id)?;
        if is_builtin_profile_id(profile_id) {
            return Err(CoreError::InvalidInput(
                "Built-in Official and Private presets cannot be deleted.".into(),
            ));
        }
        self.with_transaction(|conn| {
            conn.execute(
                "DELETE FROM build_cache WHERE profile_id = ?1",
                params![profile_id],
            )?;
            conn.execute(
                "DELETE FROM lkg_snapshots WHERE profile_id = ?1",
                params![profile_id],
            )?;
            let affected =
                conn.execute("DELETE FROM profiles WHERE id = ?1", params![profile_id])?;
            if affected == 0 {
                return Err(CoreError::NotFound(format!("profile '{profile_id}'")));
            }
            Ok(())
        })
    }

    pub fn list_profiles(&self) -> Result<Vec<ModProfile>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description FROM profiles ORDER BY CASE id WHEN 'official-safe' THEN 0 WHEN 'private' THEN 1 ELSE 2 END, name ASC",
        )?;
        let profile_rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;

        let mut profiles = Vec::new();
        for row in profile_rows {
            let (id, name, description) = row?;
            let mods = self.list_profile_mods(&id)?;
            profiles.push(ModProfile {
                id,
                name,
                description,
                mods,
            });
        }
        Ok(profiles)
    }

    pub fn get_profile(&self, profile_id: &str) -> Result<ModProfile> {
        let row: Option<(String, String, String)> = self
            .conn
            .query_row(
                "SELECT id, name, description FROM profiles WHERE id = ?1",
                params![profile_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (id, name, description) =
            row.ok_or_else(|| CoreError::NotFound(format!("profile '{profile_id}'")))?;
        let mods = self.list_profile_mods(&id)?;
        Ok(ModProfile {
            id,
            name,
            description,
            mods,
        })
    }

    pub fn list_profile_mods(&self, profile_id: &str) -> Result<Vec<ProfileModEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT mod_id, enabled, load_order FROM profile_mods WHERE profile_id = ?1 ORDER BY load_order ASC",
        )?;
        let rows = stmt.query_map(params![profile_id], |r| {
            Ok(ProfileModEntry {
                mod_id: r.get(0)?,
                enabled: r.get::<_, i32>(1)? != 0,
                load_order: r.get(2)?,
            })
        })?;
        let mut entries = Vec::new();
        for r in rows {
            entries.push(r?);
        }
        Ok(entries)
    }

    pub fn set_profile_mod_enabled(
        &self,
        profile_id: &str,
        mod_id: &str,
        enabled: bool,
    ) -> Result<()> {
        validate_profile_id(profile_id)?;
        let next_order: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(load_order), -1) + 1 FROM profile_mods WHERE profile_id = ?1",
            params![profile_id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            r#"
            INSERT INTO profile_mods (profile_id, mod_id, enabled, load_order)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled
            "#,
            params![profile_id, mod_id, i32::from(enabled), next_order],
        )?;
        Ok(())
    }

    pub fn disable_all_profile_mods(&self, profile_id: &str) -> Result<()> {
        validate_profile_id(profile_id)?;
        self.conn.execute(
            "UPDATE profile_mods SET enabled = 0 WHERE profile_id = ?1",
            params![profile_id],
        )?;
        Ok(())
    }

    pub fn set_profile_load_order(
        &self,
        profile_id: &str,
        ordered_mod_ids: &[String],
    ) -> Result<()> {
        validate_profile_id(profile_id)?;
        self.with_transaction(|conn| {
            for (idx, mod_id) in ordered_mod_ids.iter().enumerate() {
                conn.execute(
                    "UPDATE profile_mods SET load_order = ?1 WHERE profile_id = ?2 AND mod_id = ?3",
                    params![idx as i64, profile_id, mod_id],
                )?;
            }
            Ok(())
        })
    }

    /// Re-sorts a profile's mods by recommended Frosty layer priority (`enabled` mods first in
    /// compile order, followed by disabled rows).
    pub fn auto_sort_profile_mods(&self, profile_id: &str) -> Result<()> {
        validate_profile_id(profile_id)?;
        let entries = self.list_profile_mods(profile_id)?;
        if entries.is_empty() {
            return Ok(());
        }
        let all_mods: HashMap<String, ModRecord> = self
            .list_mods()?
            .into_iter()
            .map(|m| (m.id.clone(), m))
            .collect();

        let mut sorted = entries;
        sorted.sort_by(|a, b| {
            let enabled_cmp = b.enabled.cmp(&a.enabled);
            if enabled_cmp != std::cmp::Ordering::Equal {
                return enabled_cmp;
            }
            let rank_a = all_mods
                .get(&a.mod_id)
                .map(recommended_mod_load_rank)
                .unwrap_or_else(|| (6, 99, a.mod_id.clone(), a.mod_id.clone()));
            let rank_b = all_mods
                .get(&b.mod_id)
                .map(recommended_mod_load_rank)
                .unwrap_or_else(|| (6, 99, b.mod_id.clone(), b.mod_id.clone()));
            rank_a.cmp(&rank_b)
        });

        let ordered_ids: Vec<String> = sorted.into_iter().map(|e| e.mod_id).collect();
        self.set_profile_load_order(profile_id, &ordered_ids)
    }

    /// Removes non-local manifest mod rows whose IDs were dropped from `mods-manifest.json`.
    pub fn prune_removed_manifest_mods(&self, keep_ids: &[&str]) -> Result<()> {
        let keep: HashSet<&str> = keep_ids.iter().copied().collect();
        let existing = self.list_mods()?;
        self.with_transaction(|conn| {
            for m in existing {
                if !m.local_import && !keep.contains(m.id.as_str()) {
                    conn.execute("DELETE FROM mods WHERE id = ?1", params![m.id])?;
                }
            }
            Ok(())
        })
    }

    pub fn record_lkg_snapshot(
        &self,
        profile_id: &str,
        mode: LaunchMode,
        session_duration_secs: u64,
        enabled_mod_ids: &[String],
    ) -> Result<LkgSnapshot> {
        validate_profile_id(profile_id)?;
        let snapshot = LkgSnapshot {
            id: Uuid::new_v4().to_string(),
            profile_id: profile_id.to_string(),
            mode,
            captured_at: utc_now_rfc3339(),
            session_duration_secs,
            enabled_mod_ids: enabled_mod_ids.to_vec(),
        };
        let ids_json = serde_json::to_string(&snapshot.enabled_mod_ids)?;
        self.conn.execute(
            r#"
            INSERT INTO lkg_snapshots (id, profile_id, mode, captured_at, session_duration_secs, enabled_mod_ids_json)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                snapshot.id,
                snapshot.profile_id,
                snapshot.mode.as_str(),
                snapshot.captured_at,
                snapshot.session_duration_secs as i64,
                ids_json,
            ],
        )?;
        Ok(snapshot)
    }

    pub fn latest_lkg_snapshot(&self, profile_id: &str) -> Result<Option<LkgSnapshot>> {
        validate_profile_id(profile_id)?;
        let row: Option<(String, String, String, String, i64, String)> = self
            .conn
            .query_row(
                r#"
                SELECT id, profile_id, mode, captured_at, session_duration_secs, enabled_mod_ids_json
                FROM lkg_snapshots
                WHERE profile_id = ?1
                ORDER BY captured_at DESC
                LIMIT 1
                "#,
                params![profile_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?;

        let Some((id, pid, mode_str, captured_at, duration, ids_json)) = row else {
            return Ok(None);
        };
        let mode = match mode_str.as_str() {
            "official_ea" => LaunchMode::OfficialEa,
            "offline_ai" => LaunchMode::OfflineAi,
            "gardengate" => LaunchMode::Gardengate,
            "cypress" => LaunchMode::Cypress,
            _ => LaunchMode::OfflineAi,
        };
        let enabled_mod_ids: Vec<String> = serde_json::from_str(&ids_json)?;
        Ok(Some(LkgSnapshot {
            id,
            profile_id: pid,
            mode,
            captured_at,
            session_duration_secs: duration as u64,
            enabled_mod_ids,
        }))
    }

    pub fn restore_lkg_snapshot(&self, profile_id: &str) -> Result<Option<LkgSnapshot>> {
        validate_profile_id(profile_id)?;
        let Some(mut snapshot) = self.latest_lkg_snapshot(profile_id)? else {
            return Ok(None);
        };
        let restored_ids = self.with_transaction(|conn| {
            conn.execute(
                "UPDATE profile_mods SET enabled = 0 WHERE profile_id = ?1",
                params![profile_id],
            )?;
            let mut applied = Vec::new();
            for mod_id in &snapshot.enabled_mod_ids {
                let exists: Option<i32> = conn
                    .query_row(
                        "SELECT 1 FROM mods WHERE id = ?1",
                        params![mod_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                if exists.is_none() {
                    continue;
                }
                let order = applied.len() as i64;
                conn.execute(
                    r#"
                    INSERT INTO profile_mods (profile_id, mod_id, enabled, load_order)
                    VALUES (?1, ?2, 1, ?3)
                    ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = 1, load_order = excluded.load_order
                    "#,
                    params![profile_id, mod_id, order],
                )?;
                applied.push(mod_id.clone());
            }
            Ok(applied)
        })?;
        snapshot.enabled_mod_ids = restored_ids;
        Ok(Some(snapshot))
    }

    pub fn get_build_fingerprint(&self, profile_id: &str) -> Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT fingerprint FROM build_cache WHERE profile_id = ?1",
                params![profile_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(CoreError::from)
    }

    pub fn set_build_fingerprint(&self, profile_id: &str, fingerprint: &str) -> Result<()> {
        validate_profile_id(profile_id)?;
        self.conn.execute(
            r#"
            INSERT INTO build_cache (profile_id, fingerprint, updated_at)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(profile_id) DO UPDATE SET fingerprint = excluded.fingerprint, updated_at = excluded.updated_at
            "#,
            params![profile_id, fingerprint, utc_now_rfc3339()],
        )?;
        Ok(())
    }

    pub fn clear_build_fingerprint(&self, profile_id: &str) -> Result<()> {
        validate_profile_id(profile_id)?;
        self.conn.execute(
            "DELETE FROM build_cache WHERE profile_id = ?1",
            params![profile_id],
        )?;
        Ok(())
    }

    pub fn clear_build_fingerprints_for_mod(&self, mod_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM build_cache WHERE profile_id IN (SELECT profile_id FROM profile_mods WHERE mod_id = ?1)",
            params![mod_id],
        )?;
        Ok(())
    }

    pub fn clear_all_build_fingerprints(&self) -> Result<()> {
        self.conn.execute("DELETE FROM build_cache", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_mod(id: &str) -> ModRecord {
        ModRecord {
            id: id.into(),
            name: id.into(),
            version: "1.0".into(),
            tier: "core".into(),
            category: "qol".into(),
            format: "fbmod".into(),
            fbmod_version: Some(5),
            source_relpath: format!("mods/core/{id}.fbmod"),
            size_bytes: 43541,
            sha256: "f8d8efcc".into(),
            download_policy: "auto_on_setup".into(),
            installed: true,
            update_available: false,
            local_import: false,
            opt_in_mutator: false,
            description: "Test mod".into(),
            external_url: None,
            guardrails: ModGuardrails::default(),
            touched_assets: vec!["ui/loading.ebx".into()],
        }
    }

    #[test]
    fn persists_mods_profiles_and_lkg_rollback() {
        let store = StateStore::open_in_memory().unwrap();
        let profiles = store.list_profiles().unwrap();
        let profile_ids: Vec<&str> = profiles.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(profile_ids, vec![OFFICIAL_PROFILE_ID, PRIVATE_PROFILE_ID]);

        let mod_a = sample_mod("gw1-faster-loading");
        store.upsert_mod(&mod_a).unwrap();
        store
            .set_profile_mod_enabled(PRIVATE_PROFILE_ID, "gw1-faster-loading", true)
            .unwrap();
        store
            .record_lkg_snapshot(
                PRIVATE_PROFILE_ID,
                LaunchMode::OfflineAi,
                120,
                &["gw1-faster-loading".into()],
            )
            .unwrap();

        store
            .set_profile_mod_enabled(PRIVATE_PROFILE_ID, "gw1-faster-loading", false)
            .unwrap();
        let restored = store
            .restore_lkg_snapshot(PRIVATE_PROFILE_ID)
            .unwrap()
            .unwrap();
        assert_eq!(restored.enabled_mod_ids, vec!["gw1-faster-loading"]);
        let profile = store.get_profile(PRIVATE_PROFILE_ID).unwrap();
        assert!(profile.mods[0].enabled);
    }

    #[test]
    fn migrates_legacy_private_profiles_into_shared_private_preset() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("legacy.db");
        {
            let store = StateStore::open(&db_path).unwrap();
            store.upsert_mod(&sample_mod("gw1-faster-loading")).unwrap();
            store.upsert_mod(&sample_mod("gw1-privateplay-ai")).unwrap();
            // Simulate a pre-consolidation 4-preset database
            store
                .conn
                .execute(
                    "DELETE FROM profile_mods WHERE profile_id = ?1",
                    params![PRIVATE_PROFILE_ID],
                )
                .unwrap();
            for legacy_id in ["offline-ai", "gardengate-coop", "cypress-host"] {
                store
                    .conn
                    .execute(
                        "INSERT INTO profiles (id, name, description) VALUES (?1, ?2, '')",
                        params![legacy_id, legacy_id],
                    )
                    .unwrap();
            }
            store
                .set_profile_mod_enabled("offline-ai", "gw1-privateplay-ai", true)
                .unwrap();
            store
                .set_profile_mod_enabled("gardengate-coop", "gw1-faster-loading", true)
                .unwrap();
            store
                .record_lkg_snapshot(
                    "offline-ai",
                    LaunchMode::OfflineAi,
                    90,
                    &["gw1-privateplay-ai".into()],
                )
                .unwrap();
            store.set_build_fingerprint("offline-ai", "old-fp").unwrap();
        }

        let reopened = StateStore::open(&db_path).unwrap();
        let profile_ids: Vec<String> = reopened
            .list_profiles()
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(
            profile_ids,
            vec![
                OFFICIAL_PROFILE_ID.to_string(),
                PRIVATE_PROFILE_ID.to_string()
            ]
        );

        let private = reopened.get_profile(PRIVATE_PROFILE_ID).unwrap();
        assert!(private
            .mods
            .iter()
            .any(|m| m.mod_id == "gw1-privateplay-ai" && m.enabled));
        let lkg = reopened
            .latest_lkg_snapshot(PRIVATE_PROFILE_ID)
            .unwrap()
            .unwrap();
        assert_eq!(lkg.enabled_mod_ids, vec!["gw1-privateplay-ai"]);
        assert!(reopened
            .get_build_fingerprint("offline-ai")
            .unwrap()
            .is_none());
    }

    #[test]
    fn restore_lkg_snapshot_skips_removed_mods_without_losing_remaining_mods() {
        let store = StateStore::open_in_memory().unwrap();
        store.upsert_mod(&sample_mod("mod-a")).unwrap();
        store.upsert_mod(&sample_mod("mod-b")).unwrap();
        store
            .record_lkg_snapshot(
                PRIVATE_PROFILE_ID,
                LaunchMode::OfflineAi,
                95,
                &["mod-a".into(), "removed-mod".into(), "mod-b".into()],
            )
            .unwrap();

        let restored = store
            .restore_lkg_snapshot(PRIVATE_PROFILE_ID)
            .unwrap()
            .unwrap();
        assert_eq!(restored.enabled_mod_ids, vec!["mod-a", "mod-b"]);

        let profile = store.get_profile(PRIVATE_PROFILE_ID).unwrap();
        let enabled: Vec<&str> = profile
            .mods
            .iter()
            .filter(|m| m.enabled)
            .map(|m| m.mod_id.as_str())
            .collect();
        assert_eq!(enabled, vec!["mod-a", "mod-b"]);
        assert!(store
            .set_profile_mod_enabled("../escape", "mod-a", true)
            .is_err());
    }

    #[test]
    fn uninstall_curated_keeps_row_and_local_deletes_row_and_invalidates_cache() {
        let store = StateStore::open_in_memory().unwrap();
        let mut curated = sample_mod("fresh-bloom");
        curated.update_available = true;
        store.upsert_mod(&curated).unwrap();
        store
            .set_profile_mod_enabled(PRIVATE_PROFILE_ID, "fresh-bloom", true)
            .unwrap();
        store
            .set_build_fingerprint(PRIVATE_PROFILE_ID, "fp-1")
            .unwrap();

        let (updated, deleted) = store
            .uninstall_or_delete_mod("fresh-bloom")
            .unwrap()
            .unwrap();
        assert!(!deleted);
        assert!(!updated.installed);
        assert!(!updated.update_available);
        assert!(store
            .get_build_fingerprint(PRIVATE_PROFILE_ID)
            .unwrap()
            .is_none());
        let priv_prof = store.get_profile(PRIVATE_PROFILE_ID).unwrap();
        assert!(priv_prof
            .mods
            .iter()
            .any(|m| m.mod_id == "fresh-bloom" && !m.enabled));

        let mut local = sample_mod("local-custom-123");
        local.local_import = true;
        store.upsert_mod(&local).unwrap();
        store
            .set_profile_mod_enabled(PRIVATE_PROFILE_ID, "local-custom-123", true)
            .unwrap();
        store
            .set_build_fingerprint(PRIVATE_PROFILE_ID, "fp-2")
            .unwrap();
        let (_, local_deleted) = store
            .uninstall_or_delete_mod("local-custom-123")
            .unwrap()
            .unwrap();
        assert!(local_deleted);
        assert!(store.get_mod("local-custom-123").unwrap().is_none());
        assert!(store
            .get_build_fingerprint(PRIVATE_PROFILE_ID)
            .unwrap()
            .is_none());
        assert!(!store
            .get_profile(PRIVATE_PROFILE_ID)
            .unwrap()
            .mods
            .iter()
            .any(|m| m.mod_id == "local-custom-123"));
    }

    #[test]
    fn supports_custom_preset_crud_and_protects_builtins() {
        let store = StateStore::open_in_memory().unwrap();
        store.upsert_mod(&sample_mod("mod-a")).unwrap();
        store
            .set_profile_mod_enabled(PRIVATE_PROFILE_ID, "mod-a", true)
            .unwrap();

        assert!(store
            .rename_profile(OFFICIAL_PROFILE_ID, "Renamed", None)
            .is_err());
        assert!(store.delete_profile(PRIVATE_PROFILE_ID).is_err());

        let created = store
            .create_profile("Night Ops", "Custom night preset")
            .unwrap();
        assert!(created.id.starts_with("custom-night-ops-"));
        assert_eq!(created.name, "Night Ops");

        let dup = store
            .duplicate_profile(PRIVATE_PROFILE_ID, "Lan Party!")
            .unwrap();
        assert!(dup.mods.iter().any(|m| m.mod_id == "mod-a" && m.enabled));

        let renamed = store
            .rename_profile(&dup.id, "Co-op Night", Some("Updated"))
            .unwrap();
        assert_eq!(renamed.name, "Co-op Night");
        assert_eq!(renamed.description, "Updated");

        store
            .set_build_fingerprint(&renamed.id, "fp-custom")
            .unwrap();
        store
            .record_lkg_snapshot(&renamed.id, LaunchMode::Gardengate, 90, &["mod-a".into()])
            .unwrap();
        store.delete_profile(&renamed.id).unwrap();
        assert!(store.get_profile(&renamed.id).is_err());
        assert!(store.get_build_fingerprint(&renamed.id).unwrap().is_none());
        assert!(store
            .get_latest_lkg_snapshot(&renamed.id)
            .unwrap()
            .is_none());
    }
}
