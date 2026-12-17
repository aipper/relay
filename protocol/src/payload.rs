//! Idempotent payload budgets.
//!
//! `run.output` gets a 64 KiB text budget; every other structured event gets
//! an 8 KiB serialized JSON budget while never shortening strings that were
//! originally at most 1 KiB (ids, paths). Removed byte counts accumulate in
//! `data.truncated_bytes`.

use crate::limits::RELAY_LIMITS;
use serde_json::{Map, Value};

#[derive(Debug, Clone)]
enum PathSeg {
    Key(String),
    Index(usize),
}

/// Truncate a UTF-8 string to a prefix of at most `max_bytes`, returning
/// `(new_string, removed_bytes)` without splitting a multibyte character.
pub fn truncate_utf8_prefix(value: &str, max_bytes: usize) -> (String, usize) {
    if value.len() <= max_bytes {
        return (value.to_string(), 0);
    }
    let mut end = max_bytes.min(value.len());
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    let removed = value.len() - end;
    (value[..end].to_string(), removed)
}

/// Apply the budget for one envelope payload. Returns bytes newly removed by
/// this call (0 when unchanged). Re-applying to an already bounded payload is
/// byte-for-byte idempotent and preserves the existing `truncated_bytes`.
pub fn bound_envelope_payload(data: &mut Value, event_type: &str) -> u64 {
    if event_type == "run.output" {
        bound_run_output(data)
    } else {
        bound_structured_data(data)
    }
}

fn bound_run_output(data: &mut Value) -> u64 {
    let Some(obj) = data.as_object_mut() else {
        return 0;
    };
    let existing = obj
        .get("truncated_bytes")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let Some(Value::String(text)) = obj.get_mut("text") else {
        return 0;
    };
    if text.len() <= RELAY_LIMITS.run_output_max_bytes {
        return 0;
    }
    let (next, removed) = truncate_utf8_prefix(text, RELAY_LIMITS.run_output_max_bytes);
    *text = next;
    if removed == 0 {
        return 0;
    }
    let removed_u64 = removed as u64;
    obj.insert(
        "truncated_bytes".to_string(),
        Value::from(existing.saturating_add(removed_u64)),
    );
    removed_u64
}

fn bound_structured_data(data: &mut Value) -> u64 {
    let max_bytes = RELAY_LIMITS.structured_payload_max_bytes;
    if !data.is_object() {
        let original_len = json_len(data);
        if original_len <= max_bytes {
            return 0;
        }
        let mut replacement = Map::new();
        replacement.insert(
            "truncated_bytes".to_string(),
            Value::from(original_len as u64),
        );
        *data = Value::Object(replacement);
        return original_len as u64;
    }
    if json_len(data) <= max_bytes {
        return 0;
    }

    let mut paths = Vec::new();
    let mut stack = Vec::new();
    collect_long_string_paths(data, &mut stack, &mut paths, true);

    let mut total_added: u64 = 0;
    let mut removed_first: u64 = 0;
    for path in &paths {
        if let Some(removed) = apply_cap(data, path, RELAY_LIMITS.protected_string_max_bytes) {
            removed_first = removed_first.saturating_add(removed);
        }
    }
    if removed_first > 0 {
        let total = existing_truncated(data).saturating_add(removed_first);
        set_truncated_bytes(data, total);
        total_added = total_added.saturating_add(removed_first);
    }
    if json_len(data) <= max_bytes {
        return total_added;
    }

    // Still too large: uniformly shrink only the originally >1 KiB strings.
    if !paths.is_empty() {
        let base = existing_truncated(data);
        let mut best_cap: Option<usize> = None;
        let mut lo = 0usize;
        let mut hi = RELAY_LIMITS.protected_string_max_bytes;
        while lo <= hi {
            let mid = lo + (hi - lo) / 2;
            let mut trial = data.clone();
            let mut added = 0u64;
            for path in &paths {
                if let Some(removed) = apply_cap(&mut trial, path, mid) {
                    added = added.saturating_add(removed);
                }
            }
            let total = base.saturating_add(added);
            if added > 0 {
                set_truncated_bytes(&mut trial, total);
            }
            if json_len(&trial) <= max_bytes {
                best_cap = Some(mid);
                if mid == RELAY_LIMITS.protected_string_max_bytes {
                    break;
                }
                lo = mid + 1;
            } else if mid == 0 {
                break;
            } else {
                hi = mid - 1;
            }
        }

        let cap = best_cap.unwrap_or(0);
        let mut added = 0u64;
        for path in &paths {
            if let Some(removed) = apply_cap(data, path, cap) {
                added = added.saturating_add(removed);
            }
        }
        if added > 0 {
            let total = base.saturating_add(added);
            set_truncated_bytes(data, total);
            total_added = total_added.saturating_add(added);
        }
        if json_len(data) <= max_bytes {
            return total_added;
        }
    }

    // Last resort for payloads with too many protected small values: drop
    // trailing array elements and then trailing object fields. Protected
    // strings themselves are never shortened.
    let mut guard = 0usize;
    while json_len(data) > max_bytes && guard < 100_000 {
        guard += 1;
        let Some(pruned_bytes) = prune_one(data) else {
            break;
        };
        if pruned_bytes == 0 {
            break;
        }
        let total = existing_truncated(data).saturating_add(pruned_bytes);
        set_truncated_bytes(data, total);
        total_added = total_added.saturating_add(pruned_bytes);
    }
    total_added
}

fn existing_truncated(data: &Value) -> u64 {
    data.as_object()
        .and_then(|obj| obj.get("truncated_bytes"))
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

fn set_truncated_bytes(data: &mut Value, total: u64) {
    if let Some(obj) = data.as_object_mut() {
        obj.insert("truncated_bytes".to_string(), Value::from(total));
    }
}

fn json_len(value: &Value) -> usize {
    serde_json::to_vec(value)
        .map(|bytes| bytes.len())
        .unwrap_or(usize::MAX)
}

fn collect_long_string_paths(
    value: &Value,
    stack: &mut Vec<PathSeg>,
    out: &mut Vec<Vec<PathSeg>>,
    root: bool,
) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if root && key == "truncated_bytes" {
                    continue;
                }
                stack.push(PathSeg::Key(key.clone()));
                collect_long_string_paths(child, stack, out, false);
                stack.pop();
            }
        }
        Value::Array(items) => {
            for (idx, child) in items.iter().enumerate() {
                stack.push(PathSeg::Index(idx));
                collect_long_string_paths(child, stack, out, false);
                stack.pop();
            }
        }
        Value::String(text) if text.len() > RELAY_LIMITS.protected_string_max_bytes => {
            out.push(stack.clone());
        }
        _ => {}
    }
}

fn walk_path_mut<'a>(value: &'a mut Value, path: &[PathSeg]) -> Option<&'a mut Value> {
    let mut cur = value;
    for seg in path {
        cur = match (cur, seg) {
            (Value::Object(map), PathSeg::Key(key)) => map.get_mut(key)?,
            (Value::Array(items), PathSeg::Index(idx)) => items.get_mut(*idx)?,
            _ => return None,
        };
    }
    Some(cur)
}

fn apply_cap(value: &mut Value, path: &[PathSeg], cap: usize) -> Option<u64> {
    let target = walk_path_mut(value, path)?;
    let Value::String(text) = target else {
        return None;
    };
    if text.len() <= cap {
        return Some(0);
    }
    let (next, removed) = truncate_utf8_prefix(text, cap);
    *text = next;
    Some(removed as u64)
}

fn prune_one(value: &mut Value) -> Option<u64> {
    match value {
        Value::Array(items) => {
            if let Some(last) = items.last_mut()
                && let Some(removed) = prune_one(last)
            {
                return Some(removed);
            }
            let removed = items.pop()?;
            Some(json_len(&removed) as u64)
        }
        Value::Object(map) => {
            let keys: Vec<String> = map.keys().cloned().collect();
            for key in keys.iter().rev() {
                if key == "truncated_bytes" {
                    continue;
                }
                if let Some(child) = map.get_mut(key)
                    && let Some(removed) = prune_one(child)
                {
                    return Some(removed);
                }
            }
            let key = map
                .keys()
                .rev()
                .find(|key| key.as_str() != "truncated_bytes")
                .cloned()?;
            let removed = map.remove(&key)?;
            Some(json_len(&removed) as u64)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn utf8_prefix_truncation_never_splits_characters() {
        let text = "aé中🙂z"; // 1 + 2 + 3 + 4 + 1 bytes
        for max in 0..=text.len() {
            let (out, removed) = truncate_utf8_prefix(text, max);
            assert!(out.len() <= max);
            assert_eq!(out.len() + removed, text.len());
            assert!(text.starts_with(&out));
        }
        assert_eq!(truncate_utf8_prefix(text, 2).0, "a");
        assert_eq!(truncate_utf8_prefix(text, 3).0, "aé");
        assert_eq!(truncate_utf8_prefix(text, 5).0, "aé");
        assert_eq!(truncate_utf8_prefix(text, 6).0, "aé中");
    }

    #[test]
    fn run_output_is_capped_at_64k_and_idempotent() {
        let long = "x".repeat(70_000);
        let mut data = json!({"stream": "stdout", "text": long});
        let removed = bound_envelope_payload(&mut data, "run.output");
        assert_eq!(removed, 70_000 - 65_536);
        assert_eq!(
            data["text"].as_str().unwrap().len(),
            RELAY_LIMITS.run_output_max_bytes
        );
        assert_eq!(
            data["truncated_bytes"].as_u64(),
            Some((70_000 - 65_536) as u64)
        );
        let before = data.clone();
        let again = bound_envelope_payload(&mut data, "run.output");
        assert_eq!(again, 0);
        assert_eq!(data, before);
    }

    #[test]
    fn run_output_respects_utf8_boundary() {
        let mut text = "a".repeat(65_535);
        text.push('中'); // would cross 65536 byte cap
        let mut data = json!({"stream": "stdout", "text": text});
        bound_envelope_payload(&mut data, "run.output");
        let got = data["text"].as_str().unwrap();
        assert!(got.len() <= RELAY_LIMITS.run_output_max_bytes);
        assert!(got.is_char_boundary(got.len()));
        assert!(!got.contains('中'));
    }

    #[test]
    fn structured_budget_protects_small_strings_and_records_removed_bytes() {
        let big = "B".repeat(12_000);
        let small = "p".repeat(1024);
        let mut data = json!({
            "request_id": "req-1",
            "path": "/very/important/path",
            "small": small,
            "big": big,
        });
        let removed = bound_envelope_payload(&mut data, "tool.result");
        assert!(removed > 0);
        assert_eq!(data["request_id"], "req-1");
        assert_eq!(data["path"], "/very/important/path");
        assert_eq!(data["small"].as_str().unwrap().len(), 1024);
        assert!(json_len(&data) <= RELAY_LIMITS.structured_payload_max_bytes);
        assert_eq!(data["truncated_bytes"].as_u64(), Some(removed));

        let before = data.clone();
        let again = bound_envelope_payload(&mut data, "tool.result");
        assert_eq!(again, 0);
        assert_eq!(data, before);
    }

    #[test]
    fn structured_budget_caps_many_long_strings_and_is_idempotent() {
        let mut data = json!({
            "items": [
                {"id": "a", "text": "x".repeat(5000)},
                {"id": "b", "text": "y".repeat(5000)},
                {"id": "c", "text": "z".repeat(5000)}
            ]
        });
        bound_envelope_payload(&mut data, "tool.result");
        assert!(json_len(&data) <= RELAY_LIMITS.structured_payload_max_bytes);
        assert_eq!(data["items"][0]["id"], "a");
        assert_eq!(data["items"][1]["id"], "b");
        assert_eq!(data["items"][2]["id"], "c");
        let before = data.clone();
        assert_eq!(bound_envelope_payload(&mut data, "tool.result"), 0);
        assert_eq!(data, before);
    }

    #[test]
    fn structured_budget_prunes_trailing_arrays_before_touching_protected_strings() {
        let mut items = Vec::new();
        for i in 0..200 {
            items.push(json!({
                "id": format!("item-{i}"),
                "path": format!("/tmp/some/protected/path/{i}"),
                "v": i,
            }));
        }
        let mut data = json!({"items": items, "keep": "yes"});
        bound_envelope_payload(&mut data, "tool.result");
        assert!(json_len(&data) <= RELAY_LIMITS.structured_payload_max_bytes);
        assert_eq!(data["keep"], "yes");
        assert_eq!(data["items"][0]["path"], "/tmp/some/protected/path/0");
        // Some trailing elements were dropped, not shortened.
        assert!(data["items"].as_array().unwrap().len() < 200);
        let before = data.clone();
        assert_eq!(bound_envelope_payload(&mut data, "tool.result"), 0);
        assert_eq!(data, before);
    }

    #[test]
    fn structured_budget_untouched_when_already_small() {
        let mut data = json!({"request_id": "r1", "ok": true, "result": {"text": "hi"}});
        let before = data.clone();
        assert_eq!(bound_envelope_payload(&mut data, "tool.result"), 0);
        assert_eq!(data, before);
        assert!(data.get("truncated_bytes").is_none());
    }
}
