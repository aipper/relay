//! Scalar identifier validation applied at WebSocket entry points.
//!
//! Invalid identifiers are rejected before they can reach the database or
//! logs. Rules are intentionally ASCII and bounded so URL/query/JSON/D B keys
//! stay unambiguous.

use crate::WsEnvelope;

/// `^[A-Za-z0-9_-]{1,64}$` for `host_id`, `run_id`, `input_id`, `request_id`.
pub fn is_valid_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
}

pub fn validate_identifier(kind: &str, value: &str) -> Result<(), String> {
    if is_valid_identifier(value) {
        Ok(())
    } else {
        Err(format!("invalid {kind}: must match [A-Za-z0-9_-]{{1,64}}"))
    }
}

/// Capability token pattern in `host.hello`: `^[A-Za-z0-9][A-Za-z0-9_.:-]{0,63}$`.
pub fn is_valid_capability_token(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    if !bytes[0].is_ascii_alphanumeric() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'-' | b'.' | b':'))
}

/// Validate identifier-bearing fields present in an envelope without logging
/// their raw values. Missing optional fields are valid; malformed present
/// fields are rejected with the field name only.
pub fn validate_envelope_identifiers(env: &WsEnvelope) -> Result<(), &'static str> {
    if let Some(host_id) = env.host_id.as_deref()
        && !is_valid_identifier(host_id)
    {
        return Err("host_id");
    }
    if let Some(run_id) = env.run_id.as_deref()
        && !is_valid_identifier(run_id)
    {
        return Err("run_id");
    }
    if let Some(data) = env.data.as_object() {
        for key in ["host_id", "run_id", "input_id", "request_id"] {
            if let Some(value) = data.get(key) {
                if value.is_null() {
                    continue;
                }
                let valid = value.as_str().map(is_valid_identifier).unwrap_or(false);
                if !valid {
                    return Err(match key {
                        "host_id" => "host_id",
                        "run_id" => "run_id",
                        "input_id" => "input_id",
                        _ => "request_id",
                    });
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn identifier_accepts_documented_alphabet_and_bounds() {
        assert!(is_valid_identifier("host-1"));
        assert!(is_valid_identifier("run_abc-123"));
        assert!(is_valid_identifier(&"a".repeat(64)));
        assert!(is_valid_identifier("550e8400-e29b-41d4-a716-446655440000"));
    }

    #[test]
    fn identifier_rejects_empty_oversized_and_unsafe_values() {
        assert!(!is_valid_identifier(""));
        assert!(!is_valid_identifier(&"a".repeat(65)));
        assert!(!is_valid_identifier("host id"));
        assert!(!is_valid_identifier("host/1"));
        assert!(!is_valid_identifier("host.1"));
        assert!(!is_valid_identifier("主机"));
        assert!(!is_valid_identifier("host:1"));
    }

    #[test]
    fn capability_token_requires_alnum_start_and_64_byte_cap() {
        assert!(is_valid_capability_token("rpc.host.set_default_model"));
        assert!(is_valid_capability_token("rpc:fs.read-1"));
        assert!(is_valid_capability_token(&format!("a{}", "b".repeat(63))));
        assert!(!is_valid_capability_token(""));
        assert!(!is_valid_capability_token("_leading"));
        assert!(!is_valid_capability_token(&format!("a{}", "b".repeat(64))));
        assert!(!is_valid_capability_token("has space"));
        assert!(!is_valid_capability_token("has/slash"));
    }

    #[test]
    fn envelope_identifier_validation_checks_all_four_fields() {
        let ok = WsEnvelope {
            r#type: "rpc.host.info".into(),
            ts: chrono::Utc::now(),
            host_id: Some("host-1".into()),
            run_id: Some("run-1".into()),
            seq: None,
            data: json!({"request_id":"req-1","input_id":"input-1","run_id":"run-1"}),
        };
        assert_eq!(validate_envelope_identifiers(&ok), Ok(()));

        let mut bad_host = ok.clone();
        bad_host.host_id = Some("bad/id".into());
        assert_eq!(validate_envelope_identifiers(&bad_host), Err("host_id"));

        let mut bad_run = ok.clone();
        bad_run.run_id = Some("bad id".into());
        assert_eq!(validate_envelope_identifiers(&bad_run), Err("run_id"));

        let mut bad_req = ok.clone();
        bad_req.data = json!({"request_id":"bad.request"});
        assert_eq!(validate_envelope_identifiers(&bad_req), Err("request_id"));

        let mut bad_input = ok.clone();
        bad_input.data = json!({"input_id":"bad:input"});
        assert_eq!(validate_envelope_identifiers(&bad_input), Err("input_id"));

        let mut bad_type = ok.clone();
        bad_type.data = json!({"request_id": 42});
        assert_eq!(validate_envelope_identifiers(&bad_type), Err("request_id"));
    }
}
