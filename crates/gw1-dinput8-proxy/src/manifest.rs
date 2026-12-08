// LawnLauncher — Launch Manifest Contract & Validation for dinput8.dll Proxy
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// Upstream Attribution: Designed to chain-load GardenGate (nocss42/GardenGate, GPL-3.0),
// Cypress (PvZ-Cypress/Cypress, GPL-3.0), PvZ-GW-Map-Loader, and GW1-CameraTools safely.
// SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const LAUNCH_MANIFEST_FILENAME: &str = "launch_manifest.json";
pub const PROXY_STATUS_FILENAME: &str = "proxy_status.json";

#[derive(Debug, Error)]
pub enum ProxyError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("manifest json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported launch manifest schema version {0}")]
    UnsupportedSchema(u32),
    #[error("proxy chain-loading is forbidden in official_ea mode")]
    ForbiddenInOfficialMode,
    #[error("mutual exclusion violated: {0}")]
    MutualExclusionViolation(String),
    #[error("sha-256 verification failed for {path} (expected {expected}, got {actual})")]
    Sha256Mismatch {
        path: String,
        expected: String,
        actual: String,
    },
    #[error("dll path missing: {0}")]
    MissingDll(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerBackendKind {
    Gardengate,
    Cypress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadTiming {
    Immediate,
    DelayedMs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerBackendSpec {
    pub kind: ServerBackendKind,
    pub dll_path: String,
    pub expected_sha256: String,
    pub role: String,
    pub target_ip: String,
    pub port: u16,
    pub config_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanionDllSpec {
    pub id: String,
    pub dll_path: String,
    pub expected_sha256: String,
    pub load_timing: LoadTiming,
    pub delay_ms: u64,
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchManifest {
    pub schema_version: u32,
    pub session_id: String,
    pub mode: String,
    pub log_path: String,
    pub server_backend: Option<ServerBackendSpec>,
    #[serde(default)]
    pub companions: Vec<CompanionDllSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyDllFailure {
    pub id: String,
    pub dll_path: String,
    pub reason: String,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyStatusReport {
    pub session_id: String,
    pub mode: String,
    pub ok: bool,
    #[serde(default)]
    pub failures: Vec<ProxyDllFailure>,
}

/// Resolves `<AppRoot>\data\logs\proxy_status.json` next to the manifest's `log_path`.
pub fn proxy_status_path_for_log(log_path: &Path) -> PathBuf {
    log_path
        .parent()
        .map(|dir| dir.join(PROXY_STATUS_FILENAME))
        .unwrap_or_else(|| PathBuf::from(PROXY_STATUS_FILENAME))
}

/// Atomically writes `proxy_status.json` so LawnLauncher can surface non-blocking warnings
/// whenever a `required: true` DLL fails integrity verification or `LoadLibraryW`.
pub fn write_proxy_status_report(
    log_path: &Path,
    report: &ProxyStatusReport,
) -> Result<(), ProxyError> {
    let target = proxy_status_path_for_log(log_path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = target.with_extension("json.tmp");
    let encoded = serde_json::to_string_pretty(report)?;
    std::fs::write(&tmp, encoded)?;
    let _ = std::fs::rename(&tmp, &target).or_else(|_| std::fs::copy(&tmp, &target).map(|_| ()));
    let _ = std::fs::remove_file(&tmp);
    Ok(())
}

impl LaunchManifest {
    pub fn validate(&self) -> Result<(), ProxyError> {
        if self.schema_version != 1 {
            return Err(ProxyError::UnsupportedSchema(self.schema_version));
        }
        if self.mode.eq_ignore_ascii_case("official_ea") {
            return Err(ProxyError::ForbiddenInOfficialMode);
        }

        // Enforce strict GardenGate XOR Cypress mutual exclusion across backend and companions
        let mut has_gardengate = matches!(
            self.server_backend.as_ref().map(|b| b.kind),
            Some(ServerBackendKind::Gardengate)
        );
        let mut has_cypress = matches!(
            self.server_backend.as_ref().map(|b| b.kind),
            Some(ServerBackendKind::Cypress)
        );

        for companion in &self.companions {
            let lower_id = companion.id.to_ascii_lowercase();
            let lower_path = companion.dll_path.to_ascii_lowercase();
            if lower_id.contains("gardengate") || lower_path.contains("gardengate") {
                has_gardengate = true;
            }
            if lower_id.contains("cypress") || lower_path.contains("cypress") {
                has_cypress = true;
            }
        }

        if has_gardengate && has_cypress {
            return Err(ProxyError::MutualExclusionViolation(
                "GardenGate and Cypress cannot be loaded in the same GW1 session".into(),
            ));
        }

        Ok(())
    }

    pub fn verify_all_digests(&self) -> Result<(), ProxyError> {
        if let Some(ref backend) = self.server_backend {
            verify_dll_digest(Path::new(&backend.dll_path), &backend.expected_sha256)?;
        }
        for companion in &self.companions {
            let path = Path::new(&companion.dll_path);
            if !path.is_file() {
                if companion.required {
                    return Err(ProxyError::MissingDll(companion.dll_path.clone()));
                }
                continue;
            }
            verify_dll_digest(path, &companion.expected_sha256)?;
        }
        Ok(())
    }
}

pub fn verify_dll_digest(path: &Path, expected_hex: &str) -> Result<(), ProxyError> {
    if !path.is_file() {
        return Err(ProxyError::MissingDll(path.display().to_string()));
    }
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected_hex.trim()) {
        return Err(ProxyError::Sha256Mismatch {
            path: path.display().to_string(),
            expected: expected_hex.to_string(),
            actual,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rejects_gardengate_and_cypress_simultaneously() {
        let manifest = LaunchManifest {
            schema_version: 1,
            session_id: "s1".into(),
            mode: "gardengate".into(),
            log_path: "proxy.log".into(),
            server_backend: Some(ServerBackendSpec {
                kind: ServerBackendKind::Gardengate,
                dll_path: "tools/GardenGate_GW1.dll".into(),
                expected_sha256: "00".into(),
                role: "host".into(),
                target_ip: "127.0.0.1".into(),
                port: 25200,
                config_path: None,
            }),
            companions: vec![CompanionDllSpec {
                id: "cypress-gw1".into(),
                dll_path: "tools/Cypress_GW1.dll".into(),
                expected_sha256: "11".into(),
                load_timing: LoadTiming::Immediate,
                delay_ms: 0,
                required: false,
            }],
        };

        assert!(matches!(
            manifest.validate(),
            Err(ProxyError::MutualExclusionViolation(_))
        ));
    }

    #[test]
    fn rejects_official_mode_and_sha256_mismatch() {
        let dir = tempdir().unwrap();
        let fake_dll = dir.path().join("PvZ-GW-Map-Loader.dll");
        std::fs::write(&fake_dll, b"synthetic-dll-bytes").unwrap();

        let official = LaunchManifest {
            schema_version: 1,
            session_id: "s2".into(),
            mode: "official_ea".into(),
            log_path: "proxy.log".into(),
            server_backend: None,
            companions: vec![],
        };
        assert!(matches!(
            official.validate(),
            Err(ProxyError::ForbiddenInOfficialMode)
        ));

        let bad_hash = LaunchManifest {
            schema_version: 1,
            session_id: "s3".into(),
            mode: "offline_ai".into(),
            log_path: "proxy.log".into(),
            server_backend: None,
            companions: vec![CompanionDllSpec {
                id: "pvz-gw-map-loader".into(),
                dll_path: fake_dll.to_string_lossy().into_owned(),
                expected_sha256: "deadbeef".into(),
                load_timing: LoadTiming::DelayedMs,
                delay_ms: 2500,
                required: true,
            }],
        };
        assert!(matches!(
            bad_hash.verify_all_digests(),
            Err(ProxyError::Sha256Mismatch { .. })
        ));
    }
}
