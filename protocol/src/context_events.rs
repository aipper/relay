//! Shared contract for `run.context` state snapshots and `run.compaction`
//! boundary events (ADR 0012–0013, docs/protocol.md).
//!
//! Hostd normalizes/validates before emitting; server re-validates with the
//! same helpers and never estimates or mutates host numbers.

use chrono::DateTime;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::limits::RELAY_LIMITS;
use crate::payload::truncate_utf8_prefix;

pub const RUN_CONTEXT_EVENT: &str = "run.context";
pub const RUN_COMPACTION_EVENT: &str = "run.compaction";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunContextState {
    Report,
    Estimate,
    Percentage,
    Unknown,
}

impl RunContextState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Report => "report",
            Self::Estimate => "estimate",
            Self::Percentage => "percentage",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "report" => Some(Self::Report),
            "estimate" => Some(Self::Estimate),
            "percentage" => Some(Self::Percentage),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunContextUnknownReason {
    Unsupported,
    ExtractionFailed,
    ModelChanged,
    AfterCompaction,
    AfterClear,
    NewRun,
}

impl RunContextUnknownReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported",
            Self::ExtractionFailed => "extraction_failed",
            Self::ModelChanged => "model_changed",
            Self::AfterCompaction => "after_compaction",
            Self::AfterClear => "after_clear",
            Self::NewRun => "new_run",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "unsupported" => Some(Self::Unsupported),
            "extraction_failed" => Some(Self::ExtractionFailed),
            "model_changed" => Some(Self::ModelChanged),
            "after_compaction" => Some(Self::AfterCompaction),
            "after_clear" => Some(Self::AfterClear),
            "new_run" => Some(Self::NewRun),
            _ => None,
        }
    }

    pub fn all() -> [Self; 6] {
        [
            Self::Unsupported,
            Self::ExtractionFailed,
            Self::ModelChanged,
            Self::AfterCompaction,
            Self::AfterClear,
            Self::NewRun,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunCompactionTrigger {
    Auto,
    ProviderCommand,
    RelayCommand,
}

impl RunCompactionTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::ProviderCommand => "provider_command",
            Self::RelayCommand => "relay_command",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "auto" => Some(Self::Auto),
            "provider_command" => Some(Self::ProviderCommand),
            "relay_command" => Some(Self::RelayCommand),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunContextCategory {
    pub name: String,
    pub tokens: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deferred: Option<bool>,
}

/// Typed valid `run.context.data` (construct via `validate_*`/`normalize_*`
/// before serializing over the wire).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunContextData {
    pub state: RunContextState,
    pub captured_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_compact_at_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories: Option<Vec<RunContextCategory>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories_omitted: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<RunContextUnknownReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunCompactionData {
    pub trigger: RunCompactionTrigger,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_before: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_after: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns_covered: Option<u64>,
}

fn is_non_negative_integer(value: &Value) -> bool {
    value.as_u64().is_some()
}

fn is_positive_integer(value: &Value) -> bool {
    value.as_u64().map(|v| v > 0).unwrap_or(false)
}

fn is_non_negative_finite_number(value: &Value) -> bool {
    value
        .as_number()
        .and_then(|n| n.as_f64())
        .map(|v| v.is_finite() && v >= 0.0)
        .unwrap_or(false)
}

fn check_allowed_keys(obj: &Map<String, Value>, allowed: &[&str]) -> Result<(), String> {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("forbidden field: {key}"));
        }
    }
    Ok(())
}

fn validate_captured_at(value: &Value) -> Result<(), String> {
    let Some(raw) = value.as_str() else {
        return Err("captured_at must be an RFC3339 string".to_string());
    };
    DateTime::parse_from_rfc3339(raw)
        .map(|_| ())
        .map_err(|_| "captured_at must be an RFC3339 string".to_string())
}

fn validate_model_field(obj: &Map<String, Value>) -> Result<(), String> {
    let Some(model) = obj.get("model") else {
        return Ok(());
    };
    let Some(text) = model.as_str() else {
        return Err("model must be a string".to_string());
    };
    if text.len() > RELAY_LIMITS.context_model_max_bytes {
        return Err("model exceeds context_model_max_bytes".to_string());
    }
    Ok(())
}

fn validate_categories_field(obj: &Map<String, Value>) -> Result<(), String> {
    let Some(categories) = obj.get("categories") else {
        return Ok(());
    };
    let Some(items) = categories.as_array() else {
        return Err("categories must be an array".to_string());
    };
    if items.len() > RELAY_LIMITS.context_categories_max {
        return Err("categories exceeds context_categories_max".to_string());
    }
    for item in items {
        let Some(cat) = item.as_object() else {
            return Err("category must be an object".to_string());
        };
        check_allowed_keys(cat, &["name", "tokens", "deferred"])?;
        let Some(name) = cat.get("name").and_then(Value::as_str) else {
            return Err("category.name must be a string".to_string());
        };
        if name.is_empty() {
            return Err("category.name must be non-empty".to_string());
        }
        if name.len() > RELAY_LIMITS.context_category_name_max_bytes {
            return Err("category.name exceeds context_category_name_max_bytes".to_string());
        }
        let Some(tokens) = cat.get("tokens") else {
            return Err("category.tokens is required".to_string());
        };
        if !is_non_negative_integer(tokens) {
            return Err("category.tokens must be a non-negative integer".to_string());
        }
        if let Some(deferred) = cat.get("deferred")
            && !deferred.is_boolean()
        {
            return Err("category.deferred must be a boolean".to_string());
        }
    }
    Ok(())
}

/// Strict server-side/emission validation of `run.context.data`.
pub fn validate_run_context_data(data: &Value) -> Result<(), String> {
    let Some(obj) = data.as_object() else {
        return Err("run.context data must be an object".to_string());
    };
    let Some(state_raw) = obj.get("state").and_then(Value::as_str) else {
        return Err("state is required".to_string());
    };
    let Some(state) = RunContextState::parse(state_raw) else {
        return Err("unknown context state".to_string());
    };
    let Some(captured_at) = obj.get("captured_at") else {
        return Err("captured_at is required".to_string());
    };
    validate_captured_at(captured_at)?;
    validate_model_field(obj)?;

    match state {
        RunContextState::Report => {
            check_allowed_keys(
                obj,
                &[
                    "state",
                    "captured_at",
                    "model",
                    "used_tokens",
                    "window_tokens",
                    "auto_compact_at_tokens",
                    "categories",
                    "categories_omitted",
                ],
            )?;
            let Some(used) = obj.get("used_tokens") else {
                return Err("used_tokens is required for report".to_string());
            };
            if !is_non_negative_integer(used) {
                return Err("used_tokens must be a non-negative integer".to_string());
            }
            let Some(window) = obj.get("window_tokens") else {
                return Err("window_tokens is required for report".to_string());
            };
            if !is_positive_integer(window) {
                return Err("window_tokens must be a positive integer".to_string());
            }
            if let Some(auto) = obj.get("auto_compact_at_tokens")
                && !is_non_negative_integer(auto)
            {
                return Err("auto_compact_at_tokens must be a non-negative integer".to_string());
            }
            validate_categories_field(obj)?;
            if let Some(omitted) = obj.get("categories_omitted")
                && !is_non_negative_integer(omitted)
            {
                return Err("categories_omitted must be a non-negative integer".to_string());
            }
        }
        RunContextState::Estimate => {
            check_allowed_keys(
                obj,
                &[
                    "state",
                    "captured_at",
                    "model",
                    "used_tokens",
                    "window_tokens",
                ],
            )?;
            let Some(used) = obj.get("used_tokens") else {
                return Err("used_tokens is required for estimate".to_string());
            };
            if !is_non_negative_integer(used) {
                return Err("used_tokens must be a non-negative integer".to_string());
            }
            if let Some(window) = obj.get("window_tokens")
                && !is_positive_integer(window)
            {
                return Err("window_tokens must be a positive integer".to_string());
            }
        }
        RunContextState::Percentage => {
            check_allowed_keys(obj, &["state", "captured_at", "model", "percent"])?;
            let Some(percent) = obj.get("percent") else {
                return Err("percent is required for percentage".to_string());
            };
            if !is_non_negative_finite_number(percent) {
                return Err("percent must be a non-negative finite number".to_string());
            }
        }
        RunContextState::Unknown => {
            check_allowed_keys(obj, &["state", "captured_at", "model", "reason"])?;
            let Some(reason_raw) = obj.get("reason").and_then(Value::as_str) else {
                return Err("reason is required for unknown".to_string());
            };
            if RunContextUnknownReason::parse(reason_raw).is_none() {
                return Err("unknown reason is not in closed set".to_string());
            }
        }
    }
    if serde_json::to_vec(data)
        .map(|v| v.len())
        .unwrap_or(usize::MAX)
        > RELAY_LIMITS.structured_payload_max_bytes
    {
        return Err("run.context exceeds structured payload budget".to_string());
    }
    Ok(())
}

/// Strict validation of `run.compaction.data`.
pub fn validate_run_compaction_data(data: &Value) -> Result<(), String> {
    let Some(obj) = data.as_object() else {
        return Err("run.compaction data must be an object".to_string());
    };
    check_allowed_keys(
        obj,
        &["trigger", "tokens_before", "tokens_after", "turns_covered"],
    )?;
    let Some(trigger) = obj.get("trigger").and_then(Value::as_str) else {
        return Err("trigger is required".to_string());
    };
    if RunCompactionTrigger::parse(trigger).is_none() {
        return Err("invalid compaction trigger".to_string());
    }
    for key in ["tokens_before", "tokens_after"] {
        if let Some(value) = obj.get(key)
            && !is_non_negative_integer(value)
        {
            return Err(format!("{key} must be a non-negative integer"));
        }
    }
    if let Some(turns) = obj.get("turns_covered")
        && !is_positive_integer(turns)
    {
        return Err("turns_covered must be a positive integer".to_string());
    }
    if serde_json::to_vec(data)
        .map(|v| v.len())
        .unwrap_or(usize::MAX)
        > RELAY_LIMITS.structured_payload_max_bytes
    {
        return Err("run.compaction exceeds structured payload budget".to_string());
    }
    Ok(())
}

fn valid_captured_at_or_fallback<'a>(raw: &'a Value, fallback: &'a str) -> String {
    raw.get("captured_at")
        .and_then(Value::as_str)
        .filter(|s| DateTime::parse_from_rfc3339(s).is_ok())
        .unwrap_or(fallback)
        .to_string()
}

fn unknown_context(
    captured_at: String,
    model: Option<String>,
    reason: RunContextUnknownReason,
) -> Value {
    let mut out = Map::new();
    out.insert("state".into(), Value::from("unknown"));
    out.insert("captured_at".into(), Value::from(captured_at));
    if let Some(model) = model {
        out.insert("model".into(), Value::from(model));
    }
    out.insert("reason".into(), Value::from(reason.as_str()));
    Value::Object(out)
}

fn truncate_model(raw: &Value) -> Option<String> {
    let text = raw.get("model")?.as_str()?;
    let (truncated, _) = truncate_utf8_prefix(text, RELAY_LIMITS.context_model_max_bytes);
    Some(truncated)
}

fn json_len(value: &Value) -> usize {
    serde_json::to_vec(value)
        .map(|v| v.len())
        .unwrap_or(usize::MAX)
}

/// Host-side normalization/bounding for `run.context.data`. Always returns a
/// schema-valid value; impossible/invalid input downgrades to
/// `unknown { reason: "extraction_failed" }` using `fallback_captured_at`.
pub fn normalize_run_context_data(raw: &Value, fallback_captured_at: &str) -> Value {
    let fallback = if DateTime::parse_from_rfc3339(fallback_captured_at).is_ok() {
        fallback_captured_at
    } else {
        "1970-01-01T00:00:00Z"
    };
    let captured_at = valid_captured_at_or_fallback(raw, fallback);
    let model = truncate_model(raw);

    let Some(obj) = raw.as_object() else {
        return unknown_context(
            captured_at,
            model,
            RunContextUnknownReason::ExtractionFailed,
        );
    };
    let state = obj
        .get("state")
        .and_then(Value::as_str)
        .and_then(RunContextState::parse);
    let Some(state) = state else {
        return unknown_context(
            captured_at,
            model,
            RunContextUnknownReason::ExtractionFailed,
        );
    };
    match state {
        RunContextState::Unknown => {
            let reason = obj
                .get("reason")
                .and_then(Value::as_str)
                .and_then(RunContextUnknownReason::parse);
            match reason {
                Some(reason) => {
                    let mut out = Map::new();
                    out.insert("state".into(), Value::from("unknown"));
                    out.insert("captured_at".into(), Value::from(captured_at));
                    if let Some(model) = model {
                        out.insert("model".into(), Value::from(model));
                    }
                    out.insert("reason".into(), Value::from(reason.as_str()));
                    Value::Object(out)
                }
                None => unknown_context(
                    captured_at,
                    model,
                    RunContextUnknownReason::ExtractionFailed,
                ),
            }
        }
        RunContextState::Percentage => {
            let Some(percent) = obj
                .get("percent")
                .filter(|v| is_non_negative_finite_number(v))
            else {
                return unknown_context(
                    captured_at,
                    model,
                    RunContextUnknownReason::ExtractionFailed,
                );
            };
            let mut out = Map::new();
            out.insert("state".into(), Value::from("percentage"));
            out.insert("captured_at".into(), Value::from(captured_at.clone()));
            if let Some(model) = model {
                out.insert("model".into(), Value::from(model));
            }
            out.insert("percent".into(), percent.clone());
            let value = Value::Object(out);
            if json_len(&value) > RELAY_LIMITS.structured_payload_max_bytes
                || validate_run_context_data(&value).is_err()
            {
                return unknown_context(
                    captured_at,
                    None,
                    RunContextUnknownReason::ExtractionFailed,
                );
            }
            value
        }
        RunContextState::Estimate => {
            let Some(used) = obj
                .get("used_tokens")
                .filter(|v| is_non_negative_integer(v))
            else {
                return unknown_context(
                    captured_at,
                    model,
                    RunContextUnknownReason::ExtractionFailed,
                );
            };
            let window = match obj.get("window_tokens") {
                None => None,
                Some(v) if is_positive_integer(v) => Some(v.clone()),
                Some(_) => {
                    return unknown_context(
                        captured_at,
                        model,
                        RunContextUnknownReason::ExtractionFailed,
                    );
                }
            };
            let mut out = Map::new();
            out.insert("state".into(), Value::from("estimate"));
            out.insert("captured_at".into(), Value::from(captured_at.clone()));
            if let Some(model) = model {
                out.insert("model".into(), Value::from(model));
            }
            out.insert("used_tokens".into(), used.clone());
            if let Some(window) = window {
                out.insert("window_tokens".into(), window);
            }
            let value = Value::Object(out);
            if json_len(&value) > RELAY_LIMITS.structured_payload_max_bytes
                || validate_run_context_data(&value).is_err()
            {
                return unknown_context(
                    captured_at,
                    None,
                    RunContextUnknownReason::ExtractionFailed,
                );
            }
            value
        }
        RunContextState::Report => {
            let Some(used) = obj
                .get("used_tokens")
                .filter(|v| is_non_negative_integer(v))
            else {
                return unknown_context(
                    captured_at,
                    model,
                    RunContextUnknownReason::ExtractionFailed,
                );
            };
            let Some(window) = obj.get("window_tokens").filter(|v| is_positive_integer(v)) else {
                return unknown_context(
                    captured_at,
                    model,
                    RunContextUnknownReason::ExtractionFailed,
                );
            };
            let auto = match obj.get("auto_compact_at_tokens") {
                None => None,
                Some(v) if is_non_negative_integer(v) => Some(v.clone()),
                Some(_) => {
                    return unknown_context(
                        captured_at,
                        model,
                        RunContextUnknownReason::ExtractionFailed,
                    );
                }
            };
            let mut omitted: u64 = match obj.get("categories_omitted") {
                None => 0,
                Some(v) => match v.as_u64() {
                    Some(n) => n,
                    None => {
                        return unknown_context(
                            captured_at,
                            model,
                            RunContextUnknownReason::ExtractionFailed,
                        );
                    }
                },
            };
            let raw_categories = match obj.get("categories") {
                None => None,
                Some(Value::Array(items)) => Some(items),
                Some(_) => {
                    return unknown_context(
                        captured_at,
                        model,
                        RunContextUnknownReason::ExtractionFailed,
                    );
                }
            };
            let mut categories: Vec<Value> = Vec::new();
            if let Some(items) = raw_categories {
                let mut parsed = Vec::with_capacity(items.len());
                for item in items {
                    let Some(cat) = item.as_object() else {
                        return unknown_context(
                            captured_at,
                            model,
                            RunContextUnknownReason::ExtractionFailed,
                        );
                    };
                    if cat
                        .keys()
                        .any(|k| !matches!(k.as_str(), "name" | "tokens" | "deferred"))
                    {
                        return unknown_context(
                            captured_at,
                            model,
                            RunContextUnknownReason::ExtractionFailed,
                        );
                    }
                    let Some(name) = cat.get("name").and_then(Value::as_str) else {
                        return unknown_context(
                            captured_at,
                            model,
                            RunContextUnknownReason::ExtractionFailed,
                        );
                    };
                    if name.is_empty() {
                        return unknown_context(
                            captured_at,
                            model,
                            RunContextUnknownReason::ExtractionFailed,
                        );
                    }
                    let Some(tokens) = cat.get("tokens").filter(|v| is_non_negative_integer(v))
                    else {
                        return unknown_context(
                            captured_at,
                            model,
                            RunContextUnknownReason::ExtractionFailed,
                        );
                    };
                    let deferred = match cat.get("deferred") {
                        None => None,
                        Some(v) if v.is_boolean() => Some(v.clone()),
                        Some(_) => {
                            return unknown_context(
                                captured_at,
                                model,
                                RunContextUnknownReason::ExtractionFailed,
                            );
                        }
                    };
                    let (name, _) =
                        truncate_utf8_prefix(name, RELAY_LIMITS.context_category_name_max_bytes);
                    let mut clean = Map::new();
                    clean.insert("name".into(), Value::from(name));
                    clean.insert("tokens".into(), tokens.clone());
                    if let Some(deferred) = deferred {
                        clean.insert("deferred".into(), deferred);
                    }
                    parsed.push((item.clone(), Value::Object(clean)));
                }
                let max = RELAY_LIMITS.context_categories_max;
                if parsed.len() > max {
                    let dropped = (parsed.len() - max) as u64;
                    omitted = omitted.saturating_add(dropped);
                    parsed.truncate(max);
                }
                categories = parsed.into_iter().map(|(_, clean)| clean).collect();
            }
            let had_categories = raw_categories.is_some();
            loop {
                let mut out = Map::new();
                out.insert("state".into(), Value::from("report"));
                out.insert("captured_at".into(), Value::from(captured_at.clone()));
                if let Some(model) = model.clone() {
                    out.insert("model".into(), Value::from(model));
                }
                out.insert("used_tokens".into(), used.clone());
                out.insert("window_tokens".into(), window.clone());
                if let Some(auto) = auto.clone() {
                    out.insert("auto_compact_at_tokens".into(), auto);
                }
                if had_categories {
                    out.insert("categories".into(), Value::Array(categories.clone()));
                }
                if omitted > 0 {
                    out.insert("categories_omitted".into(), Value::from(omitted));
                }
                let value = Value::Object(out);
                if json_len(&value) <= RELAY_LIMITS.structured_payload_max_bytes {
                    if validate_run_context_data(&value).is_ok() {
                        return value;
                    }
                    break;
                }
                if categories.is_empty() {
                    break;
                }
                categories.pop();
                omitted = omitted.saturating_add(1);
            }
            unknown_context(
                captured_at,
                model,
                RunContextUnknownReason::ExtractionFailed,
            )
        }
    }
}

/// Validate + normalize a compaction payload for host emission. Missing
/// optional fields stay omitted (never filled with 0).
pub fn normalize_run_compaction_data(raw: &Value) -> Result<Value, String> {
    validate_run_compaction_data(raw)?;
    let obj = raw.as_object().ok_or("data must be an object")?;
    let mut out = Map::new();
    out.insert(
        "trigger".into(),
        obj.get("trigger").cloned().ok_or("trigger is required")?,
    );
    for key in ["tokens_before", "tokens_after", "turns_covered"] {
        if let Some(v) = obj.get(key) {
            out.insert(key.into(), v.clone());
        }
    }
    let value = Value::Object(out);
    if json_len(&value) > RELAY_LIMITS.structured_payload_max_bytes {
        return Err("run.compaction exceeds structured payload budget".to_string());
    }
    Ok(value)
}

fn canonical_write(writer: &mut String, value: &Value) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            writer.push('{');
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    writer.push(',');
                }
                writer.push_str(&serde_json::to_string(key).unwrap_or_default());
                writer.push(':');
                canonical_write(writer, &map[*key]);
            }
            writer.push('}');
        }
        Value::Array(items) => {
            writer.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    writer.push(',');
                }
                canonical_write(writer, item);
            }
            writer.push(']');
        }
        other => writer.push_str(&serde_json::to_string(other).unwrap_or_default()),
    }
}

/// Canonical fact fingerprint for per-Run `run.context` dedupe: ignores
/// `captured_at`, treats absent/0 `categories_omitted` and omitted/false
/// category `deferred` as equal. Returns Err for schema-invalid input.
pub fn run_context_fingerprint(data: &Value) -> Result<String, String> {
    validate_run_context_data(data)?;
    let obj = data.as_object().ok_or("data must be an object")?;
    let mut canonical = Map::new();
    for (key, value) in obj {
        if key == "captured_at" {
            continue;
        }
        if key == "categories_omitted" && value.as_u64() == Some(0) {
            continue;
        }
        if key == "categories" {
            let Some(items) = value.as_array() else {
                continue;
            };
            let mut cats = Vec::with_capacity(items.len());
            for item in items {
                let mut cat = item.as_object().cloned().unwrap_or_default();
                if cat.get("deferred").and_then(Value::as_bool) == Some(false) {
                    cat.remove("deferred");
                }
                cats.push(Value::Object(cat));
            }
            canonical.insert(key.clone(), Value::Array(cats));
            continue;
        }
        canonical.insert(key.clone(), value.clone());
    }
    let mut encoded = String::new();
    canonical_write(&mut encoded, &Value::Object(canonical));
    let digest = Sha256::digest(encoded.as_bytes());
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TS: &str = "2026-12-20T12:00:00Z";

    fn report() -> Value {
        json!({
            "state": "report",
            "captured_at": TS,
            "model": "openai/gpt-5",
            "used_tokens": 1200,
            "window_tokens": 128000,
            "auto_compact_at_tokens": 100000,
            "categories": [
                {"name": "system", "tokens": 300},
                {"name": "tools", "tokens": 900, "deferred": false}
            ]
        })
    }

    #[test]
    fn accepts_all_four_states_and_unknown_reasons() {
        assert!(validate_run_context_data(&report()).is_ok());
        assert!(
            validate_run_context_data(&json!({
                "state": "estimate", "captured_at": TS, "used_tokens": 12
            }))
            .is_ok()
        );
        assert!(
            validate_run_context_data(&json!({
                "state": "estimate", "captured_at": TS, "used_tokens": 12, "window_tokens": 100
            }))
            .is_ok()
        );
        assert!(
            validate_run_context_data(&json!({
                "state": "percentage", "captured_at": TS, "percent": 128
            }))
            .is_ok()
        );
        for reason in RunContextUnknownReason::all() {
            assert!(
                validate_run_context_data(&json!({
                    "state": "unknown", "captured_at": TS, "reason": reason.as_str()
                }))
                .is_ok()
            );
        }
    }

    #[test]
    fn rejects_missing_forbidden_and_bad_values() {
        assert!(
            validate_run_context_data(&json!({
                "state": "report", "captured_at": TS, "used_tokens": 1
            }))
            .is_err()
        );
        assert!(
            validate_run_context_data(&json!({
                "state": "report", "captured_at": TS, "used_tokens": 1, "window_tokens": 0
            }))
            .is_err()
        );
        assert!(validate_run_context_data(&json!({
            "state": "report", "captured_at": TS, "used_tokens": 1, "window_tokens": 10, "percent": 5
        })).is_err());
        assert!(
            validate_run_context_data(&json!({
                "state": "estimate", "captured_at": TS, "used_tokens": -1
            }))
            .is_err()
        );
        assert!(
            validate_run_context_data(&json!({
                "state": "percentage", "captured_at": TS, "percent": -1
            }))
            .is_err()
        );
        assert!(
            validate_run_context_data(&json!({
                "state": "percentage", "captured_at": TS, "percent": 5, "used_tokens": 1
            }))
            .is_err()
        );
        assert!(
            validate_run_context_data(&json!({
                "state": "unknown", "captured_at": TS, "reason": "new_run", "used_tokens": 1
            }))
            .is_err()
        );
        assert!(
            validate_run_context_data(&json!({
                "state": "unknown", "captured_at": TS, "reason": "bogus"
            }))
            .is_err()
        );
        assert!(validate_run_context_data(&json!({
            "state": "report", "captured_at": "not-a-date", "used_tokens": 1, "window_tokens": 10
        })).is_err());
    }

    #[test]
    fn limits_model_name_and_categories_with_tail_omitted() {
        let long_model = "é".repeat(200); // 400 bytes
        let long_name = "名".repeat(40); // 120 bytes
        let mut cats = Vec::new();
        for i in 0..70 {
            cats.push(json!({"name": format!("{long_name}-{i}"), "tokens": i}));
        }
        let raw = json!({
            "state": "report", "captured_at": TS, "model": long_model,
            "used_tokens": 1, "window_tokens": 10, "categories": cats
        });
        let out = normalize_run_context_data(&raw, TS);
        validate_run_context_data(&out).unwrap();
        assert_eq!(out["model"].as_str().unwrap().len(), 256);
        let out_cats = out["categories"].as_array().unwrap();
        assert_eq!(out_cats.len(), 64);
        assert!(out_cats[0]["name"].as_str().unwrap().len() <= 80);
        assert_eq!(out["categories_omitted"], 6);
    }

    #[test]
    fn report_payload_budget_tail_drops_and_downgrades() {
        // 64 categories each near 80 bytes name: force 8 KiB trim.
        let cats: Vec<Value> = (0..64)
            .map(|i| {
                json!({
                    "name": format!("{:0>75}-{i:0>2}", ""),
                    "tokens": 9_007_199_254_740_991u64 - i as u64,
                    "deferred": true
                })
            })
            .collect();
        let raw = json!({
            "state": "report", "captured_at": TS, "used_tokens": 1, "window_tokens": 10,
            "categories": cats
        });
        let out = normalize_run_context_data(&raw, TS);
        validate_run_context_data(&out).unwrap();
        assert!(serde_json::to_vec(&out).unwrap().len() <= 8192);
        assert_eq!(out["state"], "report");
        let omitted = out["categories_omitted"].as_u64().unwrap_or(0);
        let kept = out["categories"].as_array().unwrap().len() as u64;
        assert_eq!(kept + omitted, 64);
        assert!(omitted > 0);
    }

    #[test]
    fn invalid_raw_downgrades_to_unknown_extraction_failed() {
        let out = normalize_run_context_data(
            &json!({"state": "report", "captured_at": TS, "used_tokens": 1}),
            TS,
        );
        assert_eq!(out["state"], "unknown");
        assert_eq!(out["reason"], "extraction_failed");
        validate_run_context_data(&out).unwrap();
    }

    #[test]
    fn compaction_omits_missing_fields_and_rejects_bad() {
        let raw = json!({"trigger": "auto"});
        validate_run_compaction_data(&raw).unwrap();
        let norm = normalize_run_compaction_data(&raw).unwrap();
        assert!(norm.get("tokens_before").is_none());
        assert!(norm.get("tokens_after").is_none());
        assert!(norm.get("turns_covered").is_none());
        assert!(
            validate_run_compaction_data(
                &json!({"trigger": "auto", "tokens_before": 0, "turns_covered": 1})
            )
            .is_ok()
        );
        assert!(
            validate_run_compaction_data(&json!({"trigger": "auto", "turns_covered": 0})).is_err()
        );
        assert!(validate_run_compaction_data(&json!({"trigger": "bogus"})).is_err());
        assert!(
            validate_run_compaction_data(&json!({"trigger": "auto", "tokens_before": -1})).is_err()
        );
    }

    #[test]
    fn fingerprint_ignores_captured_at_omitted_zero_and_false_deferred() {
        let a = json!({
            "state": "report", "captured_at": "2026-12-20T12:00:00Z",
            "used_tokens": 1, "window_tokens": 10,
            "categories": [{"name": "a", "tokens": 1}],
            "categories_omitted": 0
        });
        let b = json!({
            "state": "report", "captured_at": "2026-12-20T12:00:05Z",
            "used_tokens": 1, "window_tokens": 10,
            "categories": [{"name": "a", "tokens": 1, "deferred": false}]
        });
        assert_eq!(
            run_context_fingerprint(&a).unwrap(),
            run_context_fingerprint(&b).unwrap()
        );
        let c = json!({
            "state": "report", "captured_at": "2026-12-20T12:00:05Z",
            "used_tokens": 2, "window_tokens": 10,
            "categories": [{"name": "a", "tokens": 1}]
        });
        assert_ne!(
            run_context_fingerprint(&a).unwrap(),
            run_context_fingerprint(&c).unwrap()
        );
    }

    #[test]
    fn typed_round_trip_serializes_optional_fields() {
        let data = RunContextData {
            state: RunContextState::Percentage,
            captured_at: TS.to_string(),
            model: None,
            used_tokens: None,
            window_tokens: None,
            auto_compact_at_tokens: None,
            categories: None,
            categories_omitted: None,
            percent: Some(128.0),
            reason: None,
        };
        let v = serde_json::to_value(&data).unwrap();
        assert!(v.get("used_tokens").is_none());
        validate_run_context_data(&v).unwrap();
        let back: RunContextData = serde_json::from_value(v).unwrap();
        assert_eq!(back.percent, Some(128.0));

        let compaction = RunCompactionData {
            trigger: RunCompactionTrigger::ProviderCommand,
            tokens_before: Some(100),
            tokens_after: None,
            turns_covered: None,
        };
        let cv = serde_json::to_value(&compaction).unwrap();
        assert!(cv.get("tokens_after").is_none());
        validate_run_compaction_data(&cv).unwrap();
    }
}
