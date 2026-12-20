//! Pure extraction/parsing helpers for OpenCode serve usage, context and
//! compaction signals (ADR 0012–0013). No local estimation fallback: callers
//! degrade invalid/missing provider data to `unknown{reason}`.

use relay_protocol::{RunCompactionTrigger, RunContextUnknownReason};
use serde_json::Value as JsonValue;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::opencode_serve::ServeMessage;

static CONTEXT_ESTIMATES_EMITTED: AtomicU64 = AtomicU64::new(0);
static CONTEXT_UNKNOWN_COUNTS: [AtomicU64; 6] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];
static CONTEXT_DROPPED_INVALID: AtomicU64 = AtomicU64::new(0);

fn reason_index(reason: RunContextUnknownReason) -> usize {
    match reason {
        RunContextUnknownReason::Unsupported => 0,
        RunContextUnknownReason::ExtractionFailed => 1,
        RunContextUnknownReason::ModelChanged => 2,
        RunContextUnknownReason::AfterCompaction => 3,
        RunContextUnknownReason::AfterClear => 4,
        RunContextUnknownReason::NewRun => 5,
    }
}

/// Aggregate-only logging: never logs provider usage snippets/transcript/tokens.
pub fn record_estimate_emitted() {
    let count = CONTEXT_ESTIMATES_EMITTED.fetch_add(1, Ordering::Relaxed) + 1;
    tracing::debug!(
        context_estimates_emitted_total = count,
        "context estimate emitted"
    );
}

pub fn record_unknown_emitted(reason: RunContextUnknownReason) {
    let idx = reason_index(reason);
    let count = CONTEXT_UNKNOWN_COUNTS[idx].fetch_add(1, Ordering::Relaxed) + 1;
    tracing::debug!(
        reason = reason.as_str(),
        context_unknown_reason_count = count,
        "context unknown state emitted"
    );
}

pub fn record_invalid_provider_payload() {
    let count = CONTEXT_DROPPED_INVALID.fetch_add(1, Ordering::Relaxed) + 1;
    tracing::debug!(
        context_invalid_payload_total = count,
        "provider context payload invalid; degraded to extraction_failed"
    );
}

pub fn unknown_raw(
    reason: RunContextUnknownReason,
    captured_at: &str,
    model: Option<&str>,
) -> JsonValue {
    let mut raw = json!({
        "state": "unknown",
        "reason": reason.as_str(),
        "captured_at": captured_at,
    });
    if let Some(model) = model.filter(|s| !s.is_empty())
        && let Some(obj) = raw.as_object_mut()
    {
        obj.insert("model".to_string(), JsonValue::String(model.to_string()));
    }
    raw
}

/// Latest primary-thread assistant context estimate.
#[derive(Debug, Clone, PartialEq)]
pub struct LatestContext {
    pub used_tokens: u64,
    pub window_tokens: Option<u64>,
    pub model: Option<String>,
}

impl LatestContext {
    pub fn to_raw(&self, captured_at: &str) -> JsonValue {
        let mut raw = json!({
            "state": "estimate",
            "captured_at": captured_at,
            "used_tokens": self.used_tokens,
        });
        if let Some(obj) = raw.as_object_mut() {
            if let Some(window) = self.window_tokens {
                obj.insert("window_tokens".to_string(), JsonValue::from(window));
            }
            if let Some(model) = self.model.as_deref().filter(|s| !s.is_empty()) {
                obj.insert("model".to_string(), JsonValue::String(model.to_string()));
            }
        }
        raw
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LatestExtraction {
    NoAssistant,
    Extracted(LatestContext),
    Invalid,
}

pub fn is_primary_assistant_info(info: &JsonValue) -> bool {
    if info.get("role").and_then(JsonValue::as_str) != Some("assistant") {
        return false;
    }
    if info.get("summary").and_then(JsonValue::as_bool) == Some(true) {
        return false;
    }
    if info.get("isSummary").and_then(JsonValue::as_bool) == Some(true) {
        return false;
    }
    if info.get("subagent").and_then(JsonValue::as_bool) == Some(true) {
        return false;
    }
    if info.get("mode").and_then(JsonValue::as_str) == Some("subtask") {
        return false;
    }
    if info.get("agent").and_then(JsonValue::as_str) == Some("title") {
        return false;
    }
    true
}

fn u64_suffix(value: &JsonValue) -> Option<u64> {
    value.as_u64()
}

pub fn model_key_from_info(info: &JsonValue) -> Option<String> {
    if let (Some(provider), Some(model)) = (
        info.get("providerID").and_then(JsonValue::as_str),
        info.get("modelID").and_then(JsonValue::as_str),
    ) && !provider.trim().is_empty()
        && !model.trim().is_empty()
    {
        return Some(format!("{}/{}", provider.trim(), model.trim()));
    }
    if let Some(model) = info.get("model") {
        if let Some(text) = model.as_str() {
            let text = text.trim();
            if !text.is_empty() {
                return Some(text.to_string());
            }
        }
        if let Some(obj) = model.as_object() {
            if let (Some(provider), Some(model_id)) = (
                obj.get("providerID").and_then(JsonValue::as_str),
                obj.get("modelID")
                    .or_else(|| obj.get("id"))
                    .and_then(JsonValue::as_str),
            ) && !provider.trim().is_empty()
                && !model_id.trim().is_empty()
            {
                return Some(format!("{}/{}", provider.trim(), model_id.trim()));
            }
            if let Some(text) = obj.get("id").and_then(JsonValue::as_str)
                && !text.trim().is_empty()
            {
                return Some(text.trim().to_string());
            }
        }
    }
    if let Some(model) = info.get("modelID").and_then(JsonValue::as_str)
        && !model.trim().is_empty()
    {
        return Some(model.trim().to_string());
    }
    None
}

/// Model switch payloads vary by OpenCode version; accept `model` string/object
/// and `info` wrappers.
pub fn model_key_from_payload(payload: &JsonValue) -> Option<String> {
    if let Some(info) = payload.get("info")
        && let Some(key) = model_key_from_info(info)
    {
        return Some(key);
    }
    if let Some(model) = payload.get("model") {
        let wrapper = json!({ "model": model });
        if let Some(key) = model_key_from_info(&wrapper) {
            return Some(key);
        }
    }
    model_key_from_info(payload)
}

pub fn window_from_info(info: &JsonValue) -> Option<u64> {
    fn find_limit_context(v: &JsonValue) -> Option<u64> {
        let direct = v.get("limit").and_then(|l| l.get("context"));
        if let Some(n) = direct.and_then(u64_suffix).filter(|n| *n > 0) {
            return Some(n);
        }
        if let Some(n) = v
            .get("contextWindow")
            .and_then(u64_suffix)
            .filter(|n| *n > 0)
        {
            return Some(n);
        }
        None
    }
    for pointer in [
        "/model/limit/context",
        "/model/context",
        "/limit/context",
        "/providerModel/limit/context",
        "/modelInfo/limit/context",
    ] {
        if let Some(n) = info
            .pointer(pointer)
            .and_then(u64_suffix)
            .filter(|n| *n > 0)
        {
            return Some(n);
        }
    }
    for key in ["model", "providerModel", "modelInfo"] {
        if let Some(obj) = info.get(key).and_then(JsonValue::as_object)
            && let Some(n) = find_limit_context(&JsonValue::Object(obj.clone()))
        {
            return Some(n);
        }
    }
    None
}

fn token_field(tokens: &JsonValue, key: &str) -> Option<u64> {
    tokens.get(key).and_then(u64_suffix)
}

/// Extract `used_tokens = input + cache.read + cache.write` from one assistant
/// message info. Returns `Ok(None)` for non-assistant/in-progress messages
/// without a `tokens` object; malformed `tokens` is `Err`.
pub fn context_from_assistant_info(info: &JsonValue) -> Result<Option<LatestContext>, String> {
    if !is_primary_assistant_info(info) {
        return Ok(None);
    }
    let Some(tokens) = info.get("tokens") else {
        if info.get("time").and_then(|t| t.get("completed")).is_some()
            || info.get("finish").is_some()
            || info.get("error").is_some()
        {
            return Err("assistant message missing tokens".to_string());
        }
        return Ok(None);
    };
    if !tokens.is_object() {
        return Err("tokens must be an object".to_string());
    }
    let input = token_field(tokens, "input").ok_or("tokens.input missing/invalid")?;
    let (cache_read, cache_write) = if let Some(cache) = tokens.get("cache") {
        if !cache.is_object() {
            return Err("tokens.cache must be an object".to_string());
        }
        (
            token_field(cache, "read").ok_or("tokens.cache.read missing/invalid")?,
            token_field(cache, "write").ok_or("tokens.cache.write missing/invalid")?,
        )
    } else {
        (
            token_field(tokens, "cache_read")
                .or_else(|| token_field(tokens, "cacheRead"))
                .unwrap_or(0),
            token_field(tokens, "cache_write")
                .or_else(|| token_field(tokens, "cacheWrite"))
                .unwrap_or(0),
        )
    };
    let used_tokens = input
        .checked_add(cache_read)
        .and_then(|v| v.checked_add(cache_write))
        .ok_or("token sum overflow")?;
    let model = model_key_from_info(info);
    let window_tokens = window_from_info(info);
    Ok(Some(LatestContext {
        used_tokens,
        window_tokens,
        model,
    }))
}

/// Scan a message list for the latest primary-thread assistant response.
pub fn latest_context_from_messages(messages: &[ServeMessage]) -> LatestExtraction {
    for msg in messages.iter().rev() {
        if !is_primary_assistant_info(&msg.info) {
            continue;
        }
        match context_from_assistant_info(&msg.info) {
            Ok(Some(ctx)) => return LatestExtraction::Extracted(ctx),
            Ok(None) => continue,
            Err(_) => {
                record_invalid_provider_payload();
                return LatestExtraction::Invalid;
            }
        }
    }
    LatestExtraction::NoAssistant
}

/// Convert v2 `/api/session/:id/context` response shapes into `ServeMessage`s.
pub fn parse_v2_context_response(v: &JsonValue) -> Vec<ServeMessage> {
    let arr = if let Some(arr) = v.as_array() {
        arr.clone()
    } else if let Some(arr) = v
        .get("messages")
        .or_else(|| v.get("items"))
        .and_then(JsonValue::as_array)
    {
        arr.clone()
    } else {
        return Vec::new();
    };
    arr.into_iter()
        .map(|item| {
            let info = item.get("info").cloned().unwrap_or_else(|| item.clone());
            let parts = item
                .get("parts")
                .and_then(JsonValue::as_array)
                .cloned()
                .unwrap_or_default();
            ServeMessage { info, parts }
        })
        .collect()
}

pub fn compaction_trigger_from_payload(
    payload: &JsonValue,
    default: RunCompactionTrigger,
) -> RunCompactionTrigger {
    if let Some(raw) = payload
        .get("trigger")
        .or_else(|| payload.get("reason"))
        .and_then(JsonValue::as_str)
    {
        match raw.trim().to_ascii_lowercase().as_str() {
            "manual" | "user" | "command" | "provider_command" => {
                return RunCompactionTrigger::ProviderCommand;
            }
            "relay_command" => return RunCompactionTrigger::RelayCommand,
            "auto" | "automatic" => return RunCompactionTrigger::Auto,
            _ => {}
        }
    }
    default
}

pub fn compaction_fields_from_payload(
    payload: &JsonValue,
) -> (Option<u64>, Option<u64>, Option<u64>) {
    let first = |keys: &[&str]| -> Option<u64> {
        keys.iter()
            .find_map(|key| payload.get(*key).and_then(u64_suffix))
    };
    let before = first(&["tokens_before", "tokensBefore", "before_tokens", "before"]);
    let after = first(&["tokens_after", "tokensAfter", "after_tokens", "after"]);
    let turns = first(&["turns_covered", "turnsCovered", "covered_turns"]).filter(|n| *n > 0);
    (before, after, turns)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(v: JsonValue) -> ServeMessage {
        ServeMessage {
            info: v,
            parts: Vec::new(),
        }
    }

    #[test]
    fn estimate_uses_input_plus_cache_read_and_write_not_output() {
        let info = json!({
            "role": "assistant",
            "providerID": "openai",
            "modelID": "gpt-5",
            "model": { "limit": { "context": 200000 } },
            "tokens": { "input": 100, "output": 9999, "cache": { "read": 20, "write": 5 } }
        });
        let ctx = context_from_assistant_info(&info).unwrap().unwrap();
        assert_eq!(ctx.used_tokens, 125);
        assert_eq!(ctx.window_tokens, Some(200000));
        assert_eq!(ctx.model.as_deref(), Some("openai/gpt-5"));
    }

    #[test]
    fn estimate_without_window_omits_it() {
        let info = json!({
            "role": "assistant",
            "tokens": { "input": 12, "cache": { "read": 3, "write": 0 } }
        });
        let ctx = context_from_assistant_info(&info).unwrap().unwrap();
        assert_eq!(ctx.used_tokens, 15);
        assert_eq!(ctx.window_tokens, None);
        let raw = ctx.to_raw("2026-12-20T12:00:00Z");
        assert!(raw.get("window_tokens").is_none());
        assert!(raw.get("model").is_none());
        relay_protocol::validate_run_context_data(&raw).unwrap();
    }

    #[test]
    fn malformed_tokens_are_invalid_not_estimated() {
        let info = json!({
            "role": "assistant",
            "tokens": { "input": 100, "output": 1, "cache": { "read": 1 } }
        });
        assert!(context_from_assistant_info(&info).is_err());
        let missing = json!({
            "role": "assistant",
            "finish": "stop",
            "tokens": null
        });
        assert!(context_from_assistant_info(&missing).is_err());
        let bad = json!({
            "role": "assistant",
            "tokens": { "input": -1 }
        });
        assert!(context_from_assistant_info(&bad).is_err());
    }

    #[test]
    fn ignores_non_assistant_summary_and_subtask() {
        assert!(!is_primary_assistant_info(&json!({"role": "user"})));
        assert!(!is_primary_assistant_info(
            &json!({"role": "assistant", "summary": true})
        ));
        assert!(!is_primary_assistant_info(
            &json!({"role": "assistant", "subagent": true})
        ));
        assert!(is_primary_assistant_info(&json!({"role": "assistant"})));
    }

    #[test]
    fn latest_scans_from_end_and_reports_no_assistant() {
        let messages = vec![
            msg(json!({
                "role": "assistant",
                "tokens": { "input": 10, "cache": { "read": 1, "write": 1 } }
            })),
            msg(json!({
                "role": "assistant",
                "tokens": { "input": 20, "cache": { "read": 2, "write": 3 } }
            })),
            msg(json!({"role": "user"})),
        ];
        match latest_context_from_messages(&messages) {
            LatestExtraction::Extracted(ctx) => assert_eq!(ctx.used_tokens, 25),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            latest_context_from_messages(&[]),
            LatestExtraction::NoAssistant
        );
        let summary_only = vec![msg(json!({
            "role": "assistant", "summary": true,
            "tokens": { "input": 1, "cache": { "read": 0, "write": 0 } }
        }))];
        assert_eq!(
            latest_context_from_messages(&summary_only),
            LatestExtraction::NoAssistant
        );
    }

    #[test]
    fn v2_context_shapes_parse() {
        let arr = json!([
            {"role": "assistant", "tokens": {"input": 5, "cache": {"read": 1, "write": 0}}}
        ]);
        let msgs = parse_v2_context_response(&arr);
        assert_eq!(msgs.len(), 1);
        assert!(matches!(
            latest_context_from_messages(&msgs),
            LatestExtraction::Extracted(LatestContext { used_tokens: 6, .. })
        ));
        let wrapped = json!({"messages": [{"info": {"role": "user"}}]});
        assert_eq!(parse_v2_context_response(&wrapped).len(), 1);
    }

    #[test]
    fn model_switch_shapes_parse() {
        assert_eq!(
            model_key_from_payload(&json!({"providerID": "a", "modelID": "b"})).as_deref(),
            Some("a/b")
        );
        assert_eq!(
            model_key_from_payload(&json!({"model": {"providerID": "a", "modelID": "c"}}))
                .as_deref(),
            Some("a/c")
        );
        assert_eq!(
            model_key_from_payload(&json!({"model": "d/e"})).as_deref(),
            Some("d/e")
        );
        assert_eq!(
            model_key_from_payload(&json!({"info": {"providerID": "x", "modelID": "y"}}))
                .as_deref(),
            Some("x/y")
        );
    }

    #[test]
    fn compaction_payload_fields_and_trigger_mapping() {
        assert_eq!(
            compaction_trigger_from_payload(
                &json!({"reason": "manual"}),
                RunCompactionTrigger::Auto
            ),
            RunCompactionTrigger::ProviderCommand
        );
        assert_eq!(
            compaction_trigger_from_payload(
                &json!({"reason": "auto"}),
                RunCompactionTrigger::ProviderCommand
            ),
            RunCompactionTrigger::Auto
        );
        let (b, a, t) = compaction_fields_from_payload(&json!({
            "tokens_before": 100,
            "tokensAfter": 20
        }));
        assert_eq!((b, a, t), (Some(100), Some(20), None));
        let (b, a, t) = compaction_fields_from_payload(&json!({"turns_covered": 0}));
        assert_eq!((b, a, t), (None, None, None));
    }
}
