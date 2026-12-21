//! Provider Session discovery and Handoff Snapshot storage for hostd.
//! Hostd is the only scanner of provider-native storage; results never include
//! transcript contents and logs only aggregate counts.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde_json::{Value as JsonValue, json};

pub const HANDOFF_ROOT_DIR: &str = "handoffs";

/// Relay state directory: `RELAY_STATE_DIR`, else parent of `SPOOL_DB_PATH`,
/// else `~/.relay`.
pub fn relay_state_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("RELAY_STATE_DIR") {
        let dir = dir.trim();
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    if let Ok(spool) = std::env::var("SPOOL_DB_PATH") {
        let spool = spool.trim();
        if !spool.is_empty()
            && let Some(parent) = Path::new(spool).parent()
            && !parent.as_os_str().is_empty()
        {
            return parent.to_path_buf();
        }
    }
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".relay")
}

pub fn handoff_root() -> PathBuf {
    relay_state_dir().join(HANDOFF_ROOT_DIR)
}

/// `GET /session` metadata scan mapped to protocol candidates.
/// Pure over the provider session metadata so it is testable without a live
/// `opencode serve` process.
pub fn build_candidates(
    sessions: &[JsonValue],
    query: Option<&str>,
    limit: usize,
) -> (Vec<JsonValue>, bool) {
    let needle = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());
    let mut rows: Vec<(String, String, JsonValue)> = Vec::new();
    for session in sessions {
        let Some(id) = session
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|s| relay_protocol::scalars::is_valid_identifier(s))
        else {
            continue;
        };
        let title = session
            .get("title")
            .and_then(|v| v.as_str())
            .map(|t| truncate_chars(t, 200));
        let cwd = session
            .get("directory")
            .or_else(|| session.get("cwd"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string);
        let updated_at = session
            .get("time")
            .and_then(|t| t.get("updated").or_else(|| t.get("created")))
            .and_then(|v| v.as_i64())
            .and_then(|ms| chrono::DateTime::from_timestamp_millis(ms).map(|d| d.to_rfc3339()))
            .or_else(|| {
                session
                    .get("updated_at")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            });
        if let Some(needle) = needle.as_deref() {
            let hay_title = title.as_deref().unwrap_or("").to_lowercase();
            let hay_id = id.to_lowercase();
            let hay_cwd = cwd.as_deref().unwrap_or("").to_lowercase();
            if !hay_title.contains(needle) && !hay_id.contains(needle) && !hay_cwd.contains(needle)
            {
                continue;
            }
        }
        let project = cwd
            .as_deref()
            .and_then(|c| crate::fs_git::resolve_project(c).ok())
            .map(|p| {
                let mut obj = json!({
                    "root_path": p.root_path,
                    "name": p.name,
                    "kind": p.kind,
                });
                if let Some(remote) = p.git_remote {
                    obj["git_remote"] = JsonValue::String(remote);
                }
                if let Some(branch) = p.default_branch {
                    obj["default_branch"] = JsonValue::String(branch);
                }
                obj
            });
        let mut cand = json!({
            "provider": "opencode",
            "native_session_id": id,
            "locator_kind": "provider_api",
            "locator": id,
            "resumable": true,
            "unavailable_reason": JsonValue::Null,
        });
        if let Some(title) = title {
            cand["title"] = JsonValue::String(title);
        }
        if let Some(cwd) = cwd {
            cand["cwd"] = JsonValue::String(cwd);
        }
        if let Some(updated_at) = updated_at.clone() {
            cand["updated_at"] = JsonValue::String(updated_at);
        }
        if let Some(project) = project {
            cand["project"] = project;
        }
        rows.push((updated_at.unwrap_or_default(), id.to_string(), cand));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let truncated = rows.len() > limit;
    rows.truncate(limit);
    (rows.into_iter().map(|(_, _, c)| c).collect(), truncated)
}

pub async fn scan_provider_sessions(
    provider: &str,
    query: Option<&str>,
    limit: usize,
) -> Result<(Vec<JsonValue>, bool), String> {
    if provider == "pi" {
        return scan_pi_sessions(query, limit);
    }
    if provider != "opencode" {
        return Err("unsupported_provider".to_string());
    }
    let ep = crate::opencode_serve::global()
        .acquire()
        .await
        .map_err(|_| "provider_unavailable".to_string())?;
    let result = crate::opencode_serve::list_sessions(&ep).await;
    crate::opencode_serve::global().release().await;
    let sessions = result.map_err(|_| "provider_unavailable".to_string())?;
    Ok(build_candidates(&sessions, query, limit))
}

/// Scan relay-managed Pi session transcript files under
/// `<relay_state_dir>/pi-sessions`. Only metadata (header id/cwd, optional
/// session name, mtime) is exposed; transcript bodies are never returned.
fn scan_pi_sessions(query: Option<&str>, limit: usize) -> Result<(Vec<JsonValue>, bool), String> {
    let root = relay_state_dir().join("pi-sessions");
    if !root.exists() {
        return Ok((Vec::new(), false));
    }
    let needle = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let entries = std::fs::read_dir(&root).map_err(|_| "provider_unavailable".to_string())?;
    let mut rows: Vec<(String, String, JsonValue)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("jsonl") {
            continue;
        }
        let Ok(canon) = std::fs::canonicalize(&path) else {
            continue;
        };
        if !canon.starts_with(std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone()))
            || !canon.is_file()
        {
            continue;
        }
        let Ok(file) = File::open(&canon) else {
            continue;
        };
        let mut header: Option<JsonValue> = None;
        let mut title: Option<String> = None;
        for (idx, line) in BufReader::new(file).lines().enumerate() {
            let Ok(line) = line else { break };
            if idx == 0 {
                let Ok(value) = serde_json::from_str::<JsonValue>(&line) else {
                    break;
                };
                if value.get("type").and_then(JsonValue::as_str) == Some("session") {
                    header = Some(value);
                } else {
                    break;
                }
                continue;
            }
            if idx > 5000 {
                break;
            }
            if line.contains("session_info")
                && let Ok(value) = serde_json::from_str::<JsonValue>(&line)
                && value.get("type").and_then(JsonValue::as_str) == Some("session_info")
                && let Some(name) = value
                    .get("name")
                    .and_then(JsonValue::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                title = Some(truncate_chars(name, 200));
            }
        }
        let Some(header) = header else {
            continue;
        };
        let Some(id) = header
            .get("id")
            .and_then(JsonValue::as_str)
            .filter(|s| relay_protocol::scalars::is_valid_identifier(s))
        else {
            continue;
        };
        let cwd = header
            .get("cwd")
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(needle) = needle.as_deref() {
            let hay_title = title.as_deref().unwrap_or("").to_lowercase();
            let hay_id = id.to_lowercase();
            let hay_cwd = cwd.as_deref().unwrap_or("").to_lowercase();
            if !hay_title.contains(needle) && !hay_id.contains(needle) && !hay_cwd.contains(needle)
            {
                continue;
            }
        }
        let updated_at = std::fs::metadata(&canon)
            .ok()
            .and_then(|m| m.modified().ok())
            .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
        let project = cwd
            .as_deref()
            .and_then(|c| crate::fs_git::resolve_project(c).ok())
            .map(|p| {
                let mut obj = json!({
                    "root_path": p.root_path,
                    "name": p.name,
                    "kind": p.kind,
                });
                if let Some(remote) = p.git_remote {
                    obj["git_remote"] = JsonValue::String(remote);
                }
                if let Some(branch) = p.default_branch {
                    obj["default_branch"] = JsonValue::String(branch);
                }
                obj
            });
        let locator = canon.to_string_lossy().to_string();
        let mut cand = json!({
            "provider": "pi",
            "native_session_id": id,
            "locator_kind": "transcript_file",
            "locator": locator,
            "resumable": true,
            "unavailable_reason": JsonValue::Null,
        });
        if let Some(title) = title {
            cand["title"] = JsonValue::String(title);
        }
        if let Some(cwd) = cwd {
            cand["cwd"] = JsonValue::String(cwd);
        }
        if let Some(updated_at) = updated_at.clone() {
            cand["updated_at"] = JsonValue::String(updated_at);
        }
        if let Some(project) = project {
            cand["project"] = project;
        }
        rows.push((updated_at.unwrap_or_default(), id.to_string(), cand));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let truncated = rows.len() > limit;
    rows.truncate(limit);
    Ok((rows.into_iter().map(|(_, _, c)| c).collect(), truncated))
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut out = String::with_capacity(s.len().min(max_chars * 4));
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffWriteOutcome {
    pub snapshot_id: String,
    pub absolute_path: String,
    pub bytes: usize,
}

/// Atomically write a Handoff Snapshot under `<root>/<snapshot_id>.md`.
/// Directory 0700, file 0600, temp file + fsync + rename, never a
/// caller-supplied path.
pub fn write_handoff_snapshot_at(
    root: &Path,
    snapshot_id: &str,
    content: &str,
) -> Result<HandoffWriteOutcome, &'static str> {
    if !relay_protocol::is_valid_snapshot_id(snapshot_id) {
        return Err("invalid_snapshot_id");
    }
    let bytes = relay_protocol::validate_handoff_snapshot_content(content)
        .map_err(|_| "content_too_large")?;

    if let Ok(meta) = std::fs::symlink_metadata(root)
        && meta.file_type().is_symlink()
    {
        return Err("handoff_root_symlink");
    }
    std::fs::create_dir_all(root).map_err(|_| "handoff_root_create_failed")?;
    std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700))
        .map_err(|_| "handoff_root_permissions_failed")?;
    let root = std::fs::canonicalize(root).map_err(|_| "handoff_root_unreadable")?;

    let target = root.join(format!("{snapshot_id}.md"));
    if let Ok(meta) = std::fs::symlink_metadata(&target)
        && meta.file_type().is_symlink()
    {
        return Err("handoff_target_symlink");
    }

    let tmp = root.join(format!(
        ".{snapshot_id}.tmp-{}",
        uuid::Uuid::new_v4().simple()
    ));
    for attempt in 0..2 {
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
        {
            Ok(f) => f,
            Err(_) if attempt == 0 => continue,
            Err(_) => return Err("handoff_write_failed"),
        };
        if file.write_all(content.as_bytes()).is_err() || file.sync_all().is_err() {
            let _ = std::fs::remove_file(&tmp);
            return Err("handoff_write_failed");
        }
        drop(file);
        if std::fs::rename(&tmp, &target).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return Err("handoff_write_failed");
        }
        if std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600)).is_err() {
            return Err("handoff_permissions_failed");
        }
        let readable = File::open(&target)
            .ok()
            .and_then(|f| f.metadata().ok())
            .map(|m| m.is_file() && m.len() == bytes as u64)
            .unwrap_or(false);
        if !readable {
            return Err("handoff_unreadable");
        }
        return Ok(HandoffWriteOutcome {
            snapshot_id: snapshot_id.to_string(),
            absolute_path: target.to_string_lossy().to_string(),
            bytes,
        });
    }
    Err("handoff_write_failed")
}

pub fn write_handoff_snapshot(
    snapshot_id: &str,
    content: &str,
) -> Result<HandoffWriteOutcome, &'static str> {
    write_handoff_snapshot_at(&handoff_root(), snapshot_id, content)
}

/// Validate an absolute path is a regular owner-readable file inside `root`.
pub fn validate_snapshot_path_in(root: &Path, path: &str) -> Result<PathBuf, &'static str> {
    relay_protocol::validate_handoff_snapshot_path(path)?;
    let root = std::fs::canonicalize(root).map_err(|_| "handoff_root_unreadable")?;
    let canonical = std::fs::canonicalize(path).map_err(|_| "handoff_unreadable")?;
    if !canonical.starts_with(&root) || canonical == root {
        return Err("handoff_outside_root");
    }
    let meta = std::fs::symlink_metadata(&canonical).map_err(|_| "handoff_unreadable")?;
    if !meta.is_file() {
        return Err("handoff_not_regular_file");
    }
    OpenOptions::new()
        .read(true)
        .open(&canonical)
        .map_err(|_| "handoff_unreadable")?;
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "relay-hostd-{tag}-{}",
            uuid::Uuid::new_v4().simple()
        ))
    }

    #[test]
    fn handoff_write_is_atomic_0600_under_0700_root() {
        let base = temp_dir("handoff");
        let root = base.join("handoffs");
        let out = write_handoff_snapshot_at(&root, "hs_abc123", "# Relay handoff snapshot\nbody")
            .unwrap();
        assert_eq!(out.snapshot_id, "hs_abc123");
        assert_eq!(out.bytes, "# Relay handoff snapshot\nbody".len());
        let path = PathBuf::from(&out.absolute_path);
        assert_eq!(
            path,
            std::fs::canonicalize(&root).unwrap().join("hs_abc123.md")
        );
        let dir_mode = std::fs::metadata(&root).unwrap().permissions().mode() & 0o777;
        let file_mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(dir_mode, 0o700);
        assert_eq!(file_mode, 0o600);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# Relay handoff snapshot\nbody"
        );
        // Validated readable inside root; outside root rejected.
        assert!(validate_snapshot_path_in(&root, &out.absolute_path).is_ok());
        assert_eq!(
            validate_snapshot_path_in(&root, "/etc/passwd"),
            Err("handoff_outside_root")
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn handoff_write_rejects_bad_id_oversize_and_symlinks() {
        let base = temp_dir("handoff-err");
        let root = base.join("handoffs");
        assert_eq!(
            write_handoff_snapshot_at(&root, "../escape", "x"),
            Err("invalid_snapshot_id")
        );
        assert_eq!(
            write_handoff_snapshot_at(&root, "hs/bad", "x"),
            Err("invalid_snapshot_id")
        );
        let big = "x".repeat(relay_protocol::limits::RELAY_LIMITS.handoff_snapshot_max_bytes + 1);
        assert_eq!(
            write_handoff_snapshot_at(&root, "hs_big", &big),
            Err("content_too_large")
        );
        // Symlinked handoff root rejected.
        let real = base.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = base.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(
            write_handoff_snapshot_at(&link, "hs_ok", "ok"),
            Err("handoff_root_symlink")
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn candidates_filter_sort_and_bound() {
        let sessions = vec![
            json!({"id": "ses_b", "title": "Fix Login", "directory": "/tmp", "time": {"updated": 2000}}),
            json!({"id": "ses_a", "title": "other", "directory": "/tmp", "time": {"updated": 2000}}),
            json!({"id": "ses_c", "title": "login again", "directory": "/tmp", "time": {"updated": 3000}}),
            json!({"id": "../bad", "title": "login bad", "directory": "/tmp"}),
        ];
        let (out, truncated) = build_candidates(&sessions, Some("LOGIN"), 10);
        assert!(!truncated);
        let ids: Vec<&str> = out
            .iter()
            .map(|c| c["native_session_id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, vec!["ses_c", "ses_b"]);
        assert_eq!(out[0]["locator_kind"], "provider_api");
        assert_eq!(out[0]["locator"], "ses_c");
        assert_eq!(out[0]["resumable"], true);
        assert!(out[0]["unavailable_reason"].is_null());
        assert_eq!(out[0]["provider"], "opencode");

        let (limited, truncated) = build_candidates(&sessions, None, 2);
        assert!(truncated);
        assert_eq!(limited.len(), 2);
        assert_eq!(limited[0]["native_session_id"], "ses_c");
        assert_eq!(limited[1]["native_session_id"], "ses_a");
    }
}
