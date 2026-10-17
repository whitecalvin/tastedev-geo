//! Bounded transport validation. Trust is an operator setting, never restored state.
use axum::http::{HeaderMap, StatusCode};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoverySet {
    version: u8,
    set_id: String,
    backup_id: String,
    backup_sha256: String,
    manifest_sha256: String,
    catalog_fingerprint: String,
    database_identity: String,
    targets: Vec<String>,
}

fn hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid(text: &str) -> bool {
    let Ok(set) = serde_json::from_str::<RecoverySet>(text) else {
        return false;
    };
    set.version == 1
        && uuid::Uuid::parse_str(&set.set_id).is_ok()
        && uuid::Uuid::parse_str(&set.database_identity).is_ok()
        && !set.backup_id.is_empty()
        && set.backup_id.len() <= 128
        && set
            .backup_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && hex(&set.backup_sha256)
        && hex(&set.manifest_sha256)
        && hex(&set.catalog_fingerprint)
        && (2..=32).contains(&set.targets.len())
        && set
            .targets
            .iter()
            .all(|t| !t.is_empty() && t.len() <= 256 && !t.contains(char::is_control))
        && set.targets.windows(2).all(|p| p[0] < p[1])
}

pub(super) fn decode(headers: &HeaderMap) -> Result<String, StatusCode> {
    let Some(value) = headers.get("x-tastegeo-recovery-set") else {
        return Ok(String::new());
    };
    let text = value.to_str().map_err(|_| StatusCode::BAD_REQUEST)?;
    if text.is_empty() {
        return Ok(String::new());
    }
    if text.len() > 16_384 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let decoded = URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let raw = String::from_utf8(decoded).map_err(|_| StatusCode::BAD_REQUEST)?;
    if !valid(&raw) {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_set_rejects_unknown_fields_unsorted_targets_and_old_versions() {
        let mut set = serde_json::json!({"version":1,"setId":uuid::Uuid::new_v4().to_string(),"backupId":"backup-1","backupSha256":"a".repeat(64),"manifestSha256":"b".repeat(64),"catalogFingerprint":"c".repeat(64),"databaseIdentity":uuid::Uuid::new_v4().to_string(),"targets":["a","b"]});
        assert!(valid(&set.to_string()));
        set["version"] = 2.into();
        assert!(!valid(&set.to_string()));
        set["version"] = 1.into();
        set["targets"] = serde_json::json!(["b", "a"]);
        assert!(!valid(&set.to_string()));
        set["targets"] = serde_json::json!(["a", "b"]);
        set["trusted"] = true.into();
        assert!(!valid(&set.to_string()));
    }
    #[test]
    fn malformed_transport_never_panics() {
        for value in ["!", "e30", "YQ", &"a".repeat(16_385)] {
            let mut headers = HeaderMap::new();
            headers.insert("x-tastegeo-recovery-set", value.parse().unwrap());
            assert!(decode(&headers).is_err());
        }
    }
}
