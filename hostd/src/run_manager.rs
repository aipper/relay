use anyhow::Context;
use chrono::Utc;
use portable_pty::{CommandBuilder, MasterPty, PtySize};
use regex::Regex;
use relay_protocol::{
    PermissionAction, PermissionActionBehavior, RUN_COMPACTION_EVENT, RUN_CONTEXT_EVENT,
    RunCompactionTrigger, RunContextUnknownReason, WsEnvelope, normalize_run_compaction_data,
    normalize_run_context_data, redaction::Redactor, run_context_fingerprint,
};
use serde_json::Value as JsonValue;
use serde_json::json;
use std::fs;
use std::{
    collections::HashMap,
    collections::HashSet,
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex as StdMutex,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Mutex, RwLock, broadcast, oneshot};

use crate::tool_mode_cache::{ToolModeCache, ToolRunMode};

fn is_path_within_root(root: &std::path::Path, candidate: &std::path::Path) -> bool {
    let Ok(root) = fs::canonicalize(root) else {
        return false;
    };
    let Ok(candidate) = fs::canonicalize(candidate) else {
        return false;
    };
    candidate.starts_with(&root)
}

fn validate_run_cwd(cwd: &str) -> anyhow::Result<()> {
    let path = std::path::Path::new(cwd);
    if !path.exists() {
        anyhow::bail!("run cwd does not exist: {cwd}");
    }
    if !path.is_dir() {
        anyhow::bail!("run cwd is not a directory: {cwd}");
    }
    Ok(())
}

fn resolve_pi_session_file(raw: &str, session_root: &std::path::Path) -> Option<String> {
    let path = std::path::Path::new(raw);
    if !path.is_absolute() {
        return None;
    }
    if let Ok(canon) = fs::canonicalize(path)
        && canon.is_file()
    {
        return Some(canon.to_string_lossy().to_string());
    }
    // Pi may report the session path from get_state before flushing the file
    // to disk on the first prompt. Normalize it lexically within the known
    // session root so provider_session is still emitted at run start.
    let root = fs::canonicalize(session_root).ok()?;
    let parent = path.parent()?;
    let parent_canon = fs::canonicalize(parent).ok()?;
    if !parent_canon.starts_with(&root) {
        return None;
    }
    let name = path.file_name()?.to_str()?;
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    let candidate = parent_canon.join(name);
    candidate
        .starts_with(&root)
        .then(|| candidate.to_string_lossy().to_string())
}

fn read_pi_session_header_cwd(path: &std::path::Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let first = raw.lines().next()?;
    let header: JsonValue = serde_json::from_str(first).ok()?;
    if header.get("type").and_then(JsonValue::as_str) != Some("session") {
        return None;
    }
    header
        .get("cwd")
        .and_then(JsonValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn kill_pi_process(pid: u32, signal: &str) {
    if pid == 0 {
        return;
    }
    #[cfg(unix)]
    {
        use nix::sys::signal::{Signal, kill};
        use nix::unistd::Pid;
        let sig = match signal {
            "kill" => Signal::SIGKILL,
            "int" => Signal::SIGINT,
            _ => Signal::SIGTERM,
        };
        let _ = kill(Pid::from_raw(pid as i32), sig);
    }
}

fn opencode_global_config_path() -> Option<std::path::PathBuf> {
    if let Ok(v) = std::env::var("XDG_CONFIG_HOME") {
        let v = v.trim();
        if !v.is_empty() {
            return Some(
                std::path::PathBuf::from(v)
                    .join("opencode")
                    .join("opencode.json"),
            );
        }
    }
    let home = std::env::var("HOME").ok()?;
    let home = home.trim();
    if home.is_empty() {
        return None;
    }
    Some(
        std::path::PathBuf::from(home)
            .join(".config")
            .join("opencode")
            .join("opencode.json"),
    )
}

fn parse_opencode_global_config() -> anyhow::Result<Option<JsonValue>> {
    let Some(path) = opencode_global_config_path() else {
        return Ok(None);
    };
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)
        .with_context(|| format!("read opencode config: {}", path.display()))?;
    let value = serde_json::from_str::<JsonValue>(&raw)
        .with_context(|| format!("parse opencode config json: {}", path.display()))?;
    Ok(Some(value))
}

pub fn opencode_model_choices() -> anyhow::Result<(Vec<String>, Option<String>)> {
    let Some(value) = parse_opencode_global_config()? else {
        return Ok((Vec::new(), None));
    };
    opencode_model_choices_from_value(&value)
}

fn opencode_model_choices_from_value(
    value: &JsonValue,
) -> anyhow::Result<(Vec<String>, Option<String>)> {
    let obj = value
        .as_object()
        .context("opencode config must be a JSON object")?;
    let default_model = obj
        .get("model")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut models = Vec::new();
    if let Some(providers) = obj.get("provider").and_then(|v| v.as_object()) {
        for (provider_id, provider_value) in providers {
            let Some(provider_obj) = provider_value.as_object() else {
                continue;
            };
            let Some(model_map) = provider_obj.get("models").and_then(|v| v.as_object()) else {
                continue;
            };
            for model_id in model_map.keys() {
                let provider_id = provider_id.trim();
                let model_id = model_id.trim();
                if provider_id.is_empty() || model_id.is_empty() {
                    continue;
                }
                models.push(format!("{provider_id}/{model_id}"));
            }
        }
    }
    models.sort();
    models.dedup();
    if let Some(default_model) = default_model.as_ref() {
        if !models.iter().any(|item| item == default_model) {
            models.insert(0, default_model.clone());
        }
    }
    Ok((models, default_model))
}

/// Outcome of [`set_opencode_default_model_at_path`].
#[derive(Debug)]
pub struct SetDefaultModelOutcome {
    pub previous_model: Option<String>,
    pub new_model: String,
    pub backup_path: std::path::PathBuf,
}

/// Rewrite the top-level `model` field of the host `opencode.json` (WEB-078).
///
/// The new model must already appear in the existing
/// [`opencode_model_choices`] list, otherwise the file is left untouched.
/// Before writing, the file is copied next to itself
/// (`opencode.json.bak-<timestamp>`); only the model value span is replaced
/// so every other byte is preserved. If the write or the post-write
/// verification fails, the backup is restored before the error surfaces.
pub fn set_opencode_default_model(new_model: &str) -> anyhow::Result<SetDefaultModelOutcome> {
    let Some(path) = opencode_global_config_path() else {
        anyhow::bail!(
            "cannot resolve host opencode config path (HOME and XDG_CONFIG_HOME are unset)"
        );
    };
    set_opencode_default_model_at_path(&path, new_model)
}

pub fn set_opencode_default_model_at_path(
    config_path: &std::path::Path,
    new_model: &str,
) -> anyhow::Result<SetDefaultModelOutcome> {
    let wanted = new_model.trim();
    anyhow::ensure!(
        !wanted.is_empty(),
        "refusing to set empty opencode default model"
    );
    let raw = fs::read_to_string(config_path)
        .with_context(|| format!("read opencode config: {}", config_path.display()))?;
    let value = serde_json::from_str::<JsonValue>(&raw)
        .with_context(|| format!("parse opencode config json: {}", config_path.display()))?;
    if !value.is_object() {
        anyhow::bail!("opencode config must be a JSON object");
    }
    let (models, previous_model) = opencode_model_choices_from_value(&value)?;
    if models.is_empty() {
        anyhow::bail!("host opencode config defines no models; refusing to set default model");
    }
    if !models.iter().any(|m| m == wanted) {
        anyhow::bail!(
            "unknown model `{wanted}` for this host; choose one of: {}",
            models.join(", ")
        );
    }

    let backup_path = backup_path_for(config_path);
    fs::copy(config_path, &backup_path)
        .with_context(|| format!("write opencode config backup: {}", backup_path.display()))?;

    let new_raw = render_config_with_model(&raw, &value, wanted);
    if let Err(e) = fs::write(config_path, new_raw.as_bytes()) {
        let restored = restore_opencode_config_from_backup(config_path, &backup_path)
            .map(|_| "yes")
            .unwrap_or("NO - manual restore required");
        anyhow::bail!("failed to write opencode config ({e:#}); backup restored: {restored}");
    }
    // Defense in depth: the generated bytes must parse and carry the model.
    let verified = fs::read_to_string(config_path)
        .ok()
        .and_then(|back| serde_json::from_str::<JsonValue>(&back).ok())
        .and_then(|v| {
            v.get("model")
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
        });
    if verified.as_deref() != Some(wanted) {
        let restored = restore_opencode_config_from_backup(config_path, &backup_path)
            .map(|_| "yes")
            .unwrap_or("NO - manual restore required");
        anyhow::bail!("wrote opencode config but verification failed; backup restored: {restored}");
    }
    Ok(SetDefaultModelOutcome {
        previous_model,
        new_model: wanted.to_string(),
        backup_path,
    })
}

fn restore_opencode_config_from_backup(
    config_path: &std::path::Path,
    backup_path: &std::path::Path,
) -> anyhow::Result<()> {
    fs::copy(backup_path, config_path).with_context(|| {
        format!(
            "restore opencode config from backup: {}",
            backup_path.display()
        )
    })?;
    Ok(())
}

fn backup_path_for(config_path: &std::path::Path) -> std::path::PathBuf {
    let file_name = config_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("opencode.json");
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let mut candidate = config_path.with_file_name(format!("{file_name}.bak-{stamp}"));
    for n in 2..1000 {
        if !candidate.exists() {
            break;
        }
        candidate = config_path.with_file_name(format!("{file_name}.bak-{stamp}-{n:02}"));
    }
    candidate
}

fn render_config_with_model(raw: &str, value: &JsonValue, wanted: &str) -> String {
    if let Some(spliced) = replace_top_level_model_value(raw, wanted) {
        return spliced;
    }
    if top_level_model_value_spans(raw).is_empty() {
        return insert_top_level_model_key(raw, wanted);
    }
    // Duplicate top-level keys (pathological): collapse via round-trip.
    let mut obj = value.as_object().cloned().unwrap_or_default();
    obj.insert("model".to_string(), JsonValue::String(wanted.to_string()));
    let mut out =
        serde_json::to_string_pretty(&JsonValue::Object(obj)).unwrap_or_else(|_| raw.to_string());
    if raw.ends_with('\n') && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Minimal-texture replacement of a single top-level `"model"` value.
///
/// Returns `None` when there is no top-level `model` key (caller inserts one)
/// or when duplicate top-level keys exist (caller falls back to a round-trip
/// collapse). Nested `"model"` keys (e.g. inside provider model definitions)
/// are never matched.
fn replace_top_level_model_value(raw: &str, new_model: &str) -> Option<String> {
    let spans = top_level_model_value_spans(raw);
    if spans.len() != 1 {
        return None;
    }
    let (vs, ve) = spans[0];
    let quoted = serde_json::to_string(new_model).ok()?;
    Some(format!("{}{quoted}{}", &raw[..vs], &raw[ve..]))
}

/// Insert a top-level `"model"` key right after the opening brace, reusing the
/// surrounding whitespace so pretty-printed files keep their style.
fn insert_top_level_model_key(raw: &str, wanted: &str) -> String {
    let quoted = serde_json::to_string(wanted).unwrap_or_else(|_| format!("\"{wanted}\""));
    let kv = format!("\"model\": {quoted}");
    let bytes = raw.as_bytes();
    let brace = skip_json_ws(bytes, 0);
    if brace >= bytes.len() || bytes[brace] != b'{' {
        return raw.to_string();
    }
    let ws_start = brace + 1;
    let ws_end = skip_json_ws(bytes, ws_start);
    let ws = &raw[ws_start..ws_end];
    let rest = &raw[ws_end..];
    let head = &raw[..brace];
    if rest
        .trim_start_matches([' ', '\t', '\n', '\r'])
        .starts_with('}')
    {
        // Empty object (unreachable in practice: nothing to validate against).
        return format!("{head}{{{ws}{kv}{ws}{rest}");
    }
    if ws.contains('\n') {
        format!("{head}{{{ws}{kv},{ws}{rest}")
    } else {
        let sep = if ws.is_empty() { " " } else { ws };
        format!("{head}{{{kv},{sep}{rest}")
    }
}

/// Byte spans of top-level `"model"` values in a JSON document.
/// String-aware: braces inside strings never affect depth, so nested
/// `"model"` keys (e.g. inside provider model definitions) are excluded.
fn top_level_model_value_spans(raw: &str) -> Vec<(usize, usize)> {
    let bytes = raw.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0usize;
    let mut depth = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'"' => {
                let is_key = depth == 1;
                match scan_json_string(bytes, i) {
                    Some((content, end)) => {
                        if is_key && content == "model" {
                            let mut j = skip_json_ws(bytes, end);
                            if j < bytes.len() && bytes[j] == b':' {
                                j = skip_json_ws(bytes, j + 1);
                                if let Some((vs, ve)) = skip_json_value(bytes, j) {
                                    spans.push((vs, ve));
                                    i = ve;
                                    continue;
                                }
                            }
                        }
                        i = end;
                    }
                    None => break,
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    spans
}

fn skip_json_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r') {
        i += 1;
    }
    i
}

/// Scan a JSON string starting at its opening quote. Returns the decoded
/// content and the index just past the closing quote.
fn scan_json_string(bytes: &[u8], start: usize) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((out, i + 1)),
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    return None;
                }
                match bytes[i] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if i + 4 >= bytes.len() {
                            return None;
                        }
                        let hex = std::str::from_utf8(&bytes[i + 1..i + 5]).ok()?;
                        let cp = u32::from_str_radix(hex, 16).ok()?;
                        out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        i += 4;
                    }
                    _ => return None,
                }
                i += 1;
            }
            _ => {
                let s = std::str::from_utf8(&bytes[i..]).ok()?;
                let ch = s.chars().next()?;
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    None
}

/// Span of the JSON value starting at `start` (leading whitespace excluded).
fn skip_json_value(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    let mut i = skip_json_ws(bytes, start);
    if i >= bytes.len() {
        return None;
    }
    let vs = i;
    match bytes[i] {
        b'"' => {
            let (_, end) = scan_json_string(bytes, i)?;
            Some((vs, end))
        }
        b'{' | b'[' => {
            let open = bytes[i];
            let close = if open == b'{' { b'}' } else { b']' };
            let mut depth = 0usize;
            while i < bytes.len() {
                match bytes[i] {
                    b'"' => {
                        let (_, end) = scan_json_string(bytes, i)?;
                        i = end;
                    }
                    c if c == open => {
                        depth += 1;
                        i += 1;
                    }
                    c if c == close => {
                        depth -= 1;
                        i += 1;
                        if depth == 0 {
                            return Some((vs, i));
                        }
                    }
                    _ => {
                        i += 1;
                    }
                }
            }
            None
        }
        _ => {
            // Literal / number: runs to the next structural separator.
            // (Strings are handled above, so no quote tracking is needed.)
            while i < bytes.len() && !matches!(bytes[i], b',' | b'}' | b']') {
                i += 1;
            }
            let mut end = i;
            while end > vs && matches!(bytes[end - 1], b' ' | b'\t' | b'\n' | b'\r') {
                end -= 1;
            }
            if end <= vs {
                return None;
            }
            Some((vs, end))
        }
    }
}

fn opencode_structured_model_supported(model: &str) -> bool {
    let normalized = model.trim();
    !normalized.starts_with("cch-claude/") && normalized != "cch-g/g3-flash-preview"
}

pub fn opencode_structured_model_choices()
-> anyhow::Result<(Vec<String>, Option<String>, Option<String>)> {
    let (models, default_model) = opencode_model_choices()?;
    let filtered = models
        .iter()
        .filter(|model| opencode_structured_model_supported(model))
        .cloned()
        .collect::<Vec<_>>();
    let removed = models.len().saturating_sub(filtered.len());
    let note = if removed > 0 {
        Some(
            "structured 模式下已隐藏已知不兼容模型（当前为 cch-claude/* 与 cch-g/g3-flash-preview）；这些模型在本机验证中会卡住且不产出 JSON 事件"
                .to_string(),
        )
    } else {
        None
    };
    let filtered_default = default_model.filter(|model| opencode_structured_model_supported(model));
    Ok((filtered, filtered_default, note))
}

fn validate_opencode_structured_model(model: Option<&str>) -> anyhow::Result<()> {
    let model = model.map(str::trim).filter(|s| !s.is_empty());
    if let Some(model) = model {
        if !opencode_structured_model_supported(model) {
            anyhow::bail!(
                "opencode structured mode does not support model `{}` on this host; choose a structured-compatible model (for example, avoid cch-claude/* and the known-bad cch-g/g3-flash-preview)",
                model
            );
        }
        return Ok(());
    }

    let (models, default_model) = opencode_model_choices()?;
    if let Some(default_model) = default_model {
        if !opencode_structured_model_supported(&default_model) {
            let supported = models
                .into_iter()
                .filter(|candidate| opencode_structured_model_supported(candidate))
                .collect::<Vec<_>>();
            let extra = if supported.is_empty() {
                "no structured-compatible models were discovered in host config".to_string()
            } else {
                format!("choose one of: {}", supported.join(", "))
            };
            anyhow::bail!(
                "opencode structured host default model `{}` is not supported on this host; {}",
                default_model,
                extra
            );
        }
    }

    Ok(())
}

#[derive(Clone)]
pub struct RunManager {
    host_id: String,
    local_unix_socket: String,
    redactor: Arc<Redactor>,
    events: broadcast::Sender<WsEnvelope>,
    runs: Arc<RwLock<HashMap<String, Arc<Run>>>>,
}

#[derive(Clone, Default)]
struct PendingCompaction {
    trigger: Option<RunCompactionTrigger>,
    tokens_before: Option<u64>,
}

#[derive(Default)]
struct RunContextTracker {
    last_unknown_reason: Option<RunContextUnknownReason>,
    last_model: Option<String>,
    last_valid_fingerprint: Option<String>,
    last_observed_tokens: Option<u64>,
    open_compaction: Option<PendingCompaction>,
    settled_without_end: bool,
}

impl RunContextTracker {
    fn with_model(model: Option<String>) -> Self {
        let last_model = model
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Self {
            last_model,
            ..Default::default()
        }
    }
}

struct Run {
    run_id: String,
    seq: AtomicI64,
    pty: Option<StdMutex<Box<dyn MasterPty + Send>>>,
    writer: Mutex<Box<dyn Write + Send>>,
    pid: i32,
    cwd: String,
    tool: String,
    prompt_regex: Arc<Regex>,
    awaiting_input: Mutex<bool>,
    stdin_line_buf: Mutex<Vec<u8>>,
    processed_input_ids: Mutex<HashSet<String>>,
    session_allow_tools: Mutex<HashSet<String>>,
    pending_permission: Mutex<Option<PendingPermission>>,
    codex_mcp: Mutex<Option<CodexMcpState>>,
    codex_rpc_waiters: StdMutex<HashMap<i64, oneshot::Sender<JsonValue>>>,
    codex_call_lock: Mutex<()>,
    opencode_serve: bool,
    opencode_session_id: StdMutex<Option<String>>,
    serve_sse_abort: StdMutex<Option<tokio::task::AbortHandle>>,
    pi: StdMutex<Option<crate::pi_rpc::PiRunState>>,
    opencode_call_lock: Mutex<()>,
    opencode_model: Option<String>,
    tmux_session: Option<String>,
    default_approve_text: String,
    default_deny_text: String,
    context: StdMutex<RunContextTracker>,
}

#[derive(Clone)]
struct PendingPermission {
    request_id: String,
    reason: String,
    prompt: String,
    approve_text: String,
    deny_text: String,
    rpc_request_id: Option<i64>,
    serve_permission: Option<ServePermissionRequest>,
    actions: Option<Vec<PermissionAction>>,
}

/// Pending `opencode serve` permission: approving/denying replies over serve
/// REST instead of writing text to a PTY/stdin.
#[derive(Clone)]
struct ServePermissionRequest {
    session_id: String,
    permission_id: String,
}

fn default_permission_actions() -> Vec<PermissionAction> {
    vec![
        PermissionAction {
            id: "approve".to_string(),
            label: "Approve".to_string(),
            behavior: Some(PermissionActionBehavior::Approve),
        },
        PermissionAction {
            id: "deny".to_string(),
            label: "Deny".to_string(),
            behavior: Some(PermissionActionBehavior::Deny),
        },
    ]
}

fn permission_actions_json(actions: &[PermissionAction]) -> JsonValue {
    json!(actions)
}

#[derive(Clone)]
struct CodexMcpState {
    // JSON-RPC sequence for requests we send to codex.
    next_id: i64,
    // A stable conversation/session identifier.
    conversation_id: String,
    // Whether we saw a successful initialize response.
    initialized: bool,
    // Whether we've started a session (first prompt already sent).
    session_started: bool,
    // How to start the codex MCP server (e.g. ["mcp-server"] or ["mcp","serve"]).
    mcp_args: Vec<String>,
}

impl Run {
    fn next_seq(&self) -> i64 {
        self.seq.fetch_add(1, Ordering::SeqCst) + 1
    }
}

fn lock_context_tracker(run: &Run) -> std::sync::MutexGuard<'_, RunContextTracker> {
    run.context.lock().unwrap_or_else(|e| e.into_inner())
}

fn send_context_envelope(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    event_type: &str,
    data: JsonValue,
) {
    let mut env = WsEnvelope::new(event_type, data);
    env.host_id = Some(host_id.to_string());
    env.run_id = Some(run.run_id.clone());
    env.seq = Some(run.next_seq());
    let _ = events.send(env);
}

fn emit_context_unknown(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    reason: RunContextUnknownReason,
    model: Option<String>,
) {
    let data = {
        let mut tracker = lock_context_tracker(run);
        if tracker.last_unknown_reason == Some(reason) {
            return;
        }
        tracker.last_unknown_reason = Some(reason);
        tracker.last_valid_fingerprint = None;
        if !matches!(reason, RunContextUnknownReason::AfterCompaction) {
            tracker.last_observed_tokens = None;
        }
        let chosen_model = model.or_else(|| tracker.last_model.clone());
        let now = Utc::now().to_rfc3339();
        let raw = crate::context_report::unknown_raw(reason, &now, chosen_model.as_deref());
        normalize_run_context_data(&raw, &now)
    };
    send_context_envelope(events, host_id, run, RUN_CONTEXT_EVENT, data);
    crate::context_report::record_unknown_emitted(reason);
}

/// Emit a normalized `run.context`. Invalid raw payloads are downgraded by
/// normalization to `unknown{extraction_failed}`; duplicate facts are
/// suppressed host-side before the server sees them.
fn emit_context_raw(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    raw: JsonValue,
) {
    let now = Utc::now().to_rfc3339();
    let data = normalize_run_context_data(&raw, &now);
    let state = data
        .get("state")
        .and_then(JsonValue::as_str)
        .unwrap_or("unknown")
        .to_string();
    if state == "unknown" {
        let reason = data
            .get("reason")
            .and_then(JsonValue::as_str)
            .and_then(RunContextUnknownReason::parse)
            .unwrap_or(RunContextUnknownReason::ExtractionFailed);
        let model = data
            .get("model")
            .and_then(JsonValue::as_str)
            .map(|s| s.to_string());
        emit_context_unknown(events, host_id, run, reason, model);
        return;
    }
    let fingerprint = run_context_fingerprint(&data).unwrap_or_default();
    {
        let mut tracker = lock_context_tracker(run);
        if tracker.last_valid_fingerprint.as_deref() == Some(fingerprint.as_str()) {
            return;
        }
        tracker.last_valid_fingerprint = Some(fingerprint);
        tracker.last_unknown_reason = None;
        if let Some(used) = data.get("used_tokens").and_then(JsonValue::as_u64) {
            tracker.last_observed_tokens = Some(used);
        }
        if let Some(model) = data.get("model").and_then(JsonValue::as_str)
            && !model.is_empty()
        {
            tracker.last_model = Some(model.to_string());
        }
    }
    send_context_envelope(events, host_id, run, RUN_CONTEXT_EVENT, data);
    if state.as_str() == "estimate" {
        crate::context_report::record_estimate_emitted();
    } else {
        tracing::debug!(context_state = state.as_str(), "context snapshot emitted");
    }
}

fn note_model_change(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    model: Option<String>,
    force_switch: bool,
) {
    let Some(new_model) = model
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    else {
        return;
    };
    let changed = {
        let mut tracker = lock_context_tracker(run);
        let changed = match tracker.last_model.as_deref() {
            Some(prev) => prev != new_model,
            None => force_switch,
        };
        if tracker.last_model.as_deref() != Some(new_model.as_str()) {
            tracker.last_model = Some(new_model.clone());
        }
        if changed {
            tracker.last_observed_tokens = None;
        }
        changed
    };
    if changed {
        emit_context_unknown(
            events,
            host_id,
            run,
            RunContextUnknownReason::ModelChanged,
            Some(new_model),
        );
    }
}

fn emit_compaction_event(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    trigger: RunCompactionTrigger,
    tokens_before: Option<u64>,
    tokens_after: Option<u64>,
    turns_covered: Option<u64>,
) {
    let mut raw = json!({ "trigger": trigger.as_str() });
    if let Some(obj) = raw.as_object_mut() {
        if let Some(v) = tokens_before {
            obj.insert("tokens_before".to_string(), JsonValue::from(v));
        }
        if let Some(v) = tokens_after {
            obj.insert("tokens_after".to_string(), JsonValue::from(v));
        }
        if let Some(v) = turns_covered.filter(|v| *v > 0) {
            obj.insert("turns_covered".to_string(), JsonValue::from(v));
        }
    }
    let Ok(data) = normalize_run_compaction_data(&raw) else {
        tracing::debug!("run.compaction payload invalid; skipped");
        return;
    };
    {
        let mut tracker = lock_context_tracker(run);
        tracker.last_observed_tokens = tokens_after;
        tracker.last_valid_fingerprint = None;
    }
    send_context_envelope(events, host_id, run, RUN_COMPACTION_EVENT, data);
}

fn handle_compaction_started(run: &Run, payload: &JsonValue) {
    let trigger =
        crate::context_report::compaction_trigger_from_payload(payload, RunCompactionTrigger::Auto);
    let (before, _, _) = crate::context_report::compaction_fields_from_payload(payload);
    let mut tracker = lock_context_tracker(run);
    tracker.settled_without_end = false;
    if tracker.open_compaction.is_none() {
        let tokens_before = before.or(tracker.last_observed_tokens);
        tracker.open_compaction = Some(PendingCompaction {
            trigger: Some(trigger),
            tokens_before,
        });
    }
}

fn handle_compaction_ended(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    payload: &JsonValue,
) {
    let (ended_before, ended_after, turns) =
        crate::context_report::compaction_fields_from_payload(payload);
    let (pending, was_settled) = {
        let mut tracker = lock_context_tracker(run);
        let pending = tracker.open_compaction.take();
        let was_settled = tracker.settled_without_end;
        if pending.is_none() && was_settled {
            tracker.settled_without_end = false;
        }
        (pending, was_settled)
    };
    if pending.is_none() && was_settled {
        return;
    }
    let trigger = pending.as_ref().and_then(|p| p.trigger).unwrap_or_else(|| {
        crate::context_report::compaction_trigger_from_payload(payload, RunCompactionTrigger::Auto)
    });
    let tokens_before = ended_before.or_else(|| pending.and_then(|p| p.tokens_before));
    emit_compaction_event(
        events,
        host_id,
        run,
        trigger,
        tokens_before,
        ended_after,
        turns,
    );
    emit_context_unknown(
        events,
        host_id,
        run,
        RunContextUnknownReason::AfterCompaction,
        None,
    );
}

fn handle_legacy_compacted(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    payload: &JsonValue,
) {
    let (before, after, turns) = crate::context_report::compaction_fields_from_payload(payload);
    let trigger =
        crate::context_report::compaction_trigger_from_payload(payload, RunCompactionTrigger::Auto);
    let tokens_before = {
        let mut tracker = lock_context_tracker(run);
        tracker.open_compaction = None;
        tracker.settled_without_end = false;
        before.or(tracker.last_observed_tokens)
    };
    emit_compaction_event(events, host_id, run, trigger, tokens_before, after, turns);
    emit_context_unknown(
        events,
        host_id,
        run,
        RunContextUnknownReason::AfterCompaction,
        None,
    );
}

fn settle_open_compaction(events: &broadcast::Sender<WsEnvelope>, host_id: &str, run: &Run) {
    let pending = {
        let mut tracker = lock_context_tracker(run);
        tracker.open_compaction.take()
    };
    let Some(pending) = pending else {
        return;
    };
    emit_compaction_event(
        events,
        host_id,
        run,
        pending.trigger.unwrap_or(RunCompactionTrigger::Auto),
        pending.tokens_before,
        None,
        None,
    );
    {
        let mut tracker = lock_context_tracker(run);
        tracker.settled_without_end = true;
    }
    emit_context_unknown(
        events,
        host_id,
        run,
        RunContextUnknownReason::AfterCompaction,
        None,
    );
}

fn process_assistant_context_info(manager: &RunManager, run: &Run, info: &JsonValue) {
    if info.get("role").and_then(JsonValue::as_str) != Some("assistant") {
        return;
    }
    let model = crate::context_report::model_key_from_info(info);
    note_model_change(&manager.events, &manager.host_id, run, model.clone(), false);
    match crate::context_report::context_from_assistant_info(info) {
        Ok(Some(ctx)) => {
            // OpenCode emits `message.updated` while an assistant message is
            // still being created, with all token counters zero and no
            // completion marker yet. Do not flash a bogus `estimate 0`; wait
            // for the completed update (or a later catch-up snapshot).
            let completed = info.get("time").and_then(|t| t.get("completed")).is_some()
                || info.get("finish").is_some()
                || info.get("error").is_some();
            if ctx.used_tokens == 0 && !completed {
                return;
            }
            note_model_change(
                &manager.events,
                &manager.host_id,
                run,
                ctx.model.clone(),
                false,
            );
            let now = Utc::now().to_rfc3339();
            emit_context_raw(&manager.events, &manager.host_id, run, ctx.to_raw(&now));
        }
        Ok(None) => {}
        Err(_) => {
            crate::context_report::record_invalid_provider_payload();
            emit_context_unknown(
                &manager.events,
                &manager.host_id,
                run,
                RunContextUnknownReason::ExtractionFailed,
                model,
            );
        }
    }
}

fn emit_run_metadata(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    data: JsonValue,
) {
    let mut env = WsEnvelope::new("run.metadata", data);
    env.host_id = Some(host_id.to_string());
    env.run_id = Some(run.run_id.clone());
    env.seq = Some(run.next_seq());
    let _ = events.send(env);
}

async fn finalize_serve_run_exit(
    runs: Arc<RwLock<HashMap<String, Arc<Run>>>>,
    events: broadcast::Sender<WsEnvelope>,
    host_id: String,
    run: Arc<Run>,
    exit_code: i64,
) {
    let removed = {
        let mut runs = runs.write().await;
        runs.remove(&run.run_id).is_some()
    };
    if !removed {
        return;
    }

    if let Ok(guard) = run.serve_sse_abort.lock()
        && let Some(handle) = guard.as_ref()
    {
        handle.abort();
    }

    settle_open_compaction(&events, &host_id, &run);

    let mut env = WsEnvelope::new("run.exited", json!({ "exit_code": exit_code }));
    env.host_id = Some(host_id);
    env.run_id = Some(run.run_id.clone());
    env.seq = Some(run.next_seq());
    let _ = events.send(env);
}

#[derive(Default)]
struct ServePumpState {
    roles: HashMap<String, String>,
    emitted_parts: HashSet<String>,
    streamed_parts: HashSet<String>,
    called_tools: HashSet<String>,
    last_todos: Option<String>,
}

fn serve_stop_error_text(op: &str, err: &anyhow::Error) -> String {
    format!("opencode {op} failed: {err:#}")
}

fn serve_emit_output(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    stream: &str,
    text: String,
) {
    if text.is_empty() {
        return;
    }
    let mut env = WsEnvelope::new("run.output", json!({ "stream": stream, "text": text }));
    env.host_id = Some(host_id.to_string());
    env.run_id = Some(run.run_id.clone());
    env.seq = Some(run.next_seq());
    let _ = events.send(env);
}

fn serve_emit_todos_if_changed(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    state: &mut ServePumpState,
    todos: Vec<JsonValue>,
) {
    let signature = serde_json::to_string(&todos).unwrap_or_default();
    if state.last_todos.as_deref() == Some(signature.as_str()) {
        return;
    }
    state.last_todos = Some(signature);
    let mut env = WsEnvelope::new("run.todo", json!({ "todos": todos }));
    env.host_id = Some(host_id.to_string());
    env.run_id = Some(run.run_id.clone());
    env.seq = Some(run.next_seq());
    let _ = events.send(env);
}

fn emit_tool_call_with_actor(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    actor: &str,
    request_id: &str,
    tool: &str,
    args: JsonValue,
) {
    let mut call = WsEnvelope::new(
        "tool.call",
        json!({
            "request_id": request_id,
            "tool": tool,
            "actor": actor,
            "args": args
        }),
    );
    call.host_id = Some(host_id.to_string());
    call.run_id = Some(run.run_id.clone());
    call.seq = Some(run.next_seq());
    let _ = events.send(call);
}

fn serve_emit_tool_call(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    request_id: &str,
    tool: &str,
    args: JsonValue,
) {
    emit_tool_call_with_actor(events, host_id, run, "opencode", request_id, tool, args);
}

fn emit_tool_result_with_actor(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    actor: &str,
    request_id: &str,
    tool: &str,
    ok: bool,
    payload: JsonValue,
) {
    let mut data = serde_json::Map::new();
    data.insert("request_id".to_string(), json!(request_id));
    data.insert("tool".to_string(), json!(tool));
    data.insert("actor".to_string(), json!(actor));
    data.insert("ok".to_string(), json!(ok));
    if ok {
        data.insert("result".to_string(), payload);
    } else {
        data.insert(
            "error".to_string(),
            payload.as_str().map(|s| json!(s)).unwrap_or(payload),
        );
    }
    let mut result = WsEnvelope::new("tool.result", JsonValue::Object(data));
    result.host_id = Some(host_id.to_string());
    result.run_id = Some(run.run_id.clone());
    result.seq = Some(run.next_seq());
    let _ = events.send(result);
}

fn serve_emit_tool_result(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    run: &Run,
    request_id: &str,
    tool: &str,
    ok: bool,
    payload: JsonValue,
) {
    emit_tool_result_with_actor(
        events, host_id, run, "opencode", request_id, tool, ok, payload,
    );
}

#[derive(Debug, PartialEq)]
enum ServeToolTransition {
    Call { call_id: String, tool: String },
    ResultOk { call_id: String, tool: String },
    ResultErr { call_id: String, tool: String },
}

fn serve_tool_part_id(part: &JsonValue) -> String {
    part.get("callID")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| part.get("id").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string()
}

fn serve_tool_part_tool(part: &JsonValue) -> String {
    part.get("tool")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("unknown")
        .to_string()
}

fn serve_tool_transitions(part: &JsonValue, already_called: bool) -> Vec<ServeToolTransition> {
    if part.get("type").and_then(|v| v.as_str()) != Some("tool") {
        return Vec::new();
    }
    let call_id = serve_tool_part_id(part);
    if call_id.is_empty() {
        return Vec::new();
    }
    let tool = serve_tool_part_tool(part);
    let status = part
        .get("state")
        .and_then(|s| s.get("status"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let mut out = Vec::new();
    if !already_called {
        out.push(ServeToolTransition::Call {
            call_id: call_id.clone(),
            tool: tool.clone(),
        });
    }
    match status {
        "completed" => out.push(ServeToolTransition::ResultOk { call_id, tool }),
        "error" => out.push(ServeToolTransition::ResultErr { call_id, tool }),
        _ => {}
    }
    out
}

fn serve_tool_input(part: &JsonValue, redactor: &Redactor) -> JsonValue {
    let input = part
        .get("state")
        .and_then(|s| s.get("input"))
        .cloned()
        .unwrap_or(JsonValue::Null);
    redact_json_with(redactor, &input)
}

fn redact_json_with(redactor: &Redactor, v: &JsonValue) -> JsonValue {
    fn walk(redactor: &Redactor, v: &JsonValue) -> JsonValue {
        match v {
            JsonValue::String(s) => JsonValue::String(redactor.redact(s).text_redacted),
            JsonValue::Array(arr) => {
                JsonValue::Array(arr.iter().map(|x| walk(redactor, x)).collect())
            }
            JsonValue::Object(map) => JsonValue::Object(
                map.iter()
                    .map(|(k, val)| (k.clone(), walk(redactor, val)))
                    .collect(),
            ),
            _ => v.clone(),
        }
    }
    walk(redactor, v)
}

fn serve_emit_unseen_part(
    events: &broadcast::Sender<WsEnvelope>,
    host_id: &str,
    redactor: &Redactor,
    run: &Run,
    state: &mut ServePumpState,
    role: &str,
    part: &JsonValue,
) {
    let part_id = part
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if part_id.is_empty() || state.emitted_parts.contains(&part_id) {
        return;
    }
    match part.get("type").and_then(|v| v.as_str()) {
        Some("text") => {
            if state.streamed_parts.contains(&part_id) {
                state.emitted_parts.insert(part_id);
                return;
            }
            if role == "user" {
                return;
            }
            let text = part.get("text").and_then(|v| v.as_str()).unwrap_or("");
            if text.trim().is_empty() {
                return;
            }
            serve_emit_output(events, host_id, run, "stdout", text.to_string());
            state.emitted_parts.insert(part_id);
        }
        Some("tool") => {
            let called = state.called_tools.contains(&part_id);
            for t in serve_tool_transitions(part, called) {
                match t {
                    ServeToolTransition::Call { call_id, tool } => {
                        serve_emit_tool_call(
                            events,
                            host_id,
                            run,
                            &call_id,
                            &tool,
                            serve_tool_input(part, redactor),
                        );
                        state.called_tools.insert(part_id.clone());
                    }
                    ServeToolTransition::ResultOk { call_id, tool } => {
                        let title = part
                            .get("state")
                            .and_then(|s| s.get("title"))
                            .cloned()
                            .unwrap_or(JsonValue::Null);
                        let output = part
                            .get("state")
                            .and_then(|s| s.get("output"))
                            .cloned()
                            .unwrap_or(JsonValue::Null);
                        serve_emit_tool_result(
                            events,
                            host_id,
                            run,
                            &call_id,
                            &tool,
                            true,
                            json!({
                                "title": redact_json_with(redactor, &title),
                                "output": redact_json_with(redactor, &output),
                            }),
                        );
                        state.emitted_parts.insert(part_id.clone());
                    }
                    ServeToolTransition::ResultErr { call_id, tool } => {
                        let error = part
                            .get("state")
                            .and_then(|s| s.get("error"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("tool failed")
                            .to_string();
                        serve_emit_tool_result(
                            events,
                            host_id,
                            run,
                            &call_id,
                            &tool,
                            false,
                            json!(error),
                        );
                        state.emitted_parts.insert(part_id.clone());
                    }
                }
            }
        }
        _ => {}
    }
}

async fn serve_catch_up(manager: &RunManager, run: &Arc<Run>, state: &mut ServePumpState) {
    let _guard = run.opencode_call_lock.lock().await;
    let session_id = run.opencode_session_id.lock().ok().and_then(|v| v.clone());
    let endpoint = crate::opencode_serve::global().endpoint().await;
    let (Some(session_id), Some(endpoint)) = (session_id, endpoint) else {
        return;
    };
    let Ok(messages) =
        crate::opencode_serve::fetch_context_messages(&endpoint, &session_id, Some(&run.cwd)).await
    else {
        return;
    };
    for msg in &messages {
        let role = msg
            .info
            .get("role")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if let Some(mid) = msg.info.get("id").and_then(|v| v.as_str())
            && !mid.is_empty()
        {
            state.roles.insert(mid.to_string(), role.clone());
        }
        for part in &msg.parts {
            serve_emit_unseen_part(
                &manager.events,
                &manager.host_id,
                &manager.redactor,
                run,
                state,
                &role,
                part,
            );
        }
    }
    if let Ok(raw_todos) = crate::opencode_serve::fetch_todos(&endpoint, &session_id).await {
        let todos = crate::opencode_serve::normalize_todos(&JsonValue::Array(raw_todos));
        serve_emit_todos_if_changed(&manager.events, &manager.host_id, run, state, todos);
    }
    match crate::context_report::latest_context_from_messages(&messages) {
        crate::context_report::LatestExtraction::Extracted(ctx) => {
            note_model_change(
                &manager.events,
                &manager.host_id,
                run,
                ctx.model.clone(),
                false,
            );
            let now = Utc::now().to_rfc3339();
            emit_context_raw(&manager.events, &manager.host_id, run, ctx.to_raw(&now));
        }
        crate::context_report::LatestExtraction::Invalid => {
            crate::context_report::record_invalid_provider_payload();
            emit_context_unknown(
                &manager.events,
                &manager.host_id,
                run,
                RunContextUnknownReason::ExtractionFailed,
                None,
            );
        }
        crate::context_report::LatestExtraction::NoAssistant => {}
    }
}

async fn ensure_serve_session(manager: &RunManager, run: &Arc<Run>) -> anyhow::Result<String> {
    if let Some(sid) = run.opencode_session_id.lock().ok().and_then(|v| v.clone())
        && let Some(ep) = crate::opencode_serve::global().endpoint().await
        && crate::opencode_serve::get_session(&ep, &sid).await.is_ok()
    {
        return Ok(sid);
    }
    let ep = crate::opencode_serve::global()
        .endpoint()
        .await
        .context("opencode serve not running")?;
    let sid = crate::opencode_serve::create_session(
        &ep,
        &run.cwd,
        &run.run_id,
        run.opencode_model.as_deref(),
    )
    .await?;
    if let Ok(mut cur) = run.opencode_session_id.lock() {
        *cur = Some(sid.clone());
    }
    emit_run_metadata(
        &manager.events,
        &manager.host_id,
        run,
        json!({
            "tool": "opencode",
            "mode": "serve",
            "opencode_session_id": sid,
        }),
    );
    Ok(sid)
}

async fn serve_send_prompt(manager: RunManager, run: Arc<Run>, prompt: String) {
    // W4: concurrent prompts serialize behind this lock and rely on serve-side
    // queueing (no interrupt-previous like the old one-shot SIGINT path).
    let _guard = run.opencode_call_lock.lock().await;
    for attempt in 0..2 {
        let session_id = run.opencode_session_id.lock().ok().and_then(|v| v.clone());
        let session_id = match session_id {
            Some(sid) => sid,
            None => match ensure_serve_session(&manager, &run).await {
                Ok(sid) => sid,
                Err(e) => {
                    serve_emit_output(
                        &manager.events,
                        &manager.host_id,
                        &run,
                        "stderr",
                        format!("opencode serve session unavailable: {e:#}"),
                    );
                    return;
                }
            },
        };
        let Some(ep) = crate::opencode_serve::global().endpoint().await else {
            serve_emit_output(
                &manager.events,
                &manager.host_id,
                &run,
                "stderr",
                "opencode serve not running".to_string(),
            );
            return;
        };
        match crate::opencode_serve::prompt_async(&ep, &session_id, &run.cwd, &prompt).await {
            Ok(()) => {
                tracing::debug!(run_id=%run.run_id, "serve prompt_async accepted");
                return;
            }
            Err(e) => {
                let msg = format!("{e:#}");
                if msg.contains("404") && attempt == 0 {
                    if let Ok(mut cur) = run.opencode_session_id.lock() {
                        *cur = None;
                    }
                    continue;
                }
                serve_emit_output(
                    &manager.events,
                    &manager.host_id,
                    &run,
                    "stderr",
                    format!("opencode prompt failed: {e:#}"),
                );
                return;
            }
        }
    }
}

async fn map_serve_event(
    manager: &RunManager,
    run: &Arc<Run>,
    state: &mut ServePumpState,
    ev: &crate::opencode_serve::ServeEvent,
) {
    let our_session = run
        .opencode_session_id
        .lock()
        .ok()
        .and_then(|v| v.clone())
        .unwrap_or_default();
    if let Some(sid) = ev
        .payload
        .get("sessionID")
        .or_else(|| ev.payload.get("session_id"))
        .or_else(|| ev.payload.get("info").and_then(|i| i.get("sessionID")))
        .and_then(|v| v.as_str())
        && !our_session.is_empty()
        && sid != our_session
    {
        return;
    }
    match ev.etype.as_str() {
        "message.updated" => {
            let info = ev.payload.get("info").cloned().unwrap_or(JsonValue::Null);
            if let (Some(mid), Some(role)) = (
                info.get("id").and_then(|v| v.as_str()),
                info.get("role").and_then(|v| v.as_str()),
            ) && !mid.is_empty()
            {
                state.roles.insert(mid.to_string(), role.to_string());
            }
            process_assistant_context_info(manager, run, &info);
        }
        "message.part.delta" => {
            if ev.payload.get("field").and_then(|v| v.as_str()) != Some("text") {
                return;
            }
            let delta = ev
                .payload
                .get("delta")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if delta.is_empty() {
                return;
            }
            let part_id = ev
                .payload
                .get("partID")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let role = ev
                .payload
                .get("messageID")
                .and_then(|v| v.as_str())
                .and_then(|mid| state.roles.get(mid))
                .map(|s| s.as_str())
                .unwrap_or("");
            if role == "user" {
                return;
            }
            serve_emit_output(
                &manager.events,
                &manager.host_id,
                run,
                "stdout",
                delta.to_string(),
            );
            if !part_id.is_empty() {
                state.streamed_parts.insert(part_id.to_string());
            }
        }
        "message.part.updated" => {
            let part = ev.payload.get("part").cloned().unwrap_or(JsonValue::Null);
            let role = part
                .get("messageID")
                .and_then(|v| v.as_str())
                .and_then(|mid| state.roles.get(mid).cloned())
                .unwrap_or_default();
            serve_emit_unseen_part(
                &manager.events,
                &manager.host_id,
                &manager.redactor,
                run,
                state,
                &role,
                &part,
            );
        }
        "session.status" => {
            let status_type = ev
                .payload
                .get("status")
                .and_then(|s| s.get("type"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if status_type == "idle" {
                settle_open_compaction(&manager.events, &manager.host_id, run);
                serve_catch_up(manager, run, state).await;
            }
        }
        "session.idle" => {
            settle_open_compaction(&manager.events, &manager.host_id, run);
            serve_catch_up(manager, run, state).await;
        }
        "session.next.model.switched" | "session.model.switched" | "session.next.model.changed" => {
            let model = crate::context_report::model_key_from_payload(&ev.payload);
            note_model_change(&manager.events, &manager.host_id, run, model, true);
        }
        "session.next.compaction.started" | "session.compaction.started" => {
            handle_compaction_started(run, &ev.payload);
        }
        "session.next.compaction.ended" | "session.compaction.ended" => {
            handle_compaction_ended(&manager.events, &manager.host_id, run, &ev.payload);
        }
        "session.compacted" => {
            handle_legacy_compacted(&manager.events, &manager.host_id, run, &ev.payload);
        }
        "session.error" => {
            let error = ev.payload.get("error").cloned().unwrap_or(JsonValue::Null);
            serve_emit_output(
                &manager.events,
                &manager.host_id,
                run,
                "stderr",
                format!("opencode error: {error}"),
            );
        }
        "permission.asked" | "permission.v2.asked" => {
            map_serve_permission(manager, run, state, ev).await;
        }
        "todo.updated" => {
            if let Some(raw) = ev.payload.get("todos") {
                let todos = crate::opencode_serve::normalize_todos(raw);
                serve_emit_todos_if_changed(&manager.events, &manager.host_id, run, state, todos);
            }
        }
        _ => {}
    }
}

fn serve_permission_summary(payload: &JsonValue, v2: bool) -> (String, JsonValue) {
    if v2 {
        let action = payload
            .get("action")
            .and_then(|v| v.as_str())
            .unwrap_or("permission");
        let resources = payload
            .get("resources")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let detail = resources
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        (
            action.to_string(),
            json!({ "resources": resources, "detail": detail }),
        )
    } else {
        let permission = payload
            .get("permission")
            .and_then(|v| v.as_str())
            .unwrap_or("permission");
        let patterns = payload
            .get("patterns")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let detail = patterns
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        (
            permission.to_string(),
            json!({ "patterns": patterns, "detail": detail }),
        )
    }
}

async fn map_serve_permission(
    manager: &RunManager,
    run: &Arc<Run>,
    _state: &mut ServePumpState,
    ev: &crate::opencode_serve::ServeEvent,
) {
    let v2 = ev.etype == "permission.v2.asked";
    let session_id = ev
        .payload
        .get("sessionID")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if session_id.is_empty() {
        return;
    }
    let permission_id = ev
        .payload
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if permission_id.is_empty() {
        return;
    }
    {
        let pending = run.pending_permission.lock().await;
        if let Some(cur) = pending.as_ref()
            && let Some(sp) = cur.serve_permission.as_ref()
            && sp.permission_id == permission_id
        {
            return;
        }
    }
    let (name, args) = serve_permission_summary(&ev.payload, v2);
    let args_redacted = manager.redact_json_value(&args);
    let detail = args_redacted
        .get("detail")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let mut prompt = if detail.trim().is_empty() {
        format!("opencode 请求授权：{name}")
    } else {
        format!("opencode 请求授权：{name} {detail}")
    };
    prompt = prompt.chars().take(300).collect();
    let request_id = uuid::Uuid::new_v4().to_string();

    {
        let mut pending = run.pending_permission.lock().await;
        *pending = Some(PendingPermission {
            request_id: request_id.clone(),
            reason: "permission".to_string(),
            prompt: prompt.clone(),
            approve_text: String::new(),
            deny_text: String::new(),
            rpc_request_id: None,
            serve_permission: Some(ServePermissionRequest {
                session_id: session_id.clone(),
                permission_id: permission_id.clone(),
            }),
            actions: Some(default_permission_actions()),
        });
    }
    {
        let mut awaiting = run.awaiting_input.lock().await;
        *awaiting = true;
    }

    let mut pr = WsEnvelope::new(
        "run.permission_requested",
        json!({
            "request_id": request_id,
            "reason": "permission",
            "prompt": prompt,
            "op_tool": name,
            "op_args": args_redacted,
            "approve_text": "",
            "deny_text": "",
            "actions": permission_actions_json(&default_permission_actions())
        }),
    );
    pr.host_id = Some(manager.host_id.clone());
    pr.run_id = Some(run.run_id.clone());
    pr.seq = Some(run.next_seq());
    let _ = manager.events.send(pr);

    let mut p = WsEnvelope::new(
        "run.awaiting_input",
        json!({
            "reason": "permission",
            "prompt": prompt,
            "request_id": request_id
        }),
    );
    p.host_id = Some(manager.host_id.clone());
    p.run_id = Some(run.run_id.clone());
    p.seq = Some(run.next_seq());
    let _ = manager.events.send(p);
}

async fn resume_serve_session(manager: &RunManager, run: &Arc<Run>, state: &mut ServePumpState) {
    let sid = run.opencode_session_id.lock().ok().and_then(|v| v.clone());
    let live = match (&sid, crate::opencode_serve::global().endpoint().await) {
        (Some(sid), Some(ep)) => crate::opencode_serve::get_session(&ep, sid).await.is_ok(),
        _ => false,
    };
    if live {
        serve_catch_up(manager, run, state).await;
        return;
    }
    match ensure_serve_session(manager, run).await {
        Ok(_) => serve_catch_up(manager, run, state).await,
        Err(e) => serve_emit_output(
            &manager.events,
            &manager.host_id,
            run,
            "stderr",
            format!("opencode serve resume failed: {e:#}"),
        ),
    }
}

#[derive(Default)]
struct PiPumpState {
    last_message_role: Option<String>,
    streamed_assistant: bool,
    called_tools: HashSet<String>,
}

fn pi_handle(run: &Run) -> Option<crate::pi_rpc::PiRpcHandle> {
    run.pi
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|state| state.handle.clone()))
}

fn pi_catch_up_context(events: &broadcast::Sender<WsEnvelope>, host_id: &str, run: &Run) {
    let (session_file, stored_model, context_window) = run
        .pi
        .lock()
        .ok()
        .and_then(|guard| {
            guard.as_ref().map(|state| {
                (
                    state.session_file.clone(),
                    state.model.clone(),
                    state.context_window,
                )
            })
        })
        .unwrap_or((None, None, None));
    let Some(path) = session_file else {
        return;
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return;
    };
    for line in raw.lines().rev() {
        let Ok(entry) = serde_json::from_str::<JsonValue>(line) else {
            continue;
        };
        if entry.get("type").and_then(JsonValue::as_str) != Some("message") {
            continue;
        }
        let Some(message) = entry.get("message") else {
            continue;
        };
        if crate::pi_rpc::message_role(message) != Some("assistant") {
            continue;
        }
        if message.get("stopReason").and_then(JsonValue::as_str) == Some("aborted") {
            continue;
        }
        let Some(used) = crate::pi_rpc::message_usage_tokens(message) else {
            continue;
        };
        if used == 0 {
            continue;
        }
        let model = crate::pi_rpc::model_key_from_pi_message(message).or(stored_model.clone());
        note_model_change(events, host_id, run, model.clone(), false);
        let ctx = crate::context_report::LatestContext {
            used_tokens: used,
            window_tokens: context_window,
            model,
        };
        let now = Utc::now().to_rfc3339();
        emit_context_raw(events, host_id, run, ctx.to_raw(&now));
        return;
    }
}

async fn pi_send_prompt(
    events: broadcast::Sender<WsEnvelope>,
    host_id: String,
    run: Arc<Run>,
    prompt: String,
) {
    let Some(handle) = pi_handle(&run) else {
        serve_emit_output(
            &events,
            &host_id,
            &run,
            "stderr",
            "pi runtime unavailable".to_string(),
        );
        return;
    };
    match handle
        .request(
            json!({ "type": "prompt", "message": prompt }),
            Duration::from_secs(60),
        )
        .await
    {
        Ok(resp) => match crate::pi_rpc::response_data(&resp) {
            Ok(data) => {
                tracing::debug!(
                    run_id = %run.run_id,
                    disposition = ?data.get("disposition"),
                    "pi prompt accepted"
                );
            }
            Err(e) => {
                serve_emit_output(
                    &events,
                    &host_id,
                    &run,
                    "stderr",
                    format!("pi prompt failed: {e:#}"),
                );
            }
        },
        Err(e) => {
            serve_emit_output(
                &events,
                &host_id,
                &run,
                "stderr",
                format!("pi prompt failed: {e:#}"),
            );
        }
    }
}

async fn map_pi_event(
    manager: &RunManager,
    run: &Arc<Run>,
    state: &mut PiPumpState,
    rec: &JsonValue,
) {
    let etype = rec.get("type").and_then(JsonValue::as_str).unwrap_or("");
    match etype {
        "message_start" => {
            if let Some(message) = rec.get("message") {
                state.last_message_role = crate::pi_rpc::message_role(message).map(str::to_string);
                if state.last_message_role.as_deref() == Some("assistant") {
                    state.streamed_assistant = false;
                }
            }
        }
        "message_update" => {
            if matches!(
                state.last_message_role.as_deref(),
                Some("user") | Some("toolResult")
            ) {
                return;
            }
            let Some(ev) = rec.get("assistantMessageEvent") else {
                return;
            };
            match ev.get("type").and_then(JsonValue::as_str).unwrap_or("") {
                "text_delta" => {
                    let delta = ev.get("delta").and_then(JsonValue::as_str).unwrap_or("");
                    if !delta.is_empty() {
                        state.streamed_assistant = true;
                        serve_emit_output(
                            &manager.events,
                            &manager.host_id,
                            run,
                            "stdout",
                            delta.to_string(),
                        );
                    }
                }
                "error" => {
                    let reason = ev
                        .get("reason")
                        .or_else(|| ev.get("error"))
                        .map(|v| {
                            v.as_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| v.to_string())
                        })
                        .unwrap_or_else(|| "provider stream error".to_string());
                    serve_emit_output(
                        &manager.events,
                        &manager.host_id,
                        run,
                        "stderr",
                        format!("pi: {reason}"),
                    );
                }
                _ => {}
            }
        }
        "message_end" => {
            let Some(message) = rec.get("message") else {
                return;
            };
            let role = crate::pi_rpc::message_role(message).unwrap_or("");
            state.last_message_role = if role.is_empty() {
                None
            } else {
                Some(role.to_string())
            };
            if role != "assistant" {
                return;
            }
            if !state.streamed_assistant {
                let text = crate::pi_rpc::extract_text_blocks(
                    message.get("content").unwrap_or(&JsonValue::Null),
                );
                if !text.is_empty() {
                    serve_emit_output(&manager.events, &manager.host_id, run, "stdout", text);
                }
            }
            state.streamed_assistant = false;
            if let Some(err) = crate::pi_rpc::assistant_error_text(message) {
                serve_emit_output(
                    &manager.events,
                    &manager.host_id,
                    run,
                    "stderr",
                    format!("pi: {err}"),
                );
            }
            let stop = message
                .get("stopReason")
                .and_then(JsonValue::as_str)
                .unwrap_or("");
            if stop == "aborted" {
                return;
            }
            let Some(used) = crate::pi_rpc::message_usage_tokens(message) else {
                return;
            };
            if used == 0 {
                return;
            }
            let message_model = crate::pi_rpc::model_key_from_pi_message(message);
            let (stored_model, context_window) = run
                .pi
                .lock()
                .ok()
                .and_then(|mut guard| {
                    guard.as_mut().map(|st| {
                        if let Some(model) = message_model.clone() {
                            st.model = Some(model.clone());
                        }
                        (st.model.clone(), st.context_window)
                    })
                })
                .unwrap_or((message_model.clone(), None));
            let model = message_model.or(stored_model);
            note_model_change(&manager.events, &manager.host_id, run, model.clone(), false);
            let ctx = crate::context_report::LatestContext {
                used_tokens: used,
                window_tokens: context_window,
                model,
            };
            let now = Utc::now().to_rfc3339();
            emit_context_raw(&manager.events, &manager.host_id, run, ctx.to_raw(&now));
        }
        "tool_execution_start" => {
            let call_id = rec
                .get("toolCallId")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_string();
            if call_id.is_empty() || !state.called_tools.insert(call_id.clone()) {
                return;
            }
            let tool = rec
                .get("toolName")
                .and_then(JsonValue::as_str)
                .unwrap_or("unknown");
            let args = manager.redact_json_value(rec.get("args").unwrap_or(&JsonValue::Null));
            emit_tool_call_with_actor(
                &manager.events,
                &manager.host_id,
                run,
                "pi",
                &call_id,
                tool,
                args,
            );
        }
        "tool_execution_end" => {
            let call_id = rec
                .get("toolCallId")
                .and_then(JsonValue::as_str)
                .unwrap_or("");
            if call_id.is_empty() {
                return;
            }
            let tool = rec
                .get("toolName")
                .and_then(JsonValue::as_str)
                .unwrap_or("unknown");
            let ok = rec.get("isError").and_then(JsonValue::as_bool) != Some(true);
            let result = rec.get("result").cloned().unwrap_or(JsonValue::Null);
            if ok {
                let payload = manager.redact_json_value(&result);
                emit_tool_result_with_actor(
                    &manager.events,
                    &manager.host_id,
                    run,
                    "pi",
                    call_id,
                    tool,
                    true,
                    payload,
                );
            } else {
                let mut text = crate::pi_rpc::extract_text_blocks(
                    result.get("content").unwrap_or(&JsonValue::Null),
                );
                if text.trim().is_empty() {
                    text = result
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| result.to_string());
                }
                let redacted = manager.redact_json_value(&json!(text));
                emit_tool_result_with_actor(
                    &manager.events,
                    &manager.host_id,
                    run,
                    "pi",
                    call_id,
                    tool,
                    false,
                    redacted,
                );
            }
        }
        "compaction_start" => {
            handle_compaction_started(run, rec);
        }
        "compaction_end" => {
            let mut payload = rec.clone();
            if let Some(result) = rec.get("result")
                && let Some(obj) = payload.as_object_mut()
            {
                if let Some(v) = result.get("tokensBefore").cloned() {
                    obj.insert("tokens_before".to_string(), v);
                }
                if let Some(v) = result.get("estimatedTokensAfter").cloned() {
                    obj.insert("tokens_after".to_string(), v);
                }
            }
            handle_compaction_ended(&manager.events, &manager.host_id, run, &payload);
            if let Some(err) = rec
                .get("errorMessage")
                .and_then(JsonValue::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                serve_emit_output(
                    &manager.events,
                    &manager.host_id,
                    run,
                    "stderr",
                    format!("pi compaction error: {err}"),
                );
            }
        }
        "agent_settled" => {
            settle_open_compaction(&manager.events, &manager.host_id, run);
        }
        "extension_ui_request" => {
            let method = rec.get("method").and_then(JsonValue::as_str).unwrap_or("");
            if !crate::pi_rpc::extension_dialog_method(method) {
                return;
            }
            let id = rec.get("id").and_then(JsonValue::as_str).unwrap_or("");
            if id.is_empty() {
                return;
            }
            if let Some(handle) = pi_handle(run) {
                let _ = handle.respond_extension(id, json!({ "cancelled": true }));
                serve_emit_output(
                    &manager.events,
                    &manager.host_id,
                    run,
                    "stderr",
                    format!("pi extension dialog `{method}` auto-cancelled"),
                );
            }
        }
        _ => {}
    }
}

async fn finalize_pi_run_exit(
    runs: Arc<RwLock<HashMap<String, Arc<Run>>>>,
    events: broadcast::Sender<WsEnvelope>,
    host_id: String,
    run: Arc<Run>,
    exit_code: i64,
    abort_pump: bool,
) {
    let removed = {
        let mut runs = runs.write().await;
        runs.remove(&run.run_id).is_some()
    };
    if !removed {
        return;
    }
    let pump_abort = run
        .pi
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
        .and_then(|state| state.pump_abort);
    if abort_pump && let Some(handle) = pump_abort {
        handle.abort();
    }

    settle_open_compaction(&events, &host_id, &run);

    let mut env = WsEnvelope::new("run.exited", json!({ "exit_code": exit_code }));
    env.host_id = Some(host_id);
    env.run_id = Some(run.run_id.clone());
    env.seq = Some(run.next_seq());
    let _ = events.send(env);
}

async fn pump_pi_events(
    manager: RunManager,
    run_id: String,
    mut events_rx: tokio::sync::mpsc::UnboundedReceiver<JsonValue>,
    exit_rx: oneshot::Receiver<i32>,
) {
    let Some(run) = ({
        let runs = manager.runs.read().await;
        runs.get(&run_id).cloned()
    }) else {
        return;
    };
    let mut state = PiPumpState::default();
    while let Some(rec) = events_rx.recv().await {
        if !manager.runs.read().await.contains_key(&run_id) {
            return;
        }
        map_pi_event(&manager, &run, &mut state, &rec).await;
    }
    let exit_code = match tokio::time::timeout(Duration::from_secs(2), exit_rx).await {
        Ok(Ok(code)) => code as i64,
        _ => 1,
    };
    finalize_pi_run_exit(
        manager.runs.clone(),
        manager.events.clone(),
        manager.host_id.clone(),
        run,
        exit_code,
        false,
    )
    .await;
}

async fn pump_serve_events(manager: RunManager, run_id: String) {
    let mut state = ServePumpState::default();
    let mut backoff_ms: u64 = 500;
    let mut last_generation: Option<u64> = None;
    loop {
        let run = {
            let runs = manager.runs.read().await;
            runs.get(&run_id).cloned()
        };
        let Some(run) = run else { break };
        if !run.opencode_serve {
            break;
        }
        let endpoint = crate::opencode_serve::global().endpoint().await;
        let Some(endpoint) = endpoint else {
            tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
            backoff_ms = (backoff_ms * 2).min(10_000);
            continue;
        };
        match crate::opencode_serve::open_sse(&endpoint, &run.cwd).await {
            Ok(mut conn) => {
                backoff_ms = 500;
                tracing::debug!(run_id=%run_id, generation=endpoint.generation, "serve sse connected");
                if last_generation.is_some() && last_generation != Some(endpoint.generation) {
                    emit_context_unknown(
                        &manager.events,
                        &manager.host_id,
                        &run,
                        RunContextUnknownReason::ExtractionFailed,
                        None,
                    );
                    emit_run_metadata(
                        &manager.events,
                        &manager.host_id,
                        &run,
                        json!({ "tool": "opencode", "mode": "serve", "serve_restarted": true }),
                    );
                }
                last_generation = Some(endpoint.generation);
                resume_serve_session(&manager, &run, &mut state).await;
                loop {
                    if !manager.runs.read().await.contains_key(&run_id) {
                        return;
                    }
                    match conn.next_event().await {
                        None => break,
                        Some(Err(e)) => {
                            tracing::warn!(error=%e, run_id=%run_id, "serve sse error; reconnecting");
                            break;
                        }
                        Some(Ok(ev)) => map_serve_event(&manager, &run, &mut state, &ev).await,
                    }
                }
            }
            Err(e) => {
                tracing::warn!(error=%e, run_id=%run_id, "serve sse connect failed; retrying");
                tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                backoff_ms = (backoff_ms * 2).min(10_000);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CodexModeSetting {
    Tui,
    Structured,
    Auto,
}

fn codex_mode_setting() -> CodexModeSetting {
    let v = std::env::var("RELAY_CODEX_MODE")
        .ok()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match v.as_str() {
        "tui" | "pty" => CodexModeSetting::Tui,
        "auto" => CodexModeSetting::Auto,
        "structured" | "mcp" => CodexModeSetting::Structured,
        _ => CodexModeSetting::Tui,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpencodeModeSetting {
    Serve,
    Tui,
}

fn opencode_mode_setting() -> OpencodeModeSetting {
    let v = std::env::var("RELAY_OPENCODE_MODE")
        .ok()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match v.as_str() {
        "tui" | "pty" => OpencodeModeSetting::Tui,
        // `structured`/`json` are kept as aliases for the serve-backed
        // structured path; the one-shot `opencode run` spawn was removed.
        _ => OpencodeModeSetting::Serve,
    }
}

fn codex_probe_timeout() -> Duration {
    let ms = std::env::var("RELAY_CODEX_PROBE_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(5_000);
    Duration::from_millis(ms.clamp(250, 60_000))
}

fn pty_output_flush_interval() -> Duration {
    let ms = std::env::var("RELAY_PTY_OUTPUT_FLUSH_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(120);
    Duration::from_millis(ms.clamp(20, 2_000))
}

fn pty_output_max_bytes() -> usize {
    let v = std::env::var("RELAY_PTY_OUTPUT_MAX_BYTES")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(16 * 1024);
    v.clamp(1024, 1024 * 1024)
}

async fn codex_rpc_request(
    run: &Arc<Run>,
    method: &str,
    params: JsonValue,
    timeout: Option<Duration>,
) -> anyhow::Result<JsonValue> {
    let id = {
        let mut state = run.codex_mcp.lock().await;
        let Some(state) = state.as_mut() else {
            return Err(anyhow::anyhow!("codex mcp state missing"));
        };
        let id = state.next_id;
        state.next_id += 1;
        id
    };

    let (tx, rx) = oneshot::channel::<JsonValue>();
    {
        let mut waiters = run
            .codex_rpc_waiters
            .lock()
            .map_err(|_| anyhow::anyhow!("codex rpc waiters lock poisoned"))?;
        waiters.insert(id, tx);
    }

    let req = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params
    });

    {
        let mut w = run.writer.lock().await;
        w.write_all(req.to_string().as_bytes())
            .context("write codex rpc request")?;
        w.write_all(b"\n").context("write newline")?;
        w.flush().ok();
    }

    let resp = match timeout {
        Some(t) => match tokio::time::timeout(t, rx).await {
            Ok(v) => v.context("codex rpc response channel closed")?,
            Err(_) => {
                let mut waiters = run
                    .codex_rpc_waiters
                    .lock()
                    .map_err(|_| anyhow::anyhow!("codex rpc waiters lock poisoned"))?;
                waiters.remove(&id);
                return Err(anyhow::anyhow!("codex rpc timeout"));
            }
        },
        None => rx.await.context("codex rpc response channel closed")?,
    };
    Ok(resp)
}

async fn codex_rpc_notify(run: &Arc<Run>, method: &str, params: JsonValue) -> anyhow::Result<()> {
    let msg = json!({
        "jsonrpc": "2.0",
        "method": method,
        "params": params
    });
    let mut w = run.writer.lock().await;
    w.write_all(msg.to_string().as_bytes())
        .context("write codex rpc notify")?;
    w.write_all(b"\n").context("write newline")?;
    w.flush().ok();
    Ok(())
}

fn mcp_tool_result_text(result: &JsonValue) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(content) = result.get("content").and_then(|v| v.as_array()) {
        for item in content {
            let t = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
            if t == "text" {
                if let Some(s) = item.get("text").and_then(|v| v.as_str()) {
                    parts.push(s.to_string());
                }
            } else if let Some(s) = item.get("text").and_then(|v| v.as_str()) {
                parts.push(s.to_string());
            }
        }
    }
    parts.join("")
}

fn mcp_tool_result_thread_id(result: &JsonValue) -> Option<String> {
    let sc = result.get("structuredContent")?;
    sc.get("threadId")
        .and_then(|v| v.as_str())
        .or_else(|| sc.get("conversationId").and_then(|v| v.as_str()))
        .map(|s| s.to_string())
}

async fn codex_mcp_submit_prompt(
    run: Arc<Run>,
    events: broadcast::Sender<WsEnvelope>,
    host_id: String,
    prompt: String,
) -> anyhow::Result<()> {
    let _guard = run.codex_call_lock.lock().await;

    let (tool_name, args, is_first) = {
        let state = run.codex_mcp.lock().await;
        let Some(state) = state.as_ref() else {
            return Err(anyhow::anyhow!("codex mcp state missing"));
        };
        if !state.initialized {
            return Err(anyhow::anyhow!("codex mcp not initialized"));
        }

        if state.session_started && !state.conversation_id.trim().is_empty() {
            (
                "codex-reply".to_string(),
                json!({
                    "threadId": state.conversation_id.clone(),
                    "conversationId": state.conversation_id.clone(),
                    "prompt": prompt,
                }),
                false,
            )
        } else {
            (
                "codex".to_string(),
                json!({
                    "prompt": prompt,
                    "cwd": run.cwd.clone(),
                }),
                true,
            )
        }
    };

    let resp = codex_rpc_request(
        &run,
        "tools/call",
        json!({ "name": tool_name, "arguments": args }),
        None,
    )
    .await?;

    if let Some(err) = resp.get("error") {
        let mut env = WsEnvelope::new(
            "run.output",
            json!({ "stream": "stderr", "text": format!("codex tools/call error: {err}") }),
        );
        env.host_id = Some(host_id);
        env.run_id = Some(run.run_id.clone());
        env.seq = Some(run.next_seq());
        let _ = events.send(env);
        return Ok(());
    }

    let result = resp.get("result").cloned().unwrap_or(JsonValue::Null);
    let is_error = result
        .get("isError")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let text = mcp_tool_result_text(&result);
    let thread_id = mcp_tool_result_thread_id(&result);

    if is_first {
        if let Some(thread_id) = thread_id {
            let mut state = run.codex_mcp.lock().await;
            if let Some(state) = state.as_mut() {
                state.conversation_id = thread_id;
                state.session_started = true;
            }
        }
    }

    if !text.trim().is_empty() || is_error {
        let stream = if is_error { "stderr" } else { "stdout" };
        let mut env = WsEnvelope::new("run.output", json!({ "stream": stream, "text": text }));
        env.host_id = Some(host_id);
        env.run_id = Some(run.run_id.clone());
        env.seq = Some(run.next_seq());
        let _ = events.send(env);
    }

    Ok(())
}

#[derive(Clone)]
struct RunProject {
    descriptor: crate::fs_git::ResolvedProject,
    project_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct StartRunOptions {
    pub tool: String,
    pub cmd: String,
    pub cwd: Option<String>,
    pub model: Option<String>,
    pub project_id: Option<String>,
    pub thread_id: Option<String>,
    pub provider_session_id: Option<String>,
    pub provider_session: Option<relay_protocol::ProviderSessionDescriptor>,
    pub context_cleared: Option<ContextClearedRefs>,
    pub handoff_snapshot_path: Option<String>,
    pub initial_input: Option<relay_protocol::ThreadInitialInput>,
}

#[derive(Debug, Clone)]
pub struct ContextClearedRefs {
    pub previous_run_id: Option<String>,
    pub previous_provider_session_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RunStartExtensions {
    pub thread_id: Option<String>,
    pub provider_session_id: Option<String>,
    pub provider_session: Option<relay_protocol::ProviderSessionDescriptor>,
    pub context_cleared: Option<ContextClearedRefs>,
    pub handoff_snapshot_path: Option<String>,
    pub initial_input: Option<relay_protocol::ThreadInitialInput>,
}

fn opt_non_null<'a>(data: &'a JsonValue, key: &str) -> Option<&'a JsonValue> {
    data.get(key)
        .and_then(|v| if v.is_null() { None } else { Some(v) })
}

/// Parse and validate server-orchestrated host-only run.start extensions.
pub fn parse_run_start_extensions(data: &JsonValue) -> anyhow::Result<RunStartExtensions> {
    let mut ext = RunStartExtensions::default();
    if let Some(v) = opt_non_null(data, "thread_id") {
        let id = v
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("invalid_thread_id"))?;
        anyhow::ensure!(
            relay_protocol::scalars::is_valid_identifier(id),
            "invalid_thread_id"
        );
        ext.thread_id = Some(id.to_string());
    }
    if let Some(v) = opt_non_null(data, "provider_session_id") {
        let id = v
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("invalid_provider_session_id"))?;
        anyhow::ensure!(
            relay_protocol::scalars::is_valid_identifier(id),
            "invalid_provider_session_id"
        );
        ext.provider_session_id = Some(id.to_string());
    }
    if let Some(v) = opt_non_null(data, "provider_session") {
        let desc: relay_protocol::ProviderSessionDescriptor = serde_json::from_value(v.clone())
            .map_err(|_| anyhow::anyhow!("invalid_provider_session"))?;
        relay_protocol::validate_provider_session_descriptor(&desc)
            .map_err(|f| anyhow::anyhow!("invalid_provider_session: {f}"))?;
        ext.provider_session = Some(desc);
    }
    if let Some(v) = opt_non_null(data, "context_cleared") {
        let obj = v
            .as_object()
            .ok_or_else(|| anyhow::anyhow!("invalid_context_cleared"))?;
        let parse_opt_id = |key: &str| -> anyhow::Result<Option<String>> {
            match obj.get(key) {
                None | Some(JsonValue::Null) => Ok(None),
                Some(JsonValue::String(s)) => {
                    anyhow::ensure!(
                        relay_protocol::scalars::is_valid_identifier(s),
                        "invalid_context_cleared"
                    );
                    Ok(Some(s.clone()))
                }
                _ => anyhow::bail!("invalid_context_cleared"),
            }
        };
        ext.context_cleared = Some(ContextClearedRefs {
            previous_run_id: parse_opt_id("previous_run_id")?,
            previous_provider_session_id: parse_opt_id("previous_provider_session_id")?,
        });
    }
    if let Some(v) = opt_non_null(data, "handoff_snapshot_path") {
        let path = v
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("invalid_handoff_snapshot_path"))?;
        relay_protocol::validate_handoff_snapshot_path(path)
            .map_err(|_| anyhow::anyhow!("invalid_handoff_snapshot_path"))?;
        ext.handoff_snapshot_path = Some(path.to_string());
    }
    if let Some(v) = opt_non_null(data, "initial_input") {
        let input: relay_protocol::ThreadInitialInput = serde_json::from_value(v.clone())
            .map_err(|_| anyhow::anyhow!("invalid_initial_input"))?;
        let as_req = relay_protocol::ThreadInputRequestData {
            input_id: input.input_id.clone(),
            actor: input.actor.clone(),
            text: input.text.clone(),
        };
        relay_protocol::validate_thread_input(&as_req)
            .map_err(|f| anyhow::anyhow!("invalid_initial_input: {f}"))?;
        ext.initial_input = Some(input);
    }
    Ok(ext)
}

#[derive(Debug, Clone)]
pub struct StartedRunInfo {
    pub run_id: String,
    pub thread_id: Option<String>,
    pub provider_session_id: Option<String>,
    pub provider_session: Option<JsonValue>,
}

impl RunProject {
    fn apply_to(&self, data: &mut JsonValue) {
        if let Some(obj) = data.as_object_mut() {
            if let Ok(v) = serde_json::to_value(&self.descriptor) {
                obj.insert("project".to_string(), v);
            }
            if let Some(id) = self.project_id.as_deref() {
                obj.insert("project_id".to_string(), JsonValue::String(id.to_string()));
            }
        }
    }
}

impl RunManager {
    pub fn new(
        host_id: String,
        local_unix_socket: String,
        redactor: Arc<Redactor>,
        events: broadcast::Sender<WsEnvelope>,
    ) -> Self {
        Self {
            host_id,
            local_unix_socket,
            redactor,
            events,
            runs: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<WsEnvelope> {
        self.events.subscribe()
    }

    pub fn host_id_value(&self) -> String {
        self.host_id.clone()
    }

    pub fn redact_string(&self, raw: &str) -> String {
        self.redactor.redact(raw).text_redacted
    }

    pub fn redact_json_value(&self, v: &JsonValue) -> JsonValue {
        fn walk(redactor: &Redactor, v: &JsonValue) -> JsonValue {
            match v {
                JsonValue::String(s) => JsonValue::String(redactor.redact(s).text_redacted),
                JsonValue::Array(arr) => {
                    JsonValue::Array(arr.iter().map(|x| walk(redactor, x)).collect())
                }
                JsonValue::Object(map) => JsonValue::Object(
                    map.iter()
                        .map(|(k, val)| (k.clone(), walk(redactor, val)))
                        .collect(),
                ),
                _ => v.clone(),
            }
        }
        walk(&self.redactor, v)
    }

    pub async fn add_session_allow_tools(
        &self,
        run_id: &str,
        tools: &[String],
    ) -> anyhow::Result<()> {
        fn valid_tool_name(s: &str) -> bool {
            let s = s.trim();
            if s.is_empty() || s.len() > 128 {
                return false;
            }
            s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' || c == ':')
        }

        let run = {
            let runs = self.runs.read().await;
            runs.get(run_id).cloned()
        }
        .context("unknown run_id")?;

        let mut set = run.session_allow_tools.lock().await;
        for t in tools {
            if valid_tool_name(t) {
                set.insert(t.trim().to_string());
            }
        }
        Ok(())
    }

    pub async fn is_tool_allowlisted(&self, run_id: &str, tool: &str) -> bool {
        let run = {
            let runs = self.runs.read().await;
            runs.get(run_id).cloned()
        };
        let Some(run) = run else {
            return false;
        };
        let set = run.session_allow_tools.lock().await;
        set.contains(tool)
    }

    pub async fn start_run(
        &self,
        tool: String,
        cmd: String,
        cwd: Option<String>,
        model: Option<String>,
        project_id: Option<String>,
    ) -> anyhow::Result<String> {
        let info = self
            .start_run_with_options(StartRunOptions {
                tool,
                cmd,
                cwd,
                model,
                project_id,
                ..Default::default()
            })
            .await?;
        Ok(info.run_id)
    }

    pub async fn start_run_with_options(
        &self,
        opts: StartRunOptions,
    ) -> anyhow::Result<StartedRunInfo> {
        let run_id = format!("run-{}", uuid::Uuid::new_v4());
        let resolved_cwd = match opts.cwd.as_deref() {
            Some(c) => c.to_string(),
            None => std::env::current_dir()
                .ok()
                .and_then(|p| p.to_str().map(|s| s.to_string()))
                .unwrap_or_else(|| ".".into()),
        };

        validate_run_cwd(&resolved_cwd)?;
        let cwd_for_resolve = resolved_cwd.clone();
        let resolved_project =
            tokio::task::spawn_blocking(move || crate::fs_git::resolve_project(&cwd_for_resolve))
                .await
                .map_err(|e| anyhow::anyhow!("project resolve task failed: {e}"))?
                .map_err(|(_, msg)| anyhow::anyhow!(msg))?;
        let project = RunProject {
            descriptor: resolved_project,
            project_id: opts.project_id.clone(),
        };

        anyhow::ensure!(
            matches!(opts.tool.as_str(), "opencode" | "pi"),
            "unsupported tool `{}`; current relay build enables opencode and pi",
            opts.tool
        );

        if opts.tool == "codex" {
            match codex_mode_setting() {
                CodexModeSetting::Tui => {
                    return self
                        .start_run_pty_with_id(run_id, opts.tool, opts.cmd, resolved_cwd, project)
                        .await
                        .map(|run_id| StartedRunInfo {
                            run_id,
                            thread_id: opts.thread_id,
                            provider_session_id: opts.provider_session_id,
                            provider_session: None,
                        });
                }
                CodexModeSetting::Structured => {
                    let args = self.probe_codex_mcp_args(&resolved_cwd).await?;
                    return self
                        .start_run_codex_mcp_with_id(run_id, opts.cmd, resolved_cwd, args, project)
                        .await
                        .map(|run_id| StartedRunInfo {
                            run_id,
                            thread_id: opts.thread_id,
                            provider_session_id: opts.provider_session_id,
                            provider_session: None,
                        });
                }
                CodexModeSetting::Auto => {
                    return self
                        .start_run_codex_auto(run_id, opts.cmd, resolved_cwd, project)
                        .await
                        .map(|run_id| StartedRunInfo {
                            run_id,
                            thread_id: opts.thread_id,
                            provider_session_id: opts.provider_session_id,
                            provider_session: None,
                        });
                }
            }
        }

        if opts.tool == "pi" {
            return self
                .start_run_pi_with_id(
                    run_id,
                    opts.cmd.clone(),
                    resolved_cwd,
                    opts.model.clone(),
                    project,
                    opts,
                )
                .await;
        }

        if opts.tool == "opencode" {
            match opencode_mode_setting() {
                OpencodeModeSetting::Serve => {
                    return self
                        .start_run_opencode_serve_with_id(
                            run_id,
                            opts.cmd.clone(),
                            resolved_cwd,
                            opts.model.clone(),
                            project,
                            opts,
                        )
                        .await;
                }
                OpencodeModeSetting::Tui => {
                    anyhow::ensure!(
                        opts.provider_session.is_none()
                            && opts.context_cleared.is_none()
                            && opts.handoff_snapshot_path.is_none()
                            && opts.initial_input.is_none(),
                        "provider session and handoff run start options require opencode serve mode"
                    );
                    return self
                        .start_run_pty_with_id(run_id, opts.tool, opts.cmd, resolved_cwd, project)
                        .await
                        .map(|run_id| StartedRunInfo {
                            run_id,
                            thread_id: opts.thread_id,
                            provider_session_id: opts.provider_session_id,
                            provider_session: None,
                        });
                }
            }
        }

        self.start_run_pty_with_id(run_id, opts.tool, opts.cmd, resolved_cwd, project)
            .await
            .map(|run_id| StartedRunInfo {
                run_id,
                thread_id: opts.thread_id,
                provider_session_id: opts.provider_session_id,
                provider_session: None,
            })
    }

    async fn start_run_pty_with_id(
        &self,
        run_id: String,
        tool: String,
        cmd: String,
        cwd: String,
        project: RunProject,
    ) -> anyhow::Result<String> {
        let pty_system = portable_pty::native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("openpty")?;
        let (master, slave) = (pair.master, pair.slave);

        let spec = crate::runners::for_tool(&tool).build(&cmd, &cwd)?;
        let mut command: CommandBuilder = spec.command;
        command.env("RELAY_RUN_ID", &run_id);
        command.env("RELAY_TOOL", &tool);
        command.env("RELAY_HOSTD_SOCK", &self.local_unix_socket);
        command.env("RELAY_CWD", &cwd);
        if std::env::var_os("TERM").is_none() {
            command.env("TERM", "xterm-256color");
        }
        if std::env::var_os("COLORTERM").is_none() {
            command.env("COLORTERM", "truecolor");
        }

        // Always prefer tmux for PTY runs when available.
        // This allows inspecting/attaching to the same session locally (SSH) while relay remains primary.
        let tmux_session = if crate::runners::find_in_path("tmux") {
            fn sanitize_tmux_name(s: &str) -> String {
                let mut out = String::with_capacity(s.len());
                for c in s.chars() {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        out.push(c);
                    } else {
                        out.push('_');
                    }
                }
                if out.is_empty() {
                    "relay".to_string()
                } else {
                    out
                }
            }

            let session = sanitize_tmux_name(&format!("relay-{run_id}"));
            let argv = command.get_argv().clone();
            let no_proxy = {
                let existing = std::env::var("NO_PROXY")
                    .or_else(|_| std::env::var("no_proxy"))
                    .unwrap_or_default();
                let mut parts: Vec<String> = existing
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .collect();

                for item in ["127.0.0.1", "localhost", "::1"] {
                    if !parts.iter().any(|p| p.eq_ignore_ascii_case(item)) {
                        parts.push(item.to_string());
                    }
                }

                parts.join(",")
            };

            let mut wrapped: Vec<std::ffi::OsString> = Vec::with_capacity(argv.len() + 10);
            wrapped.push(std::ffi::OsString::from("tmux"));
            wrapped.push(std::ffi::OsString::from("new-session"));
            wrapped.push(std::ffi::OsString::from("-A"));
            wrapped.push(std::ffi::OsString::from("-s"));
            wrapped.push(std::ffi::OsString::from(session.clone()));
            wrapped.push(std::ffi::OsString::from("-c"));
            wrapped.push(std::ffi::OsString::from(cwd.clone()));
            wrapped.push(std::ffi::OsString::from("--"));
            wrapped.push(std::ffi::OsString::from("env"));
            wrapped.push(std::ffi::OsString::from(format!("NO_PROXY={no_proxy}")));
            wrapped.push(std::ffi::OsString::from(format!("no_proxy={no_proxy}")));
            wrapped.extend(argv);
            *command.get_argv_mut() = wrapped;
            Some(session)
        } else {
            None
        };

        let mut child = slave.spawn_command(command).context("spawn_command")?;
        let pid = child.process_id().context("process_id")? as i32;

        let reader = master.try_clone_reader().context("clone reader")?;
        let writer = master.take_writer().context("take writer")?;

        let run = Arc::new(Run {
            run_id: run_id.clone(),
            seq: AtomicI64::new(0),
            pty: Some(StdMutex::new(master)),
            writer: Mutex::new(writer),
            pid,
            cwd,
            tool: tool.clone(),
            prompt_regex: spec.prompt_regex,
            awaiting_input: Mutex::new(false),
            stdin_line_buf: Mutex::new(Vec::new()),
            processed_input_ids: Mutex::new(HashSet::new()),
            session_allow_tools: Mutex::new(HashSet::new()),
            pending_permission: Mutex::new(None),
            codex_mcp: Mutex::new(None),
            codex_rpc_waiters: StdMutex::new(HashMap::new()),
            codex_call_lock: Mutex::new(()),
            opencode_serve: false,
            opencode_session_id: StdMutex::new(None),
            serve_sse_abort: StdMutex::new(None),
            pi: StdMutex::new(None),
            opencode_call_lock: Mutex::new(()),
            opencode_model: None,
            tmux_session: tmux_session.clone(),
            default_approve_text: spec.approve_text.clone(),
            default_deny_text: spec.deny_text.clone(),
            context: StdMutex::new(RunContextTracker::default()),
        });

        {
            let mut runs = self.runs.write().await;
            runs.insert(run_id.clone(), run.clone());
        }

        let mut started_data = json!({
            "tool": tool,
            "cwd": run.cwd,
            "command": cmd,
        });
        project.apply_to(&mut started_data);
        if let (Some(session), Some(obj)) = (tmux_session.as_deref(), started_data.as_object_mut())
        {
            obj.insert(
                "runner_mode".to_string(),
                JsonValue::String("tmux".to_string()),
            );
            obj.insert(
                "tmux_session".to_string(),
                JsonValue::String(session.to_string()),
            );
        }
        let mut started = WsEnvelope::new("run.started", started_data);
        started.host_id = Some(self.host_id.clone());
        started.run_id = Some(run_id.clone());
        started.seq = Some(run.next_seq());
        let _ = self.events.send(started);

        emit_context_unknown(
            &self.events,
            &self.host_id,
            &run,
            RunContextUnknownReason::Unsupported,
            None,
        );

        let runner_mode = if tmux_session.is_some() {
            "tmux"
        } else {
            "pty"
        };
        let mut ready = WsEnvelope::new("run.ready", json!({ "runner_mode": runner_mode }));
        ready.host_id = Some(self.host_id.clone());
        ready.run_id = Some(run_id.clone());
        ready.seq = Some(run.next_seq());
        let _ = self.events.send(ready);

        let events = self.events.clone();
        let host_id = self.host_id.clone();
        let run_for_thread = run.clone();
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(128);

        std::thread::spawn({
            let mut reader = reader;
            move || {
                let mut buf = [0u8; 4096];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if tx.send(buf[..n].to_vec()).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            }
        });

        std::thread::spawn(move || {
            let flush_interval = pty_output_flush_interval();
            let max_bytes = pty_output_max_bytes();
            let mut pending: Vec<u8> = Vec::new();

            let flush_pending = |pending: &mut Vec<u8>| {
                if pending.is_empty() {
                    return;
                }
                let text = String::from_utf8_lossy(pending).to_string();
                pending.clear();

                let mut env = WsEnvelope::new(
                    "run.output",
                    json!({
                        "stream": "stdout",
                        "text": text
                    }),
                );
                env.host_id = Some(host_id.clone());
                env.run_id = Some(run_for_thread.run_id.clone());
                env.seq = Some(run_for_thread.next_seq());
                let _ = events.send(env);
            };

            loop {
                match rx.recv_timeout(flush_interval) {
                    Ok(chunk) => {
                        let chunk_text = String::from_utf8_lossy(&chunk).to_string();
                        let is_prompt = run_for_thread.prompt_regex.is_match(&chunk_text);

                        pending.extend_from_slice(&chunk);

                        // Flush promptly if we hit a prompt, so the UI sees the prompt text before
                        // showing the approval/input modal.
                        if is_prompt {
                            flush_pending(&mut pending);

                            if let Ok(mut awaiting) = run_for_thread.awaiting_input.try_lock() {
                                if !*awaiting {
                                    *awaiting = true;
                                    let prompt = chunk_text.chars().take(200).collect::<String>();
                                    let request_id = uuid::Uuid::new_v4().to_string();

                                    let mut approve_text =
                                        run_for_thread.default_approve_text.clone();
                                    let deny_text = run_for_thread.default_deny_text.clone();
                                    if run_for_thread.tool == "codex" {
                                        let p = prompt.to_lowercase();
                                        let is_trust_prompt = p
                                            .contains("do you trust the contents")
                                            || p.contains("trust the contents")
                                            || p.contains("press enter to continue");
                                        if is_trust_prompt {
                                            approve_text = "\n".to_string();
                                        }
                                    }

                                    if let Ok(mut pending) =
                                        run_for_thread.pending_permission.try_lock()
                                    {
                                        *pending = Some(PendingPermission {
                                            request_id: request_id.clone(),
                                            reason: "prompt".to_string(),
                                            prompt: prompt.clone(),
                                            approve_text: approve_text.clone(),
                                            deny_text: deny_text.clone(),
                                            rpc_request_id: None,
                                            serve_permission: None,
                                            actions: Some(default_permission_actions()),
                                        });
                                    }

                                    let mut pr = WsEnvelope::new(
                                        "run.permission_requested",
                                        json!({
                                            "request_id": request_id,
                                            "reason": "prompt",
                                            "prompt": prompt,
                                            "approve_text": approve_text,
                                            "deny_text": deny_text,
                                            "actions": permission_actions_json(&default_permission_actions())
                                        }),
                                    );
                                    pr.host_id = Some(host_id.clone());
                                    pr.run_id = Some(run_for_thread.run_id.clone());
                                    pr.seq = Some(run_for_thread.next_seq());
                                    let _ = events.send(pr);

                                    let mut p = WsEnvelope::new(
                                        "run.awaiting_input",
                                        json!({
                                            "reason": "prompt",
                                            "prompt": prompt,
                                            "request_id": request_id
                                        }),
                                    );
                                    p.host_id = Some(host_id.clone());
                                    p.run_id = Some(run_for_thread.run_id.clone());
                                    p.seq = Some(run_for_thread.next_seq());
                                    let _ = events.send(p);
                                }
                            }

                            continue;
                        }

                        if pending.len() >= max_bytes {
                            flush_pending(&mut pending);
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        flush_pending(&mut pending);
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }

            flush_pending(&mut pending);
        });

        let events = self.events.clone();
        let host_id = self.host_id.clone();
        let run_for_thread = run.clone();
        let runs_map = self.runs.clone();
        std::thread::spawn(move || {
            let exit = child.wait();
            let exit_code = exit.map(|s| s.exit_code() as i64).unwrap_or(-1);
            let mut env = WsEnvelope::new("run.exited", json!({ "exit_code": exit_code }));
            env.host_id = Some(host_id);
            env.run_id = Some(run_for_thread.run_id.clone());
            env.seq = Some(run_for_thread.next_seq());
            let _ = events.send(env);

            if let Ok(mut map) = runs_map.try_write() {
                map.remove(&run_for_thread.run_id);
            }
        });

        Ok(run_id)
    }

    async fn start_run_codex_auto(
        &self,
        run_id: String,
        cmd: String,
        cwd: String,
        project: RunProject,
    ) -> anyhow::Result<String> {
        let now = Utc::now();

        let mut cache = ToolModeCache::load()?;
        let should_probe = cache
            .as_ref()
            .map(|c| c.should_probe("codex", now))
            .unwrap_or(true);

        if should_probe {
            match self.probe_codex_mcp_args(&cwd).await {
                Ok(args) => {
                    if let Some(c) = cache.as_mut() {
                        c.record_probe_result(
                            "codex",
                            ToolRunMode::Structured,
                            Some(args),
                            None,
                            now,
                        );
                        let _ = c.save();
                    }
                }
                Err(e) => {
                    let msg = e.to_string();
                    if let Some(c) = cache.as_mut() {
                        c.record_probe_result("codex", ToolRunMode::Tui, None, Some(msg), now);
                        let _ = c.save();
                    }
                }
            }
        }

        let entry = cache.as_ref().map(|c| c.get("codex")).unwrap_or_default();
        let selected_mode = entry.parsed_mode().unwrap_or(ToolRunMode::Tui);

        let run_id = if selected_mode == ToolRunMode::Structured {
            if let Some(args) = entry.mcp_args.clone() {
                match self
                    .start_run_codex_mcp_with_id(
                        run_id.clone(),
                        cmd.clone(),
                        cwd.clone(),
                        args,
                        project.clone(),
                    )
                    .await
                {
                    Ok(id) => id,
                    Err(e) => {
                        tracing::warn!(error=%e, "codex structured start failed; falling back to PTY");
                        if let Some(c) = cache.as_mut() {
                            c.record_probe_result(
                                "codex",
                                ToolRunMode::Tui,
                                None,
                                Some(format!("structured start failed: {e:#}")),
                                now,
                            );
                            let _ = c.save();
                        }
                        self.start_run_pty_with_id(
                            run_id,
                            "codex".to_string(),
                            cmd,
                            cwd,
                            project.clone(),
                        )
                        .await?
                    }
                }
            } else {
                self.start_run_pty_with_id(run_id, "codex".to_string(), cmd, cwd, project.clone())
                    .await?
            }
        } else {
            self.start_run_pty_with_id(run_id, "codex".to_string(), cmd, cwd, project)
                .await?
        };

        if let Some(c) = cache.as_mut() {
            c.touch_run("codex");
            let _ = c.save();
        }

        Ok(run_id)
    }

    async fn start_run_opencode_serve_with_id(
        &self,
        run_id: String,
        cmd: String,
        cwd: String,
        model: Option<String>,
        project: RunProject,
        opts: StartRunOptions,
    ) -> anyhow::Result<StartedRunInfo> {
        validate_opencode_structured_model(model.as_deref())?;
        let bin = crate::runners::resolve_tool_bin("opencode", "RELAY_OPENCODE_BIN", "opencode");
        crate::runners::validate_bin_exists(
            &bin,
            "opencode (set RELAY_OPENCODE_BIN=/path/to/opencode or install shims to record real path)",
        )?;

        if opts.provider_session.is_some()
            && (opts.context_cleared.is_some() || opts.handoff_snapshot_path.is_some())
        {
            anyhow::bail!(
                "conflicting_run_start_options: provider_session cannot be combined with context_cleared or handoff_snapshot_path"
            );
        }
        if opts.context_cleared.is_some() && opts.handoff_snapshot_path.is_some() {
            anyhow::bail!(
                "conflicting_run_start_options: context_cleared cannot be combined with handoff_snapshot_path"
            );
        }
        if opts.handoff_snapshot_path.is_some() && opts.initial_input.is_some() {
            anyhow::bail!(
                "conflicting_run_start_options: handoff_snapshot_path cannot be combined with initial_input"
            );
        }

        // Validate handoff snapshot before any provider session or event is created.
        let handoff_initial_prompt: Option<String> =
            if let Some(path) = opts.handoff_snapshot_path.as_deref() {
                let template = relay_protocol::handoff_initial_input(path)
                    .map_err(|e| anyhow::anyhow!("invalid_handoff_snapshot_path: {e}"))?;
                let root = crate::provider_sessions::handoff_root();
                let path_owned = path.to_string();
                tokio::task::spawn_blocking(move || {
                    crate::provider_sessions::validate_snapshot_path_in(&root, &path_owned)
                })
                .await
                .map_err(|e| anyhow::anyhow!("handoff validation task failed: {e}"))?
                .map_err(|e| anyhow::anyhow!("{e}"))?;
                Some(template)
            } else {
                None
            };

        // Validate an explicit Provider Session to restore before touching the
        // provider: any failure here is a hard error (never fall back to create).
        if let Some(desc) = opts.provider_session.as_ref() {
            relay_protocol::validate_provider_session_descriptor(desc)
                .map_err(|field| anyhow::anyhow!("invalid_provider_session: {field}"))?;
            anyhow::ensure!(
                desc.provider == "opencode",
                "unsupported_provider: {}",
                desc.provider
            );
            match desc.locator_kind {
                relay_protocol::ProviderSessionLocatorKind::ProviderApi => {
                    anyhow::ensure!(
                        desc.locator == desc.native_session_id,
                        "invalid_provider_session: locator must equal native_session_id for provider_api"
                    );
                }
                relay_protocol::ProviderSessionLocatorKind::TranscriptFile => {
                    anyhow::bail!("unsupported_locator: opencode resume requires provider_api");
                }
            }
        }

        // Ensure the shared serve process is up (refcounted) before validating
        // or creating the per-run session.
        let endpoint = crate::opencode_serve::global().acquire().await?;
        let model_value = model
            .clone()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let (session_id, mut provider_session_json) = if let Some(desc) =
            opts.provider_session.clone()
        {
            // Restore exact provider session through OpenCode API.
            let fetched =
                match crate::opencode_serve::get_session_optional(&endpoint, &desc.locator).await {
                    Ok(v) => v,
                    Err(e) => {
                        crate::opencode_serve::global().release().await;
                        return Err(e.context("provider_session_unavailable"));
                    }
                };
            let Some(session) = fetched else {
                crate::opencode_serve::global().release().await;
                anyhow::bail!("provider_session_not_found");
            };
            let recorded_cwd = session
                .get("directory")
                .and_then(|v| v.as_str())
                .or_else(|| session.get("cwd").and_then(|v| v.as_str()))
                .or(desc.cwd.as_deref());
            if let Some(session_cwd) = recorded_cwd {
                let root = std::path::Path::new(&project.descriptor.root_path);
                if !is_path_within_root(root, std::path::Path::new(session_cwd)) {
                    crate::opencode_serve::global().release().await;
                    anyhow::bail!("provider session cwd outside project_root");
                }
            }
            if let Some(desc_cwd) = desc.cwd.as_deref() {
                let root = std::path::Path::new(&project.descriptor.root_path);
                if !is_path_within_root(root, std::path::Path::new(desc_cwd)) {
                    crate::opencode_serve::global().release().await;
                    anyhow::bail!("provider session cwd outside project_root");
                }
            }
            let title = desc.title.clone().or_else(|| {
                session
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            });
            let ps = relay_protocol::ProviderSessionDescriptor {
                provider: "opencode".to_string(),
                native_session_id: desc.native_session_id.clone(),
                locator_kind: relay_protocol::ProviderSessionLocatorKind::ProviderApi,
                locator: desc.locator.clone(),
                title,
                cwd: recorded_cwd.map(|s| s.to_string()),
            };
            let v = serde_json::to_value(&ps).context("encode provider_session")?;
            (desc.locator.clone(), Some(v))
        } else {
            let session_id = match crate::opencode_serve::create_session(
                &endpoint,
                &cwd,
                &run_id,
                model_value.as_deref(),
            )
            .await
            {
                Ok(id) => id,
                Err(e) => {
                    crate::opencode_serve::global().release().await;
                    return Err(e).context("opencode serve session.create");
                }
            };
            let ps = relay_protocol::ProviderSessionDescriptor {
                provider: "opencode".to_string(),
                native_session_id: session_id.clone(),
                locator_kind: relay_protocol::ProviderSessionLocatorKind::ProviderApi,
                locator: session_id.clone(),
                title: None,
                cwd: Some(cwd.clone()),
            };
            let v = serde_json::to_value(&ps).context("encode provider_session")?;
            (session_id, Some(v))
        };
        if provider_session_json.is_none() {
            provider_session_json = None;
        }

        let run = Arc::new(Run {
            run_id: run_id.clone(),
            seq: AtomicI64::new(0),
            pty: None,
            writer: Mutex::new(Box::new(std::io::sink())),
            pid: 0,
            cwd: cwd.clone(),
            tool: "opencode".to_string(),
            prompt_regex: crate::runners::base_prompt_regex("opencode"),
            awaiting_input: Mutex::new(false),
            stdin_line_buf: Mutex::new(Vec::new()),
            processed_input_ids: Mutex::new(HashSet::new()),
            session_allow_tools: Mutex::new(HashSet::new()),
            pending_permission: Mutex::new(None),
            codex_mcp: Mutex::new(None),
            codex_rpc_waiters: StdMutex::new(HashMap::new()),
            codex_call_lock: Mutex::new(()),
            opencode_serve: true,
            opencode_session_id: StdMutex::new(Some(session_id.clone())),
            serve_sse_abort: StdMutex::new(None),
            pi: StdMutex::new(None),
            opencode_call_lock: Mutex::new(()),
            opencode_model: model_value.clone(),
            tmux_session: None,
            default_approve_text: String::new(),
            default_deny_text: String::new(),
            context: StdMutex::new(RunContextTracker::with_model(model_value.clone())),
        });

        {
            let mut runs = self.runs.write().await;
            runs.insert(run_id.clone(), run.clone());
        }

        if let Some(cleared) = opts.context_cleared.as_ref() {
            let mut cleared_data = json!({
                "previous_run_id": cleared.previous_run_id,
                "previous_provider_session_id": cleared.previous_provider_session_id,
            });
            if let Some(obj) = cleared_data.as_object_mut() {
                if !obj.contains_key("previous_run_id") {
                    // serde_json keeps explicit nulls for Option values in json!.
                }
            }
            let mut ev = WsEnvelope::new("run.context_cleared", cleared_data);
            ev.host_id = Some(self.host_id.clone());
            ev.run_id = Some(run_id.clone());
            ev.seq = Some(run.next_seq());
            let _ = self.events.send(ev);
        }

        let mut started_data = json!({
            "tool": "opencode",
            "cwd": cwd,
            "command": cmd,
            "mode": "serve",
            "model": model_value,
            "opencode_session_id": session_id,
        });
        if let Some(obj) = started_data.as_object_mut() {
            if let Some(ts) = opts.thread_id.as_deref() {
                obj.insert("thread_id".to_string(), JsonValue::String(ts.to_string()));
            }
            if let Some(psid) = opts.provider_session_id.as_deref() {
                obj.insert(
                    "provider_session_id".to_string(),
                    JsonValue::String(psid.to_string()),
                );
            }
            if let Some(ps) = provider_session_json.clone() {
                obj.insert("provider_session".to_string(), ps);
            }
        }
        project.apply_to(&mut started_data);
        let mut started = WsEnvelope::new("run.started", started_data);
        started.host_id = Some(self.host_id.clone());
        started.run_id = Some(run_id.clone());
        started.seq = Some(run.next_seq());
        let _ = self.events.send(started);

        let initial_reason = if opts.context_cleared.is_some() {
            RunContextUnknownReason::AfterClear
        } else {
            RunContextUnknownReason::NewRun
        };
        emit_context_unknown(&self.events, &self.host_id, &run, initial_reason, None);

        let mut ready = WsEnvelope::new("run.ready", json!({ "runner_mode": "serve" }));
        ready.host_id = Some(self.host_id.clone());
        ready.run_id = Some(run_id.clone());
        ready.seq = Some(run.next_seq());
        let _ = self.events.send(ready);

        let manager = self.clone();
        let pump_run_id = run_id.clone();
        let handle = tokio::spawn(async move {
            pump_serve_events(manager, pump_run_id).await;
        });
        if let Ok(mut slot) = run.serve_sse_abort.lock() {
            *slot = Some(handle.abort_handle());
        }

        // Deliver initial user input only after a successful restore/start.
        let initial_delivery: Option<(String, String, String)> =
            if let Some(template) = handoff_initial_prompt {
                Some((
                    "system".to_string(),
                    format!("handoff-{}", uuid::Uuid::new_v4().simple()),
                    template,
                ))
            } else if let Some(input) = opts.initial_input.as_ref() {
                Some((
                    input.actor.clone().unwrap_or_else(|| "web".to_string()),
                    input.input_id.clone(),
                    input.text.clone(),
                ))
            } else {
                None
            };
        if let Some((actor, input_id, text)) = initial_delivery {
            if let Err(e) = self.send_input(&run_id, &actor, &input_id, &text).await {
                tracing::warn!(run_id = %run_id, error = %e, "initial input delivery failed");
                return Err(e.context("initial_input_delivery_failed"));
            }
        }

        Ok(StartedRunInfo {
            run_id,
            thread_id: opts.thread_id,
            provider_session_id: opts.provider_session_id,
            provider_session: provider_session_json,
        })
    }

    async fn start_run_pi_with_id(
        &self,
        run_id: String,
        cmd: String,
        cwd: String,
        model: Option<String>,
        project: RunProject,
        opts: StartRunOptions,
    ) -> anyhow::Result<StartedRunInfo> {
        let bin = crate::runners::resolve_tool_bin("pi", "RELAY_PI_BIN", "pi");
        crate::runners::validate_bin_exists(
            &bin,
            "pi (set RELAY_PI_BIN=/path/to/pi or install Pi on PATH)",
        )?;

        if opts.provider_session.is_some()
            && (opts.context_cleared.is_some() || opts.handoff_snapshot_path.is_some())
        {
            anyhow::bail!(
                "conflicting_run_start_options: provider_session cannot be combined with context_cleared or handoff_snapshot_path"
            );
        }
        if opts.context_cleared.is_some() && opts.handoff_snapshot_path.is_some() {
            anyhow::bail!(
                "conflicting_run_start_options: context_cleared cannot be combined with handoff_snapshot_path"
            );
        }
        if opts.handoff_snapshot_path.is_some() && opts.initial_input.is_some() {
            anyhow::bail!(
                "conflicting_run_start_options: handoff_snapshot_path cannot be combined with initial_input"
            );
        }

        let handoff_initial_prompt: Option<String> =
            if let Some(path) = opts.handoff_snapshot_path.as_deref() {
                let template = relay_protocol::handoff_initial_input(path)
                    .map_err(|e| anyhow::anyhow!("invalid_handoff_snapshot_path: {e}"))?;
                let root = crate::provider_sessions::handoff_root();
                let path_owned = path.to_string();
                tokio::task::spawn_blocking(move || {
                    crate::provider_sessions::validate_snapshot_path_in(&root, &path_owned)
                })
                .await
                .map_err(|e| anyhow::anyhow!("handoff validation task failed: {e}"))?
                .map_err(|e| anyhow::anyhow!("{e}"))?;
                Some(template)
            } else {
                None
            };

        let session_root = crate::provider_sessions::relay_state_dir().join("pi-sessions");
        fs::create_dir_all(&session_root)
            .with_context(|| format!("create pi session dir: {}", session_root.display()))?;

        let mut resume_file: Option<String> = None;
        let mut resume_native_id: Option<String> = None;
        if let Some(desc) = opts.provider_session.as_ref() {
            relay_protocol::validate_provider_session_descriptor(desc)
                .map_err(|field| anyhow::anyhow!("invalid_provider_session: {field}"))?;
            anyhow::ensure!(
                desc.provider == "pi",
                "unsupported_provider: {}",
                desc.provider
            );
            anyhow::ensure!(
                matches!(
                    desc.locator_kind,
                    relay_protocol::ProviderSessionLocatorKind::TranscriptFile
                ),
                "unsupported_locator: pi resume requires transcript_file"
            );
            let locator_path = std::path::Path::new(&desc.locator);
            anyhow::ensure!(locator_path.is_file(), "provider_session_not_found");
            let root = fs::canonicalize(&session_root).context("pi session root unavailable")?;
            let canon = fs::canonicalize(locator_path).context("provider_session_unreadable")?;
            anyhow::ensure!(
                canon.starts_with(&root),
                "provider_session_outside_session_root"
            );
            let project_root = std::path::Path::new(&project.descriptor.root_path);
            if let Some(desc_cwd) = desc.cwd.as_deref() {
                anyhow::ensure!(
                    is_path_within_root(project_root, std::path::Path::new(desc_cwd)),
                    "provider session cwd outside project_root"
                );
            }
            if let Some(header_cwd) = read_pi_session_header_cwd(&canon) {
                anyhow::ensure!(
                    is_path_within_root(project_root, std::path::Path::new(&header_cwd)),
                    "provider session cwd outside project_root"
                );
            }
            resume_file = Some(canon.to_string_lossy().to_string());
            resume_native_id = Some(desc.native_session_id.clone());
        }

        let model_value = model
            .clone()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let session_root_str = session_root.to_string_lossy().to_string();
        let mut args: Vec<String> = vec![
            "--mode".to_string(),
            "rpc".to_string(),
            "--session-dir".to_string(),
            session_root_str,
        ];
        if let Some(model) = model_value.as_ref() {
            args.push("--model".to_string());
            args.push(model.clone());
        }
        if let Some(file) = resume_file.as_ref() {
            args.push("--session".to_string());
            args.push(file.clone());
        } else {
            args.push("--session-id".to_string());
            args.push(run_id.clone());
        }

        let spawned = crate::pi_rpc::spawn_rpc(&bin, &args, &cwd).await?;
        let crate::pi_rpc::SpawnedPi {
            handle,
            events_rx,
            exit_rx,
        } = spawned;
        let handle_pid = handle.pid();
        let state_resp = match handle
            .request(
                json!({ "type": "get_state" }),
                Duration::from_millis(
                    std::env::var("RELAY_PI_START_TIMEOUT_MS")
                        .ok()
                        .and_then(|v| v.trim().parse::<u64>().ok())
                        .unwrap_or(15_000)
                        .clamp(1_000, 120_000),
                ),
            )
            .await
        {
            Ok(resp) => match crate::pi_rpc::response_data(&resp) {
                Ok(data) => data,
                Err(e) => {
                    kill_pi_process(handle_pid, "kill");
                    return Err(e.context("pi rpc get_state failed"));
                }
            },
            Err(e) => {
                kill_pi_process(handle_pid, "kill");
                return Err(e.context("pi rpc get_state"));
            }
        };

        let session_id = state_resp
            .get("sessionId")
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or(resume_native_id)
            .unwrap_or_else(|| run_id.clone());
        let session_file = state_resp
            .get("sessionFile")
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|raw| resolve_pi_session_file(raw, &session_root))
            .or(resume_file.clone());
        let model_obj = state_resp.get("model").cloned().unwrap_or(JsonValue::Null);
        let model_key = crate::pi_rpc::model_key_from_pi_model(&model_obj).or(model_value.clone());
        let context_window = crate::pi_rpc::model_window_from_pi_model(&model_obj);
        let title = state_resp
            .get("sessionName")
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(200).collect::<String>());

        let provider_session_json = session_file.as_ref().and_then(|file| {
            let ps = relay_protocol::ProviderSessionDescriptor {
                provider: "pi".to_string(),
                native_session_id: session_id.clone(),
                locator_kind: relay_protocol::ProviderSessionLocatorKind::TranscriptFile,
                locator: file.clone(),
                title: title.clone(),
                cwd: Some(cwd.clone()),
            };
            match relay_protocol::validate_provider_session_descriptor(&ps) {
                Ok(()) => serde_json::to_value(&ps).ok(),
                Err(field) => {
                    tracing::warn!(field = field, "pi provider_session descriptor invalid");
                    None
                }
            }
        });

        let run = Arc::new(Run {
            run_id: run_id.clone(),
            seq: AtomicI64::new(0),
            pty: None,
            writer: Mutex::new(Box::new(std::io::sink())),
            pid: handle_pid as i32,
            cwd: cwd.clone(),
            tool: "pi".to_string(),
            prompt_regex: crate::runners::base_prompt_regex("pi"),
            awaiting_input: Mutex::new(false),
            stdin_line_buf: Mutex::new(Vec::new()),
            processed_input_ids: Mutex::new(HashSet::new()),
            session_allow_tools: Mutex::new(HashSet::new()),
            pending_permission: Mutex::new(None),
            codex_mcp: Mutex::new(None),
            codex_rpc_waiters: StdMutex::new(HashMap::new()),
            codex_call_lock: Mutex::new(()),
            opencode_serve: false,
            opencode_session_id: StdMutex::new(None),
            serve_sse_abort: StdMutex::new(None),
            pi: StdMutex::new(Some(crate::pi_rpc::PiRunState {
                handle: handle.clone(),
                session_file: session_file.clone(),
                model: model_key.clone(),
                context_window,
                pump_abort: None,
            })),
            opencode_call_lock: Mutex::new(()),
            opencode_model: None,
            tmux_session: None,
            default_approve_text: String::new(),
            default_deny_text: String::new(),
            context: StdMutex::new(RunContextTracker::with_model(model_key.clone())),
        });

        {
            let mut runs = self.runs.write().await;
            runs.insert(run_id.clone(), run.clone());
        }

        if let Some(cleared) = opts.context_cleared.as_ref() {
            let cleared_data = json!({
                "previous_run_id": cleared.previous_run_id,
                "previous_provider_session_id": cleared.previous_provider_session_id,
            });
            let mut ev = WsEnvelope::new("run.context_cleared", cleared_data);
            ev.host_id = Some(self.host_id.clone());
            ev.run_id = Some(run_id.clone());
            ev.seq = Some(run.next_seq());
            let _ = self.events.send(ev);
        }

        let mut started_data = json!({
            "tool": "pi",
            "cwd": cwd,
            "command": cmd,
            "mode": "rpc",
            "model": model_key,
            "pi_session_id": session_id,
            "pi_session_file": session_file,
        });
        if let Some(obj) = started_data.as_object_mut() {
            if let Some(ts) = opts.thread_id.as_deref() {
                obj.insert("thread_id".to_string(), JsonValue::String(ts.to_string()));
            }
            if let Some(psid) = opts.provider_session_id.as_deref() {
                obj.insert(
                    "provider_session_id".to_string(),
                    JsonValue::String(psid.to_string()),
                );
            }
            if let Some(ps) = provider_session_json.clone() {
                obj.insert("provider_session".to_string(), ps);
            }
        }
        project.apply_to(&mut started_data);
        let mut started = WsEnvelope::new("run.started", started_data);
        started.host_id = Some(self.host_id.clone());
        started.run_id = Some(run_id.clone());
        started.seq = Some(run.next_seq());
        let _ = self.events.send(started);

        let initial_reason = if opts.context_cleared.is_some() {
            RunContextUnknownReason::AfterClear
        } else {
            RunContextUnknownReason::NewRun
        };
        emit_context_unknown(&self.events, &self.host_id, &run, initial_reason, None);

        let mut ready = WsEnvelope::new("run.ready", json!({ "runner_mode": "rpc" }));
        ready.host_id = Some(self.host_id.clone());
        ready.run_id = Some(run_id.clone());
        ready.seq = Some(run.next_seq());
        let _ = self.events.send(ready);

        if opts.provider_session.is_some() && opts.context_cleared.is_none() {
            pi_catch_up_context(&self.events, &self.host_id, &run);
        }

        let manager = self.clone();
        let pump_run_id = run_id.clone();
        let pump_handle = tokio::spawn(async move {
            pump_pi_events(manager, pump_run_id, events_rx, exit_rx).await;
        });
        if let Ok(mut guard) = run.pi.lock()
            && let Some(state) = guard.as_mut()
        {
            state.pump_abort = Some(pump_handle.abort_handle());
        }

        let initial_delivery: Option<(String, String, String)> =
            if let Some(template) = handoff_initial_prompt {
                Some((
                    "system".to_string(),
                    format!("handoff-{}", uuid::Uuid::new_v4().simple()),
                    template,
                ))
            } else if let Some(input) = opts.initial_input.as_ref() {
                Some((
                    input.actor.clone().unwrap_or_else(|| "web".to_string()),
                    input.input_id.clone(),
                    input.text.clone(),
                ))
            } else {
                None
            };
        if let Some((actor, input_id, text)) = initial_delivery {
            if let Err(e) = self.send_input(&run_id, &actor, &input_id, &text).await {
                tracing::warn!(run_id = %run_id, error = %e, "initial input delivery failed");
                return Err(e.context("initial_input_delivery_failed"));
            }
        }

        Ok(StartedRunInfo {
            run_id,
            thread_id: opts.thread_id,
            provider_session_id: opts.provider_session_id,
            provider_session: provider_session_json,
        })
    }

    async fn start_run_codex_mcp_with_id(
        &self,
        run_id: String,
        cmd: String,
        cwd: String,
        mcp_args: Vec<String>,
        project: RunProject,
    ) -> anyhow::Result<String> {
        fn escape_toml_basic_string(s: &str) -> String {
            s.replace('\\', "\\\\").replace('\"', "\\\"")
        }

        fn resolve_relay_mcp_command() -> Option<String> {
            if let Ok(v) = std::env::var("RELAY_MCP_COMMAND") {
                let v = v.trim().to_string();
                if !v.is_empty() {
                    return Some(v);
                }
            }

            let exe = match std::env::current_exe() {
                Ok(p) => p,
                Err(_) => {
                    if crate::runners::find_in_path("relay") {
                        return Some("relay".to_string());
                    }
                    return None;
                }
            };
            let Some(dir) = exe.parent() else {
                if crate::runners::find_in_path("relay") {
                    return Some("relay".to_string());
                }
                return None;
            };

            #[cfg(windows)]
            let candidate = dir.join("relay.exe");
            #[cfg(not(windows))]
            let candidate = dir.join("relay");

            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
            if crate::runners::find_in_path("relay") {
                return Some("relay".to_string());
            }
            None
        }

        fn env_truthy(name: &str) -> bool {
            let v = match std::env::var(name) {
                Ok(v) => v,
                Err(_) => return false,
            };
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "y" | "on"
            )
        }

        fn merged_no_proxy_for_localhost() -> String {
            let existing = std::env::var("NO_PROXY")
                .or_else(|_| std::env::var("no_proxy"))
                .unwrap_or_default();
            let mut parts: Vec<String> = existing
                .split(',')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect();

            for item in ["127.0.0.1", "localhost", "::1"] {
                if !parts.iter().any(|p| p.eq_ignore_ascii_case(item)) {
                    parts.push(item.to_string());
                }
            }

            parts.join(",")
        }

        let bin = crate::runners::resolve_tool_bin("codex", "RELAY_CODEX_BIN", "codex");
        crate::runners::validate_bin_exists(
            &bin,
            "codex (set RELAY_CODEX_BIN=/path/to/codex or install shims to record real path)",
        )?;

        let mut child_cmd = Command::new(&bin);
        for a in &mcp_args {
            child_cmd.arg(a);
        }

        if !env_truthy("RELAY_CODEX_KEEP_USER_MCP") {
            child_cmd.arg("--config");
            child_cmd.arg("mcp_servers.metamcp.enabled=false");
            child_cmd.arg("--config");
            child_cmd.arg("mcp_servers.serena.enabled=false");
        }

        if env_truthy("RELAY_CODEX_ENABLE_RELAY_MCP")
            && !env_truthy("RELAY_CODEX_DISABLE_RELAY_MCP")
        {
            if let Some(relay_cmd) = resolve_relay_mcp_command() {
                let relay_cmd = escape_toml_basic_string(&relay_cmd);
                child_cmd.arg("--config");
                child_cmd.arg(format!(
                    r#"mcp_servers.relay={{command="{relay_cmd}", args=["mcp"], startup_timeout_sec=20, tool_timeout_sec=600, enabled=true}}"#,
                ));
                child_cmd.arg("--config");
                child_cmd.arg(
                    r#"mcp_servers.relay.env={RELAY_RUN_ID="${RELAY_RUN_ID}", RELAY_HOSTD_SOCK="${RELAY_HOSTD_SOCK}", RELAY_TOOL="${RELAY_TOOL}"}"#,
                );
            }
        }

        child_cmd.current_dir(&cwd);

        let no_proxy = merged_no_proxy_for_localhost();
        child_cmd.env("NO_PROXY", &no_proxy);
        child_cmd.env("no_proxy", &no_proxy);

        child_cmd.env("RELAY_RUN_ID", &run_id);
        child_cmd.env("RELAY_TOOL", "codex");
        child_cmd.env("RELAY_HOSTD_SOCK", &self.local_unix_socket);
        child_cmd.env("RELAY_CWD", &cwd);
        child_cmd.stdin(Stdio::piped());
        child_cmd.stdout(Stdio::piped());
        child_cmd.stderr(Stdio::piped());

        let mut child = child_cmd.spawn().context("spawn codex mcp server")?;
        let pid = child.id() as i32;

        let stdin = child.stdin.take().context("take stdin")?;
        let stdout = child.stdout.take().context("take stdout")?;
        let stderr = child.stderr.take().context("take stderr")?;

        let run = Arc::new(Run {
            run_id: run_id.clone(),
            seq: AtomicI64::new(0),
            pty: None,
            writer: Mutex::new(Box::new(stdin)),
            pid,
            cwd,
            tool: "codex".to_string(),
            prompt_regex: crate::runners::base_prompt_regex("codex"),
            awaiting_input: Mutex::new(false),
            stdin_line_buf: Mutex::new(Vec::new()),
            processed_input_ids: Mutex::new(HashSet::new()),
            session_allow_tools: Mutex::new(HashSet::new()),
            pending_permission: Mutex::new(None),
            codex_mcp: Mutex::new(Some(CodexMcpState {
                next_id: 1,
                conversation_id: String::new(),
                initialized: false,
                session_started: false,
                mcp_args: mcp_args.clone(),
            })),
            codex_rpc_waiters: StdMutex::new(HashMap::new()),
            codex_call_lock: Mutex::new(()),
            opencode_serve: false,
            opencode_session_id: StdMutex::new(None),
            serve_sse_abort: StdMutex::new(None),
            pi: StdMutex::new(None),
            opencode_call_lock: Mutex::new(()),
            opencode_model: None,
            tmux_session: None,
            default_approve_text: "y\n".to_string(),
            default_deny_text: "n\n".to_string(),
            context: StdMutex::new(RunContextTracker::default()),
        });

        {
            let mut runs = self.runs.write().await;
            runs.insert(run_id.clone(), run.clone());
        }

        let mut started_data = json!({
            "tool": "codex",
            "cwd": run.cwd,
            "command": cmd,
            "runner_mode": "structured",
            "mcp_args": mcp_args,
        });
        project.apply_to(&mut started_data);
        let mut started = WsEnvelope::new("run.started", started_data);
        started.host_id = Some(self.host_id.clone());
        started.run_id = Some(run_id.clone());
        started.seq = Some(run.next_seq());
        let _ = self.events.send(started);

        emit_context_unknown(
            &self.events,
            &self.host_id,
            &run,
            RunContextUnknownReason::Unsupported,
            None,
        );

        let mut ready = WsEnvelope::new("run.ready", json!({ "runner_mode": "structured" }));
        ready.host_id = Some(self.host_id.clone());
        ready.run_id = Some(run_id.clone());
        ready.seq = Some(run.next_seq());
        let _ = self.events.send(ready);

        // Stdout JSON-RPC reader.
        {
            let events = self.events.clone();
            let host_id = self.host_id.clone();
            let run_for_thread = run.clone();
            std::thread::spawn(move || {
                let mut r = BufReader::new(stdout);
                let mut line = String::new();
                loop {
                    line.clear();
                    match r.read_line(&mut line) {
                        Ok(0) => break,
                        Ok(_) => {
                            let raw = line.clone();
                            let parsed = serde_json::from_str::<JsonValue>(&raw).ok();

                            if let Some(v) = parsed.as_ref() {
                                let rpc_id = v.get("id").and_then(|v| v.as_i64());
                                let is_response = rpc_id.is_some()
                                    && (v.get("result").is_some() || v.get("error").is_some());
                                if is_response {
                                    let id = rpc_id.unwrap_or_default();
                                    if let Ok(mut waiters) = run_for_thread.codex_rpc_waiters.lock()
                                    {
                                        if let Some(tx) = waiters.remove(&id) {
                                            let _ = tx.send(v.clone());
                                            continue;
                                        }
                                    }
                                }

                                let method = v.get("method").and_then(|m| m.as_str()).unwrap_or("");
                                if method == "elicitation/create" {
                                    if let Some(rpc_request_id) =
                                        v.get("id").and_then(|v| v.as_i64())
                                    {
                                        let prompt = v
                                            .get("params")
                                            .and_then(|p| p.get("prompt"))
                                            .and_then(|p| p.as_str())
                                            .unwrap_or("permission requested")
                                            .to_string();
                                        let request_id = uuid::Uuid::new_v4().to_string();

                                        if let Ok(mut pending) =
                                            run_for_thread.pending_permission.try_lock()
                                        {
                                            *pending = Some(PendingPermission {
                                                request_id: request_id.clone(),
                                                reason: "permission".to_string(),
                                                prompt: prompt.clone(),
                                                approve_text: "".to_string(),
                                                deny_text: "".to_string(),
                                                rpc_request_id: Some(rpc_request_id),
                                                serve_permission: None,
                                                actions: Some(default_permission_actions()),
                                            });
                                        }

                                        if let Ok(mut awaiting) =
                                            run_for_thread.awaiting_input.try_lock()
                                        {
                                            *awaiting = true;
                                        }

                                        let mut pr = WsEnvelope::new(
                                            "run.permission_requested",
                                            json!({
                                                "request_id": request_id,
                                                "reason": "permission",
                                                "prompt": prompt,
                                                "op_tool": "codex",
                                                "approve_text": "",
                                                "deny_text": "",
                                                "actions": permission_actions_json(&default_permission_actions())
                                            }),
                                        );
                                        pr.host_id = Some(host_id.clone());
                                        pr.run_id = Some(run_for_thread.run_id.clone());
                                        pr.seq = Some(run_for_thread.next_seq());
                                        let _ = events.send(pr);

                                        let mut p = WsEnvelope::new(
                                            "run.awaiting_input",
                                            json!({
                                                "reason": "permission",
                                                "prompt": prompt,
                                                "request_id": request_id
                                            }),
                                        );
                                        p.host_id = Some(host_id.clone());
                                        p.run_id = Some(run_for_thread.run_id.clone());
                                        p.seq = Some(run_for_thread.next_seq());
                                        let _ = events.send(p);
                                        continue;
                                    }
                                }
                            }

                            let mut env = WsEnvelope::new(
                                "run.output",
                                json!({
                                    "stream": "stdout",
                                    "text": raw
                                }),
                            );
                            env.host_id = Some(host_id.clone());
                            env.run_id = Some(run_for_thread.run_id.clone());
                            env.seq = Some(run_for_thread.next_seq());
                            let _ = events.send(env);
                        }
                        Err(_) => break,
                    }
                }
            });
        }

        // Stderr reader (logs).
        {
            let events = self.events.clone();
            let host_id = self.host_id.clone();
            let run_for_thread = run.clone();
            std::thread::spawn(move || {
                let mut r = BufReader::new(stderr);
                let mut line = String::new();
                loop {
                    line.clear();
                    match r.read_line(&mut line) {
                        Ok(0) => break,
                        Ok(_) => {
                            let mut env = WsEnvelope::new(
                                "run.output",
                                json!({
                                    "stream": "stderr",
                                    "text": line
                                }),
                            );
                            env.host_id = Some(host_id.clone());
                            env.run_id = Some(run_for_thread.run_id.clone());
                            env.seq = Some(run_for_thread.next_seq());
                            let _ = events.send(env);
                        }
                        Err(_) => break,
                    }
                }
            });
        }

        // Initialize MCP server (fast-fail).
        let timeout = Some(codex_probe_timeout());
        let init_result: anyhow::Result<()> = async {
            let init_resp = codex_rpc_request(
                &run,
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "relay-hostd", "version": env!("CARGO_PKG_VERSION") }
                }),
                timeout,
            )
            .await?;
            if let Some(err) = init_resp.get("error") {
                return Err(anyhow::anyhow!("codex initialize failed: {}", err));
            }
            codex_rpc_notify(&run, "notifications/initialized", json!({})).await?;

            let tools_resp = codex_rpc_request(&run, "tools/list", json!({}), timeout).await?;
            let tools = tools_resp
                .get("result")
                .and_then(|r| r.get("tools"))
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let mut has_codex = false;
            let mut has_reply = false;
            for t in tools {
                let name = t.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if name == "codex" {
                    has_codex = true;
                }
                if name == "codex-reply" {
                    has_reply = true;
                }
            }
            if !has_codex {
                return Err(anyhow::anyhow!("codex mcp server missing tool: codex"));
            }
            if !has_reply {
                tracing::warn!(
                    "codex mcp server missing tool: codex-reply (will retry without threadId)"
                );
            }

            let mut state = run.codex_mcp.lock().await;
            if let Some(state) = state.as_mut() {
                state.initialized = true;
            }
            Ok(())
        }
        .await;

        if let Err(e) = init_result {
            let mut env = WsEnvelope::new(
                "run.output",
                json!({
                    "stream": "stderr",
                    "text": format!("codex mcp init failed: {e:#}")
                }),
            );
            env.host_id = Some(self.host_id.clone());
            env.run_id = Some(run_id.clone());
            env.seq = Some(run.next_seq());
            let _ = self.events.send(env);

            let _ = child.kill();
            let _ = child.wait();

            {
                let mut map = self.runs.write().await;
                map.remove(&run_id);
            }

            let mut exited = WsEnvelope::new("run.exited", json!({ "exit_code": -1 }));
            exited.host_id = Some(self.host_id.clone());
            exited.run_id = Some(run_id.clone());
            exited.seq = Some(run.next_seq());
            let _ = self.events.send(exited);

            return Err(e);
        }

        // Exit waiter thread.
        {
            let events = self.events.clone();
            let host_id = self.host_id.clone();
            let run_for_thread = run.clone();
            let runs_map = self.runs.clone();
            std::thread::spawn(move || {
                let exit = child.wait();
                let exit_code = exit.map(|s| s.code().unwrap_or(-1) as i64).unwrap_or(-1);
                let mut env = WsEnvelope::new("run.exited", json!({ "exit_code": exit_code }));
                env.host_id = Some(host_id);
                env.run_id = Some(run_for_thread.run_id.clone());
                env.seq = Some(run_for_thread.next_seq());
                let _ = events.send(env);

                if let Ok(mut map) = runs_map.try_write() {
                    map.remove(&run_for_thread.run_id);
                }
            });
        }

        Ok(run_id)
    }

    async fn probe_codex_mcp_args(&self, cwd: &str) -> anyhow::Result<Vec<String>> {
        let cwd = cwd.to_string();
        let timeout = codex_probe_timeout();
        tokio::task::spawn_blocking(move || {
            fn try_args(
                bin: &str,
                cwd: &str,
                args: &[String],
                timeout: Duration,
            ) -> anyhow::Result<()> {
                use std::sync::mpsc;
                use std::time::Instant;

                let mut child_cmd = Command::new(bin);
                for a in args {
                    child_cmd.arg(a);
                }
                child_cmd.current_dir(cwd);
                child_cmd.stdin(Stdio::piped());
                child_cmd.stdout(Stdio::piped());
                child_cmd.stderr(Stdio::piped());

                let mut child = child_cmd.spawn().context("spawn codex mcp probe")?;
                let mut stdin = child.stdin.take().context("take stdin")?;
                let stdout = child.stdout.take().context("take stdout")?;

                let (tx, rx) = mpsc::channel::<String>();
                std::thread::spawn(move || {
                    let mut r = BufReader::new(stdout);
                    let mut line = String::new();
                    loop {
                        line.clear();
                        match r.read_line(&mut line) {
                            Ok(0) => break,
                            Ok(_) => {
                                let _ = tx.send(line.clone());
                            }
                            Err(_) => break,
                        }
                    }
                });

                let init = json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "initialize",
                    "params": {
                        "protocolVersion": "2025-06-18",
                        "capabilities": {},
                        "clientInfo": { "name": "relay-probe", "version": "0" }
                    }
                });
                let inited = json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/initialized",
                    "params": {}
                });
                let tools = json!({
                    "jsonrpc": "2.0",
                    "id": 2,
                    "method": "tools/list",
                    "params": {}
                });
                stdin.write_all(init.to_string().as_bytes())?;
                stdin.write_all(b"\n")?;
                stdin.write_all(inited.to_string().as_bytes())?;
                stdin.write_all(b"\n")?;
                stdin.write_all(tools.to_string().as_bytes())?;
                stdin.write_all(b"\n")?;
                stdin.flush().ok();

                let deadline = Instant::now() + timeout;
                let mut got_init = false;
                let mut got_tools = false;

                while Instant::now() < deadline {
                    let rem = deadline.saturating_duration_since(Instant::now());
                    let line = match rx.recv_timeout(rem) {
                        Ok(l) => l,
                        Err(mpsc::RecvTimeoutError::Timeout) => break,
                        Err(_) => break,
                    };
                    let Ok(v) = serde_json::from_str::<JsonValue>(&line) else {
                        continue;
                    };
                    let id = v.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                    if id == 1 && v.get("result").is_some() {
                        got_init = true;
                    }
                    if id == 2 {
                        let tools = v
                            .get("result")
                            .and_then(|r| r.get("tools"))
                            .and_then(|v| v.as_array())
                            .cloned()
                            .unwrap_or_default();
                        let mut has_codex = false;
                        for t in tools {
                            let name = t.get("name").and_then(|v| v.as_str()).unwrap_or("");
                            if name == "codex" {
                                has_codex = true;
                            }
                        }
                        if has_codex {
                            got_tools = true;
                        }
                    }
                    if got_init && got_tools {
                        break;
                    }
                }

                let _ = child.kill();
                let _ = child.wait();

                if got_init && got_tools {
                    Ok(())
                } else {
                    Err(anyhow::anyhow!("probe did not receive expected responses"))
                }
            }

            let bin = crate::runners::resolve_tool_bin("codex", "RELAY_CODEX_BIN", "codex");
            crate::runners::validate_bin_exists(
                &bin,
                "codex (set RELAY_CODEX_BIN=/path/to/codex or install shims to record real path)",
            )?;

            let candidates = vec![
                vec!["mcp-server".to_string()],
                vec!["mcp".to_string(), "serve".to_string()],
            ];
            let mut last_err: Option<anyhow::Error> = None;
            for args in candidates {
                match try_args(&bin, &cwd, &args, timeout) {
                    Ok(()) => return Ok(args),
                    Err(e) => last_err = Some(e),
                }
            }
            Err(last_err
                .unwrap_or_else(|| anyhow::anyhow!("no compatible codex mcp server args found")))
        })
        .await?
    }

    pub async fn send_input(
        &self,
        run_id: &str,
        actor: &str,
        input_id: &str,
        text: &str,
    ) -> anyhow::Result<()> {
        let run = {
            let runs = self.runs.read().await;
            runs.get(run_id).cloned()
        }
        .context("unknown run_id")?;

        // Idempotency: ignore duplicate input_id for the same run.
        {
            let mut processed = run.processed_input_ids.lock().await;
            if processed.contains(input_id) {
                return Ok(());
            }
            processed.insert(input_id.to_string());
        }

        let is_codex_mcp = { run.codex_mcp.lock().await.is_some() };
        let is_opencode_serve = run.opencode_serve;
        let is_pi = run.pi.lock().ok().is_some_and(|guard| guard.is_some());

        let mut wrote_to_process = false;
        if !is_codex_mcp && !is_opencode_serve && !is_pi {
            if let Some(session) = run.tmux_session.as_deref() {
                #[cfg(unix)]
                {
                    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
                    let ends_with_nl = normalized.ends_with('\n');
                    let mut parts = normalized.split('\n').collect::<Vec<_>>();
                    if ends_with_nl && parts.last().is_some_and(|v| v.is_empty()) {
                        parts.pop();
                    }

                    let target = {
                        let out = Command::new("tmux")
                            .args(["list-panes", "-t", session, "-F", "#{pane_id}"])
                            .output()
                            .context("tmux list-panes")?;
                        if !out.status.success() {
                            return Err(anyhow::anyhow!("tmux list-panes failed"));
                        }
                        let stdout = String::from_utf8_lossy(&out.stdout);
                        let pane = stdout.lines().next().unwrap_or("").trim();
                        if pane.is_empty() {
                            session.to_string()
                        } else {
                            pane.to_string()
                        }
                    };

                    for (idx, part) in parts.iter().enumerate() {
                        if !part.is_empty() {
                            let status = Command::new("tmux")
                                .args(["send-keys", "-t"])
                                .arg(&target)
                                .arg("-l")
                                .arg(part)
                                .status()
                                .context("tmux send-keys")?;
                            if !status.success() {
                                return Err(anyhow::anyhow!("tmux send-keys failed"));
                            }
                        }

                        let is_last = idx + 1 == parts.len();
                        if !is_last || ends_with_nl {
                            let status = Command::new("tmux")
                                .args(["send-keys", "-t"])
                                .arg(&target)
                                .arg("Enter")
                                .status()
                                .context("tmux send-keys Enter")?;
                            if !status.success() {
                                return Err(anyhow::anyhow!("tmux send-keys Enter failed"));
                            }
                        }
                    }
                    wrote_to_process = true;
                }
            }

            if !wrote_to_process {
                let mut w = run.writer.lock().await;
                w.write_all(text.as_bytes()).context("write stdin")?;
                w.flush().ok();
            }
        }

        // Clear awaiting flag once we write an input.
        {
            let mut awaiting = run.awaiting_input.lock().await;
            *awaiting = false;
        }
        {
            let mut pending = run.pending_permission.lock().await;
            *pending = None;
        }

        let redacted = self.redactor.redact(text);
        let mut env = WsEnvelope::new(
            "run.input",
            json!({
                "actor": actor,
                "input_id": input_id,
                "text_redacted": redacted.text_redacted,
                "text_sha256": redacted.text_sha256
            }),
        );
        env.host_id = Some(self.host_id.clone());
        env.run_id = Some(run.run_id.clone());
        env.seq = Some(run.next_seq());
        let _ = self.events.send(env);

        if is_codex_mcp {
            let prompt = text.trim_end_matches(&['\r', '\n'][..]).to_string();
            if !prompt.trim().is_empty() {
                let run2 = run.clone();
                let events = self.events.clone();
                let host_id = self.host_id.clone();
                tokio::spawn(async move {
                    let events2 = events.clone();
                    let host_id2 = host_id.clone();
                    if let Err(e) =
                        codex_mcp_submit_prompt(run2.clone(), events2, host_id2, prompt).await
                    {
                        let mut env = WsEnvelope::new(
                            "run.output",
                            json!({ "stream": "stderr", "text": format!("codex mcp prompt failed: {e:#}") }),
                        );
                        env.host_id = Some(host_id);
                        env.run_id = Some(run2.run_id.clone());
                        env.seq = Some(run2.next_seq());
                        let _ = events.send(env);
                    }
                });
            }
        } else if is_opencode_serve {
            let prompt = text.trim_end_matches(&['\r', '\n'][..]).to_string();
            if !prompt.trim().is_empty() {
                let run2 = run.clone();
                let manager = self.clone();
                tokio::spawn(async move {
                    serve_send_prompt(manager, run2, prompt).await;
                });
            }
        } else if is_pi {
            let prompt = text.trim_end_matches(&['\r', '\n'][..]).to_string();
            if !prompt.trim().is_empty() {
                let run2 = run.clone();
                let events = self.events.clone();
                let host_id = self.host_id.clone();
                tokio::spawn(async move {
                    pi_send_prompt(events, host_id, run2, prompt).await;
                });
            }
        }

        Ok(())
    }

    pub async fn write_stdin_bytes(
        &self,
        run_id: &str,
        actor: &str,
        bytes: &[u8],
    ) -> anyhow::Result<()> {
        let run = {
            let runs = self.runs.read().await;
            runs.get(run_id).cloned()
        }
        .context("unknown run_id")?;

        let is_codex_mcp = { run.codex_mcp.lock().await.is_some() };
        let is_opencode_serve = run.opencode_serve;
        let is_pi = run.pi.lock().ok().is_some_and(|guard| guard.is_some());
        if !is_codex_mcp && !is_opencode_serve && !is_pi {
            let mut w = run.writer.lock().await;
            w.write_all(bytes).context("write stdin")?;
            w.flush().ok();
        }

        // Track per-line input so we can emit `run.input` to clear awaiting state in the server UI.
        // We only emit on newline boundaries to avoid spamming events for every keypress.
        let mut lines: Vec<Vec<u8>> = Vec::new();
        {
            let mut buf = run.stdin_line_buf.lock().await;
            buf.extend_from_slice(bytes);
            if buf.len() > 64 * 1024 {
                // Safety valve: if a client never sends a newline, don't grow unbounded.
                let len = buf.len();
                let drop_len = len - 64 * 1024;
                buf.drain(0..drop_len);
            }

            let mut start = 0usize;
            let mut i = 0usize;
            while i < buf.len() {
                match buf[i] {
                    b'\n' => {
                        lines.push(buf[start..=i].to_vec());
                        start = i + 1;
                    }
                    b'\r' => {
                        if i + 1 < buf.len() && buf[i + 1] == b'\n' {
                            lines.push(buf[start..=i + 1].to_vec());
                            start = i + 2;
                            i += 1;
                        } else {
                            lines.push(buf[start..=i].to_vec());
                            start = i + 1;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }

            if start > 0 {
                buf.drain(0..start);
            }
        }

        for line in lines {
            let text = String::from_utf8_lossy(&line).to_string();

            {
                let mut awaiting = run.awaiting_input.lock().await;
                *awaiting = false;
            }
            {
                let mut pending = run.pending_permission.lock().await;
                *pending = None;
            }

            let redacted = self.redactor.redact(&text);
            let input_id = uuid::Uuid::new_v4().to_string();
            let mut env = WsEnvelope::new(
                "run.input",
                json!({
                    "actor": actor,
                    "input_id": input_id,
                    "text_redacted": redacted.text_redacted,
                    "text_sha256": redacted.text_sha256
                }),
            );
            env.host_id = Some(self.host_id.clone());
            env.run_id = Some(run.run_id.clone());
            env.seq = Some(run.next_seq());
            let _ = self.events.send(env);

            if is_codex_mcp {
                let prompt = text.trim_end_matches(&['\r', '\n'][..]).to_string();
                if !prompt.trim().is_empty() {
                    let run2 = run.clone();
                    let events = self.events.clone();
                    let host_id = self.host_id.clone();
                    tokio::spawn(async move {
                        let events2 = events.clone();
                        let host_id2 = host_id.clone();
                        if let Err(e) =
                            codex_mcp_submit_prompt(run2.clone(), events2, host_id2, prompt).await
                        {
                            let mut env = WsEnvelope::new(
                                "run.output",
                                json!({ "stream": "stderr", "text": format!("codex mcp prompt failed: {e:#}") }),
                            );
                            env.host_id = Some(host_id);
                            env.run_id = Some(run2.run_id.clone());
                            env.seq = Some(run2.next_seq());
                            let _ = events.send(env);
                        }
                    });
                }
            } else if is_opencode_serve {
                let prompt = text.trim_end_matches(&['\r', '\n'][..]).to_string();
                if !prompt.trim().is_empty() {
                    let run2 = run.clone();
                    let manager = self.clone();
                    tokio::spawn(async move {
                        serve_send_prompt(manager, run2, prompt).await;
                    });
                }
            } else if is_pi {
                let prompt = text.trim_end_matches(&['\r', '\n'][..]).to_string();
                if !prompt.trim().is_empty() {
                    let run2 = run.clone();
                    let events = self.events.clone();
                    let host_id = self.host_id.clone();
                    tokio::spawn(async move {
                        pi_send_prompt(events, host_id, run2, prompt).await;
                    });
                }
            }
        }

        Ok(())
    }

    pub async fn decide_permission(
        &self,
        run_id: &str,
        actor: &str,
        request_id: &str,
        decision: &str,
    ) -> anyhow::Result<()> {
        self.decide_permission_with_action(run_id, actor, request_id, decision, None)
            .await
    }

    pub async fn decide_permission_with_action(
        &self,
        run_id: &str,
        actor: &str,
        request_id: &str,
        decision: &str,
        selected_action_id: Option<&str>,
    ) -> anyhow::Result<()> {
        let run = {
            let runs = self.runs.read().await;
            runs.get(run_id).cloned()
        }
        .context("unknown run_id")?;

        let pending = { run.pending_permission.lock().await.clone() };
        let Some(pending) = pending else {
            return Ok(());
        };
        if pending.request_id != request_id {
            return Ok(());
        }

        if let Some(rpc_id) = pending.rpc_request_id {
            // Idempotency: ignore duplicate request_id decisions.
            {
                let mut processed = run.processed_input_ids.lock().await;
                if processed.contains(request_id) {
                    return Ok(());
                }
                processed.insert(request_id.to_string());
            }

            let approved = match decision {
                "approve" => true,
                "deny" => false,
                _ => return Err(anyhow::anyhow!("invalid decision")),
            };

            // MCP elicitation: respond to the JSON-RPC request id.
            let result = json!({
                "action": if approved { "accept" } else { "decline" },
                "content": { "approved": approved }
            });
            let resp = json!({
                "jsonrpc": "2.0",
                "id": rpc_id,
                "result": result
            });
            {
                let mut w = run.writer.lock().await;
                w.write_all(resp.to_string().as_bytes())
                    .context("write elicitation response")?;
                w.write_all(b"\n").context("write newline")?;
                w.flush().ok();
            }

            {
                let mut awaiting = run.awaiting_input.lock().await;
                *awaiting = false;
            }
            {
                let mut pending = run.pending_permission.lock().await;
                *pending = None;
            }

            let decision_text = if approved { "approve" } else { "deny" };
            let redacted = self.redactor.redact(decision_text);
            let mut env = WsEnvelope::new(
                "run.input",
                json!({
                    "actor": actor,
                    "input_id": request_id,
                    "text_redacted": redacted.text_redacted,
                    "text_sha256": redacted.text_sha256
                }),
            );
            env.host_id = Some(self.host_id.clone());
            env.run_id = Some(run.run_id.clone());
            env.seq = Some(run.next_seq());
            let _ = self.events.send(env);

            return Ok(());
        }

        if let Some(serve) = pending.serve_permission.clone() {
            {
                let mut processed = run.processed_input_ids.lock().await;
                if processed.contains(request_id) {
                    return Ok(());
                }
                processed.insert(request_id.to_string());
            }

            let reply = match decision {
                "approve" => "once",
                "deny" => "reject",
                _ => {
                    if let Some(action_id) = selected_action_id
                        && let Some(actions) = pending.actions.as_ref()
                        && let Some(action) = actions.iter().find(|a| a.id == action_id)
                    {
                        match action.behavior {
                            Some(PermissionActionBehavior::Approve) => "once",
                            Some(PermissionActionBehavior::Deny)
                            | Some(PermissionActionBehavior::Abort) => "reject",
                            Some(PermissionActionBehavior::Custom) | None => {
                                return Err(anyhow::anyhow!("custom action has no serve mapping"));
                            }
                        }
                    } else {
                        return Err(anyhow::anyhow!("invalid decision"));
                    }
                }
            };

            let endpoint = crate::opencode_serve::global()
                .endpoint()
                .await
                .context("opencode serve not running")?;
            crate::opencode_serve::reply_permission(
                &endpoint,
                &serve.session_id,
                &serve.permission_id,
                reply,
            )
            .await?;

            {
                let mut awaiting = run.awaiting_input.lock().await;
                *awaiting = false;
            }
            {
                let mut pending = run.pending_permission.lock().await;
                *pending = None;
            }

            let redacted = self.redactor.redact(reply);
            let mut env = WsEnvelope::new(
                "run.input",
                json!({
                    "actor": actor,
                    "input_id": request_id,
                    "text_redacted": redacted.text_redacted,
                    "text_sha256": redacted.text_sha256
                }),
            );
            env.host_id = Some(self.host_id.clone());
            env.run_id = Some(run.run_id.clone());
            env.seq = Some(run.next_seq());
            let _ = self.events.send(env);

            return Ok(());
        }

        let text = match decision {
            "approve" => pending.approve_text.clone(),
            "deny" => pending.deny_text.clone(),
            _ => {
                let Some(action_id) = selected_action_id else {
                    return Err(anyhow::anyhow!("invalid decision"));
                };
                let Some(actions) = pending.actions.as_ref() else {
                    return Err(anyhow::anyhow!("invalid decision"));
                };
                let Some(action) = actions.iter().find(|a| a.id == action_id) else {
                    return Err(anyhow::anyhow!("unknown selected_action_id"));
                };
                match action.behavior {
                    Some(PermissionActionBehavior::Approve) => pending.approve_text.clone(),
                    Some(PermissionActionBehavior::Deny)
                    | Some(PermissionActionBehavior::Abort) => pending.deny_text.clone(),
                    Some(PermissionActionBehavior::Custom) | None => {
                        return Err(anyhow::anyhow!("custom action has no PTY mapping"));
                    }
                }
            }
        };

        self.send_input(run_id, actor, request_id, &text).await?;
        Ok(())
    }

    pub async fn stop_run(&self, run_id: &str, signal: &str) -> anyhow::Result<()> {
        let run = {
            let runs = self.runs.read().await;
            runs.get(run_id).cloned()
        }
        .context("unknown run_id")?;

        // For tmux-backed PTY runs, stop the tmux session rather than the client process.
        // - int: best-effort Ctrl-C to the pane
        // - term/kill: kill the session
        if let Some(session) = run.tmux_session.as_deref() {
            #[cfg(unix)]
            {
                let mut c = Command::new("tmux");
                if signal == "int" {
                    c.args(["send-keys", "-t", session, "C-c"]);
                } else {
                    c.args(["kill-session", "-t", session]);
                }
                let _ = c.status();
            }
            return Ok(());
        }

        if let Some(handle) = pi_handle(&run) {
            if signal == "int" {
                if let Err(e) = handle
                    .request(json!({ "type": "abort" }), Duration::from_secs(10))
                    .await
                {
                    tracing::warn!(run_id = %run.run_id, error = %e, "pi abort failed");
                    serve_emit_output(
                        &self.events,
                        &self.host_id,
                        &run,
                        "stderr",
                        format!("pi abort failed: {e:#}"),
                    );
                }
                return Ok(());
            }
            kill_pi_process(handle.pid(), signal);
            for _ in 0..20 {
                if !self.runs.read().await.contains_key(run_id) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            if self.runs.read().await.contains_key(run_id) {
                finalize_pi_run_exit(
                    self.runs.clone(),
                    self.events.clone(),
                    self.host_id.clone(),
                    run,
                    0,
                    true,
                )
                .await;
            }
            return Ok(());
        }

        if run.opencode_serve {
            let session_id = run.opencode_session_id.lock().ok().and_then(|v| v.clone());
            if let (Some(session_id), Some(endpoint)) =
                (session_id, crate::opencode_serve::global().endpoint().await)
            {
                // "int" cancels the current generation and keeps the run
                // alive; anything else tears the serve session down.
                // W2: surface abort/delete failures as stderr diagnostics
                // (old PTY path returned Err on kill failure).
                if let Err(e) = crate::opencode_serve::abort_session(&endpoint, &session_id).await {
                    tracing::warn!(run_id=%run.run_id, "serve abort failed: {e:#}");
                    serve_emit_output(
                        &self.events,
                        &self.host_id,
                        &run,
                        "stderr",
                        serve_stop_error_text("abort", &e),
                    );
                }
                if signal != "int"
                    && let Err(e) =
                        crate::opencode_serve::delete_session(&endpoint, &session_id).await
                {
                    tracing::warn!(run_id=%run.run_id, "serve delete failed: {e:#}");
                    serve_emit_output(
                        &self.events,
                        &self.host_id,
                        &run,
                        "stderr",
                        serve_stop_error_text("delete", &e),
                    );
                }
            }

            if signal == "int" {
                return Ok(());
            }

            finalize_serve_run_exit(
                self.runs.clone(),
                self.events.clone(),
                self.host_id.clone(),
                run,
                0,
            )
            .await;
            crate::opencode_serve::global().release().await;
            return Ok(());
        }

        #[cfg(unix)]
        {
            use nix::sys::signal::{Signal, kill};
            use nix::unistd::Pid;
            let sig = match signal {
                "kill" => Signal::SIGKILL,
                "int" => Signal::SIGINT,
                _ => Signal::SIGTERM,
            };
            kill(Pid::from_raw(run.pid), sig).context("kill")?;
        }

        Ok(())
    }

    pub async fn resize_run(&self, run_id: &str, cols: u16, rows: u16) -> anyhow::Result<()> {
        let run = {
            let runs = self.runs.read().await;
            runs.get(run_id).cloned()
        }
        .context("unknown run_id")?;

        // Serve-backed (opencode) runs don't have a PTY to resize.
        if run.opencode_serve {
            return Ok(());
        }

        // Structured (MCP) runs don't have a PTY to resize.
        let is_codex_mcp = { run.codex_mcp.lock().await.is_some() };
        if is_codex_mcp {
            return Ok(());
        }

        // Pi RPC runs don't have a PTY to resize.
        if run.pi.lock().ok().is_some_and(|guard| guard.is_some()) {
            return Ok(());
        }

        let cols = cols.clamp(2, 500);
        let rows = rows.clamp(1, 200);

        tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            let Some(pty) = run.pty.as_ref() else {
                return Ok(());
            };
            let pty = pty
                .lock()
                .map_err(|_| anyhow::anyhow!("pty lock poisoned"))?;
            pty.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("resize pty")?;
            Ok(())
        })
        .await??;

        Ok(())
    }

    pub async fn get_run_cwd(&self, run_id: &str) -> anyhow::Result<String> {
        let run = {
            let runs = self.runs.read().await;
            runs.get(run_id).cloned()
        }
        .context("unknown run_id")?;
        Ok(run.cwd.clone())
    }

    pub async fn emit_run_event(
        &self,
        run_id: &str,
        event_type: &str,
        data: serde_json::Value,
    ) -> anyhow::Result<()> {
        let run = {
            let runs = self.runs.read().await;
            runs.get(run_id).cloned()
        }
        .context("unknown run_id")?;

        let mut env = WsEnvelope::new(event_type, data);
        env.host_id = Some(self.host_id.clone());
        env.run_id = Some(run.run_id.clone());
        env.seq = Some(run.next_seq());
        let _ = self.events.send(env);
        Ok(())
    }

    pub async fn list_runs(&self) -> Vec<RunSummary> {
        let runs = {
            let map = self.runs.read().await;
            map.values().cloned().collect::<Vec<_>>()
        };

        let mut out = Vec::with_capacity(runs.len());
        for run in runs {
            let awaiting_input = *run.awaiting_input.lock().await;
            let pending_permission = run.pending_permission.lock().await.clone();
            out.push(RunSummary {
                run_id: run.run_id.clone(),
                pid: run.pid,
                tool: run.tool.clone(),
                cwd: run.cwd.clone(),
                awaiting_input,
                pending_request_id: pending_permission.map(|p| p.request_id),
            });
        }
        out
    }
}

#[derive(serde::Serialize, Clone)]
pub struct RunSummary {
    pub run_id: String,
    pub pid: i32,
    pub tool: String,
    pub cwd: String,
    pub awaiting_input: bool,
    pub pending_request_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{
        RunContextTracker, is_path_within_root, opencode_model_choices,
        opencode_structured_model_choices, parse_run_start_extensions,
        replace_top_level_model_value, restore_opencode_config_from_backup,
        set_opencode_default_model, set_opencode_default_model_at_path,
        validate_opencode_structured_model, validate_run_cwd,
    };
    use serde_json::json;
    use std::fs;

    // Serializes tests that mutate process env (XDG_CONFIG_HOME/HOME).
    // Without this, parallel tests racing on env observe each other's values.
    static ENV_SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct EnvVarGuard {
        name: &'static str,
        previous: Option<String>,
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl EnvVarGuard {
        fn set(name: &'static str, value: &str) -> Self {
            let lock = ENV_SERIAL.lock().unwrap_or_else(|e| e.into_inner());
            let previous = std::env::var(name).ok();
            unsafe {
                std::env::set_var(name, value);
            }
            Self {
                name,
                previous,
                _lock: lock,
            }
        }

        fn unset(name: &'static str) -> Self {
            let lock = ENV_SERIAL.lock().unwrap_or_else(|e| e.into_inner());
            let previous = std::env::var(name).ok();
            unsafe {
                std::env::remove_var(name);
            }
            Self {
                name,
                previous,
                _lock: lock,
            }
        }
    }

    impl Drop for EnvVarGuard {
        fn drop(&mut self) {
            match &self.previous {
                Some(value) => unsafe {
                    std::env::set_var(self.name, value);
                },
                None => unsafe {
                    std::env::remove_var(self.name);
                },
            }
        }
    }

    #[test]
    fn validate_run_cwd_rejects_missing_directory() {
        let missing = format!("/tmp/relay-missing-cwd-{}", uuid::Uuid::new_v4().simple());
        let err = validate_run_cwd(&missing).expect_err("missing cwd should error");
        assert!(err.to_string().contains("run cwd does not exist"));
    }

    #[test]
    fn validate_run_cwd_accepts_existing_directory() {
        let cwd = std::env::current_dir().expect("current_dir");
        validate_run_cwd(cwd.to_str().expect("utf8 cwd")).expect("existing cwd should pass");
    }

    #[test]
    fn opencode_model_choices_reads_provider_models_and_default() {
        let temp = std::env::temp_dir().join(format!(
            "relay-opencode-models-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let config_dir = temp.join("opencode");
        fs::create_dir_all(&config_dir).expect("create config dir");
        let config_path = config_dir.join("opencode.json");
        fs::write(
            &config_path,
            serde_json::to_string(&json!({
                "model": "cch-oai/gpt-5.4",
                "provider": {
                    "cch-oai": { "models": { "gpt-5.4": {}, "glm-5": {} } },
                    "cch-claude": { "models": { "claude-opus-4-6": {} } }
                }
            }))
            .expect("encode config"),
        )
        .expect("write config");

        let _xdg = EnvVarGuard::set("XDG_CONFIG_HOME", temp.to_str().expect("utf8 temp"));
        let (models, default_model) = opencode_model_choices().expect("model choices");
        assert_eq!(default_model.as_deref(), Some("cch-oai/gpt-5.4"));
        assert_eq!(
            models,
            vec![
                "cch-claude/claude-opus-4-6".to_string(),
                "cch-oai/glm-5".to_string(),
                "cch-oai/gpt-5.4".to_string(),
            ]
        );

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn opencode_structured_model_choices_filters_known_incompatible_models() {
        let temp = std::env::temp_dir().join(format!(
            "relay-opencode-structured-models-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let config_dir = temp.join("opencode");
        fs::create_dir_all(&config_dir).expect("create config dir");
        let config_path = config_dir.join("opencode.json");
        fs::write(
            &config_path,
            serde_json::to_string(&json!({
                "model": "cch-claude/claude-opus-4-6",
                "provider": {
                    "cch-oai": { "models": { "gpt-5.4": {}, "glm-5": {} } },
                    "cch-claude": { "models": { "claude-opus-4-6": {}, "claude-sonnet-4-6": {} } },
                    "cch-g": { "models": { "g3-flash-preview": {}, "g3-pro": {} } }
                }
            }))
            .expect("encode config"),
        )
        .expect("write config");

        let _xdg = EnvVarGuard::set("XDG_CONFIG_HOME", temp.to_str().expect("utf8 temp"));
        let (models, default_model, note) =
            opencode_structured_model_choices().expect("structured model choices");
        assert_eq!(
            models,
            vec![
                "cch-g/g3-pro".to_string(),
                "cch-oai/glm-5".to_string(),
                "cch-oai/gpt-5.4".to_string(),
            ]
        );
        assert_eq!(default_model, None);
        let note = note.as_deref().unwrap_or_default();
        assert!(note.contains("cch-claude"));
        assert!(note.contains("cch-g/g3-flash-preview"));

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn validate_opencode_structured_model_rejects_known_incompatible_model() {
        let err = validate_opencode_structured_model(Some("cch-claude/claude-opus-4-6"))
            .expect_err("cch-claude model should be rejected");
        assert!(err.to_string().contains("does not support model`") == false);
        assert!(err.to_string().contains("does not support model"));

        let err = validate_opencode_structured_model(Some("cch-g/g3-flash-preview"))
            .expect_err("cch-g model should be rejected");
        assert!(err.to_string().contains("cch-g/g3-flash-preview"));
    }

    #[test]
    fn serve_tool_transitions_emit_call_then_result() {
        use super::{ServeToolTransition, serve_tool_transitions};
        let running = json!({
            "id": "prt_1", "type": "tool", "callID": "call_1", "tool": "edit",
            "state": { "status": "running", "input": { "path": "a.ts" } }
        });
        assert_eq!(
            serve_tool_transitions(&running, false),
            vec![ServeToolTransition::Call {
                call_id: "call_1".to_string(),
                tool: "edit".to_string()
            }]
        );
        assert!(
            serve_tool_transitions(&running, true).is_empty(),
            "repeat running state must not re-emit call"
        );

        let done = json!({
            "id": "prt_1", "type": "tool", "callID": "call_1", "tool": "edit",
            "state": { "status": "completed", "input": {}, "output": "ok",
                       "title": "Edited a.ts", "metadata": {},
                       "time": { "start": 1, "end": 2 } }
        });
        assert_eq!(
            serve_tool_transitions(&done, true),
            vec![ServeToolTransition::ResultOk {
                call_id: "call_1".to_string(),
                tool: "edit".to_string()
            }]
        );
        // First sight already completed: call + result together (catch-up path).
        let both = serve_tool_transitions(&done, false);
        assert_eq!(both.len(), 2);
        assert!(matches!(both[0], ServeToolTransition::Call { .. }));
        assert!(matches!(both[1], ServeToolTransition::ResultOk { .. }));

        let failed = json!({
            "id": "prt_2", "type": "tool", "callID": "call_2", "tool": "bash",
            "state": { "status": "error", "input": {}, "error": "exit 1",
                       "time": { "start": 1, "end": 2 } }
        });
        assert_eq!(
            serve_tool_transitions(&failed, true),
            vec![ServeToolTransition::ResultErr {
                call_id: "call_2".to_string(),
                tool: "bash".to_string()
            }]
        );
    }

    #[test]
    fn serve_tool_transitions_ignore_non_tool_parts() {
        use super::serve_tool_transitions;
        let text = json!({ "id": "prt_9", "type": "text", "text": "hi" });
        assert!(serve_tool_transitions(&text, false).is_empty());
        let no_id = json!({ "type": "tool", "state": { "status": "completed" } });
        assert!(serve_tool_transitions(&no_id, false).is_empty());
    }

    #[test]
    fn serve_permission_summary_shapes() {
        use super::serve_permission_summary;
        let asked = json!({
            "permission": "edit", "patterns": ["**/*.ts"], "metadata": {}
        });
        let (name, args) = serve_permission_summary(&asked, false);
        assert_eq!(name, "edit");
        assert_eq!(args.get("detail").and_then(|v| v.as_str()), Some("**/*.ts"));
        let v2 = json!({ "action": "bash", "resources": ["ls -la"] });
        let (name, args) = serve_permission_summary(&v2, true);
        assert_eq!(name, "bash");
        assert_eq!(args.get("detail").and_then(|v| v.as_str()), Some("ls -la"));
    }

    use super::{Run, RunManager, ServePumpState, map_serve_event};
    use std::sync::Arc;

    fn test_serve_run(session_id: &str) -> (RunManager, Arc<Run>) {
        let redactor = Arc::new(relay_protocol::redaction::Redactor::new(&[]).expect("redactor"));
        let (tx, _rx) = tokio::sync::broadcast::channel(64);
        let manager = RunManager::new(
            "test-host".to_string(),
            "/tmp/relay-test.sock".to_string(),
            redactor,
            tx,
        );
        let run = Arc::new(Run {
            run_id: "run-test".to_string(),
            seq: std::sync::atomic::AtomicI64::new(0),
            pty: None,
            writer: tokio::sync::Mutex::new(Box::new(std::io::sink())),
            pid: 0,
            cwd: "/tmp".to_string(),
            tool: "opencode".to_string(),
            prompt_regex: crate::runners::base_prompt_regex("opencode"),
            awaiting_input: tokio::sync::Mutex::new(false),
            stdin_line_buf: tokio::sync::Mutex::new(Vec::new()),
            processed_input_ids: tokio::sync::Mutex::new(std::collections::HashSet::new()),
            session_allow_tools: tokio::sync::Mutex::new(std::collections::HashSet::new()),
            pending_permission: tokio::sync::Mutex::new(None),
            codex_mcp: tokio::sync::Mutex::new(None),
            codex_rpc_waiters: std::sync::Mutex::new(std::collections::HashMap::new()),
            codex_call_lock: tokio::sync::Mutex::new(()),
            opencode_serve: true,
            opencode_session_id: std::sync::Mutex::new(Some(session_id.to_string())),
            serve_sse_abort: std::sync::Mutex::new(None),
            pi: std::sync::Mutex::new(None),
            opencode_call_lock: tokio::sync::Mutex::new(()),
            opencode_model: None,
            tmux_session: None,
            default_approve_text: String::new(),
            default_deny_text: String::new(),
            context: std::sync::Mutex::new(RunContextTracker::default()),
        });
        (manager, run)
    }

    fn drain(
        rx: &mut tokio::sync::broadcast::Receiver<relay_protocol::WsEnvelope>,
    ) -> Vec<relay_protocol::WsEnvelope> {
        let mut out = Vec::new();
        while let Ok(env) = rx.try_recv() {
            out.push(env);
        }
        out
    }

    fn serve_event(etype: &str, payload: serde_json::Value) -> crate::opencode_serve::ServeEvent {
        crate::opencode_serve::ServeEvent {
            etype: etype.to_string(),
            payload,
        }
    }

    #[test]
    fn serve_stop_error_text_surfaces_op_and_cause() {
        let err = anyhow::anyhow!("http 500: boom");
        assert_eq!(
            super::serve_stop_error_text("abort", &err),
            "opencode abort failed: http 500: boom"
        );
        assert_eq!(
            super::serve_stop_error_text("delete", &err),
            "opencode delete failed: http 500: boom"
        );
    }

    #[tokio::test]
    async fn serve_concurrent_prompts_serialize_behind_call_lock() {
        let (_manager, run) = test_serve_run("ses_test");
        let guard = run.opencode_call_lock.lock().await;
        assert!(
            run.opencode_call_lock.try_lock().is_err(),
            "second prompt must wait behind opencode_call_lock (serialize-behind-lock semantics)"
        );
        drop(guard);
        assert!(run.opencode_call_lock.try_lock().is_ok());
    }

    #[tokio::test]
    async fn serve_delta_reaches_broadcast_receiver() {
        let (manager, run) = test_serve_run("ses_test");
        let mut rx = manager.subscribe();
        let mut state = ServePumpState::default();

        // Assistant role learned first (mirrors live message.updated order).
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({
                    "sessionID": "ses_test",
                    "info": { "id": "msg_a", "role": "assistant", "sessionID": "ses_test" }
                }),
            ),
        )
        .await;
        assert!(drain(&mut rx).is_empty());

        // Live shape from 08:08:27 probe: must produce exactly one run.output.
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.part.delta",
                json!({
                    "sessionID": "ses_test",
                    "messageID": "msg_a",
                    "partID": "prt_1",
                    "field": "text",
                    "delta": "2E_DETAIL"
                }),
            ),
        )
        .await;
        let got = drain(&mut rx);
        assert_eq!(got.len(), 1, "delta must emit one envelope, got {got:?}");
        assert_eq!(got[0].r#type, "run.output");
        assert_eq!(
            got[0].data.get("text").and_then(|v| v.as_str()),
            Some("2E_DETAIL")
        );
        assert_eq!(got[0].run_id.as_deref(), Some("run-test"));

        // Final full-text part for the already-streamed part: no duplicate.
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.part.updated",
                json!({
                    "sessionID": "ses_test",
                    "part": {
                        "id": "prt_1", "messageID": "msg_a", "sessionID": "ses_test",
                        "type": "text", "text": "E2E_DETAIL"
                    }
                }),
            ),
        )
        .await;
        assert!(drain(&mut rx).is_empty());

        // Fresh unseen text part (role unknown): emits full text once.
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.part.updated",
                json!({
                    "sessionID": "ses_test",
                    "part": {
                        "id": "prt_9", "messageID": "msg_a", "sessionID": "ses_test",
                        "type": "text", "text": "hello"
                    }
                }),
            ),
        )
        .await;
        let got = drain(&mut rx);
        assert_eq!(got.len(), 1);
        assert_eq!(
            got[0].data.get("text").and_then(|v| v.as_str()),
            Some("hello")
        );
    }

    #[tokio::test]
    async fn serve_permission_asked_reaches_broadcast_receiver() {
        let (manager, run) = test_serve_run("ses_test");
        let mut rx = manager.subscribe();
        let mut state = ServePumpState::default();

        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "permission.asked",
                json!({
                    "id": "per_1",
                    "sessionID": "ses_test",
                    "permission": "edit",
                    "patterns": ["**/*.ts"],
                    "metadata": {},
                    "always": []
                }),
            ),
        )
        .await;
        let got = drain(&mut rx);
        let types = got.iter().map(|e| e.r#type.as_str()).collect::<Vec<_>>();
        assert!(types.contains(&"run.permission_requested"), "got {types:?}");
        assert!(types.contains(&"run.awaiting_input"), "got {types:?}");
        assert!(*run.awaiting_input.lock().await);
        let pending = run.pending_permission.lock().await;
        let serve = pending
            .as_ref()
            .and_then(|p| p.serve_permission.clone())
            .expect("serve pending stored");
        assert_eq!(serve.permission_id, "per_1");
    }

    #[tokio::test]
    async fn serve_foreign_session_events_are_ignored() {
        let (manager, run) = test_serve_run("ses_test");
        let mut rx = manager.subscribe();
        let mut state = ServePumpState::default();

        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.part.delta",
                json!({
                    "sessionID": "ses_OTHER",
                    "messageID": "msg_x",
                    "partID": "prt_x",
                    "field": "text",
                    "delta": "nope"
                }),
            ),
        )
        .await;
        assert!(drain(&mut rx).is_empty());
    }

    // --- set default model (WEB-078 Phase 3) ---

    const SET_MODEL_FIXTURE: &str = "{\n  \"model\": \"cch-oai/gpt-5.4\",\n  \"small_model\": \"cch-oai/glm-5\",\n  \"desc\": \"brace } and quote \\\" inside { string\",\n  \"provider\": {\n    \"cch-oai\": {\n      \"models\": {\n        \"gpt-5.4\": { \"name\": \"GPT\", \"model\": \"nested-must-stay\" },\n        \"glm-5\": {}\n      }\n    }\n  }\n}";

    fn temp_config_path(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "relay-opencode-{tag}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let config_dir = dir.join("opencode");
        fs::create_dir_all(&config_dir).expect("create config dir");
        (dir, config_dir.join("opencode.json"))
    }

    fn backup_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        fs::read_dir(dir)
            .expect("read dir")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.contains(".bak-"))
                    .unwrap_or(false)
            })
            .collect()
    }

    #[test]
    fn replace_top_level_model_splices_only_value_span() {
        let got = replace_top_level_model_value(SET_MODEL_FIXTURE, "cch-oai/glm-5")
            .expect("splice must succeed");
        let expected = SET_MODEL_FIXTURE.replace("\"cch-oai/gpt-5.4\"", "\"cch-oai/glm-5\"");
        assert_eq!(got, expected);
        // Nested lookalikes must be untouched.
        assert!(got.contains("\"small_model\": \"cch-oai/glm-5\""));
        assert!(got.contains("\"model\": \"nested-must-stay\""));
        assert!(got.contains("brace } and quote \\\" inside { string"));
        let parsed: serde_json::Value = serde_json::from_str(&got).expect("valid json");
        assert_eq!(
            parsed.get("model").and_then(|v| v.as_str()),
            Some("cch-oai/glm-5")
        );
    }

    #[test]
    fn replace_top_level_model_missing_key_returns_none() {
        let raw = "{\"provider\": {\"cch-oai\": {\"models\": {\"glm-5\": {}}}}}";
        assert!(replace_top_level_model_value(raw, "cch-oai/glm-5").is_none());
    }

    #[test]
    fn replace_top_level_model_splices_null_value() {
        let got = replace_top_level_model_value("{\"model\": null, \"a\": 1}", "cch-oai/glm-5")
            .expect("null value must splice");
        assert_eq!(got, "{\"model\": \"cch-oai/glm-5\", \"a\": 1}");
    }

    #[test]
    fn set_default_model_writes_and_backs_up() {
        let (temp, config_path) = temp_config_path("setmodel-ok");
        fs::write(&config_path, SET_MODEL_FIXTURE).expect("write fixture");

        let outcome = set_opencode_default_model_at_path(&config_path, "cch-oai/glm-5")
            .expect("set default model");
        assert_eq!(outcome.previous_model.as_deref(), Some("cch-oai/gpt-5.4"));
        assert_eq!(outcome.new_model, "cch-oai/glm-5");
        assert_eq!(
            outcome.backup_path.parent(),
            config_path.parent(),
            "backup must live next to opencode.json"
        );
        let backup_name = outcome
            .backup_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        assert!(
            backup_name.starts_with("opencode.json.bak-"),
            "backup name carries timestamp suffix, got {backup_name}"
        );
        assert_eq!(
            fs::read_to_string(&outcome.backup_path).expect("read backup"),
            SET_MODEL_FIXTURE,
            "backup must hold the pre-write bytes"
        );

        let expected = SET_MODEL_FIXTURE.replace("\"cch-oai/gpt-5.4\"", "\"cch-oai/glm-5\"");
        assert_eq!(
            fs::read_to_string(&config_path).expect("read config"),
            expected,
            "only the top-level model value may change"
        );

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn set_default_model_rejects_unknown_model_and_leaves_file_untouched() {
        let (temp, config_path) = temp_config_path("setmodel-bad");
        fs::write(&config_path, SET_MODEL_FIXTURE).expect("write fixture");
        let config_dir = config_path.parent().expect("parent").to_path_buf();

        let err = set_opencode_default_model_at_path(&config_path, "nope/nothing")
            .expect_err("unknown model must be rejected");
        assert!(
            err.to_string().contains("unknown model"),
            "unexpected error: {err:#}"
        );
        assert_eq!(
            fs::read_to_string(&config_path).expect("read config"),
            SET_MODEL_FIXTURE,
            "rejected write must not touch the file"
        );
        assert!(
            backup_files(&config_dir).is_empty(),
            "rejected write must not create a backup"
        );

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn set_default_model_rejects_empty_model() {
        let (temp, config_path) = temp_config_path("setmodel-empty");
        fs::write(&config_path, SET_MODEL_FIXTURE).expect("write fixture");

        let err = set_opencode_default_model_at_path(&config_path, "   ")
            .expect_err("empty model must be rejected");
        assert!(
            err.to_string().contains("empty"),
            "unexpected error: {err:#}"
        );
        assert_eq!(
            fs::read_to_string(&config_path).expect("read"),
            SET_MODEL_FIXTURE
        );

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn set_default_model_rejects_corrupt_config_without_backup() {
        let (temp, config_path) = temp_config_path("setmodel-corrupt");
        fs::write(&config_path, "{not json").expect("write corrupt");
        let config_dir = config_path.parent().expect("parent").to_path_buf();

        let err = set_opencode_default_model_at_path(&config_path, "cch-oai/glm-5")
            .expect_err("corrupt config must be rejected");
        assert!(
            err.to_string().contains("parse"),
            "unexpected error: {err:#}"
        );
        assert_eq!(fs::read_to_string(&config_path).expect("read"), "{not json");
        assert!(backup_files(&config_dir).is_empty());

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn set_default_model_missing_file_errors() {
        let (temp, config_path) = temp_config_path("setmodel-missing");
        let err = set_opencode_default_model_at_path(&config_path, "cch-oai/glm-5")
            .expect_err("missing file must error");
        assert!(
            err.to_string().contains("opencode config"),
            "unexpected error: {err:#}"
        );

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn set_default_model_missing_key_inserts_model() {
        let (temp, config_path) = temp_config_path("setmodel-insert");
        let raw = "{\n  \"provider\": {\n    \"cch-oai\": {\n      \"models\": {\n        \"gpt-5.4\": {},\n        \"glm-5\": {}\n      }\n    }\n  }\n}";
        fs::write(&config_path, raw).expect("write fixture");

        let outcome = set_opencode_default_model_at_path(&config_path, "cch-oai/glm-5")
            .expect("insert missing model");
        assert_eq!(outcome.previous_model, None);
        let expected = "{\n  \"model\": \"cch-oai/glm-5\",\n  \"provider\": {\n    \"cch-oai\": {\n      \"models\": {\n        \"gpt-5.4\": {},\n        \"glm-5\": {}\n      }\n    }\n  }\n}";
        assert_eq!(fs::read_to_string(&config_path).expect("read"), expected);

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn set_default_model_duplicate_keys_collapse() {
        let (temp, config_path) = temp_config_path("setmodel-dup");
        let raw = "{\"model\": \"cch-oai/gpt-5.4\", \"z\": 1, \"model\": \"cch-oai/gpt-5.4\", \"provider\": {\"cch-oai\": {\"models\": {\"gpt-5.4\": {}, \"glm-5\": {}}}}}";
        fs::write(&config_path, raw).expect("write fixture");

        set_opencode_default_model_at_path(&config_path, "cch-oai/glm-5")
            .expect("duplicate keys must collapse via fallback");
        let got = fs::read_to_string(&config_path).expect("read");
        let parsed: serde_json::Value = serde_json::from_str(&got).expect("valid json");
        assert_eq!(
            parsed.get("model").and_then(|v| v.as_str()),
            Some("cch-oai/glm-5")
        );
        assert_eq!(
            got.matches("\"model\"").count(),
            1,
            "fallback must leave a single model key: {got}"
        );

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn restore_opencode_config_from_backup_recovers_bytes() {
        let (temp, config_path) = temp_config_path("setmodel-restore");
        fs::write(&config_path, SET_MODEL_FIXTURE).expect("write fixture");
        let backup_path = config_path.with_file_name("opencode.json.bak-manual");
        fs::copy(&config_path, &backup_path).expect("manual backup");
        fs::write(&config_path, "{broken").expect("corrupt config");

        restore_opencode_config_from_backup(&config_path, &backup_path)
            .expect("restore must succeed");
        assert_eq!(
            fs::read_to_string(&config_path).expect("read"),
            SET_MODEL_FIXTURE
        );

        fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn set_default_model_wrapper_resolves_xdg_config_home() {
        let (temp, config_path) = temp_config_path("setmodel-wrapper");
        fs::write(&config_path, SET_MODEL_FIXTURE).expect("write fixture");
        let _xdg = EnvVarGuard::set("XDG_CONFIG_HOME", temp.to_str().expect("utf8 temp"));

        let outcome =
            set_opencode_default_model("cch-oai/glm-5").expect("wrapper must resolve path");
        assert_eq!(outcome.new_model, "cch-oai/glm-5");
        assert_eq!(
            fs::read_to_string(temp.join("opencode").join("opencode.json")).expect("read"),
            SET_MODEL_FIXTURE.replace("\"cch-oai/gpt-5.4\"", "\"cch-oai/glm-5\"")
        );

        fs::remove_dir_all(&temp).ok();
    }
    #[test]
    fn parse_run_start_extensions_accepts_valid_host_fields() {
        let data = json!({
            "request_id": "req_1",
            "tool": "opencode",
            "cmd": "opencode",
            "thread_id": "thr_abc",
            "provider_session_id": "ps_abc",
            "provider_session": {
                "provider": "opencode",
                "native_session_id": "ses_1",
                "locator_kind": "provider_api",
                "locator": "ses_1"
            },
            "context_cleared": {
                "previous_run_id": "run_1",
                "previous_provider_session_id": null
            },
            "initial_input": {
                "input_id": "inp_1",
                "actor": "web",
                "text": "hello"
            }
        });
        let ext = parse_run_start_extensions(&data).expect("valid extensions");
        assert_eq!(ext.thread_id.as_deref(), Some("thr_abc"));
        assert_eq!(ext.provider_session_id.as_deref(), Some("ps_abc"));
        assert_eq!(ext.provider_session.as_ref().unwrap().locator, "ses_1");
        let cleared = ext.context_cleared.as_ref().unwrap();
        assert_eq!(cleared.previous_run_id.as_deref(), Some("run_1"));
        assert!(cleared.previous_provider_session_id.is_none());
        assert_eq!(ext.initial_input.as_ref().unwrap().input_id, "inp_1");
    }

    #[test]
    fn parse_run_start_extensions_rejects_malformed_fields() {
        let bad_thread = json!({ "thread_id": "bad id!" });
        assert_eq!(
            parse_run_start_extensions(&bad_thread)
                .unwrap_err()
                .to_string(),
            "invalid_thread_id"
        );
        let bad_ps = json!({
            "provider_session": {
                "provider": "opencode",
                "native_session_id": "ses_1",
                "locator_kind": "provider_api",
                "locator": "../escape"
            }
        });
        assert!(
            parse_run_start_extensions(&bad_ps)
                .unwrap_err()
                .to_string()
                .starts_with("invalid_provider_session")
        );
        let bad_handoff = json!({ "handoff_snapshot_path": "relative/path.md" });
        assert_eq!(
            parse_run_start_extensions(&bad_handoff)
                .unwrap_err()
                .to_string(),
            "invalid_handoff_snapshot_path"
        );
        let bad_input = json!({
            "initial_input": { "input_id": "inp_1", "text": "" }
        });
        assert!(
            parse_run_start_extensions(&bad_input)
                .unwrap_err()
                .to_string()
                .starts_with("invalid_initial_input")
        );
    }

    #[test]
    fn path_within_root_requires_containment() {
        let root = std::env::temp_dir().join(format!(
            "relay-root-check-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let inside = root.join("sub");
        let outside = std::env::temp_dir().join(format!(
            "relay-outside-check-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&inside).expect("mkdir inside");
        fs::create_dir_all(&outside).expect("mkdir outside");
        assert!(is_path_within_root(&root, &inside));
        assert!(is_path_within_root(&root, &root));
        assert!(!is_path_within_root(&root, &outside));
        fs::remove_dir_all(&root).ok();
        fs::remove_dir_all(&outside).ok();
    }

    #[tokio::test]
    async fn context_message_updated_skips_in_progress_zero_estimate() {
        let (manager, run) = test_serve_run("ses_in_progress");
        let mut rx = manager.subscribe();
        let mut state = ServePumpState::default();
        let in_progress = json!({
            "id": "msg_a", "role": "assistant", "sessionID": "ses_in_progress",
            "providerID": "openai", "modelID": "gpt-5",
            "tokens": { "input": 0, "output": 0, "reasoning": 0, "cache": { "read": 0, "write": 0 } }
        });
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({"sessionID": "ses_in_progress", "info": in_progress}),
            ),
        )
        .await;
        assert!(drain(&mut rx).iter().all(|e| e.r#type != "run.context"));

        let completed = json!({
            "id": "msg_a", "role": "assistant", "sessionID": "ses_in_progress",
            "providerID": "openai", "modelID": "gpt-5",
            "time": { "created": 1, "completed": 2 }, "finish": "stop",
            "tokens": { "input": 100, "output": 7, "cache": { "read": 20, "write": 3 } }
        });
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({"sessionID": "ses_in_progress", "info": completed}),
            ),
        )
        .await;
        let ctx: Vec<_> = drain(&mut rx)
            .into_iter()
            .filter(|e| e.r#type == "run.context")
            .collect();
        assert_eq!(ctx.len(), 1);
        assert_eq!(ctx[0].data["state"], "estimate");
        assert_eq!(ctx[0].data["used_tokens"], 123);
    }

    #[tokio::test]
    async fn context_message_updated_emits_estimate_and_degrades_by_closed_reason() {
        let (manager, run) = test_serve_run("ses_test");
        let mut rx = manager.subscribe();
        let mut state = ServePumpState::default();

        let valid_info = json!({
            "id": "msg_a", "role": "assistant", "sessionID": "ses_test",
            "providerID": "openai", "modelID": "gpt-5",
            "model": { "limit": { "context": 200000 } },
            "tokens": {
                "input": 1000, "output": 99999, "reasoning": 42,
                "cache": { "read": 200, "write": 30 }
            }
        });
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({"sessionID": "ses_test", "info": valid_info}),
            ),
        )
        .await;
        let events = drain(&mut rx);
        let ctx_events: Vec<_> = events
            .iter()
            .filter(|e| e.r#type == "run.context")
            .collect();
        assert_eq!(ctx_events.len(), 1, "events={events:?}");
        let data = &ctx_events[0].data;
        assert_eq!(data["state"], "estimate");
        assert_eq!(
            data["used_tokens"], 1230,
            "input+cache.read+cache.write, not output"
        );
        assert_eq!(data["window_tokens"], 200000);
        assert_eq!(data["model"], "openai/gpt-5");
        assert!(data.get("percent").is_none());
        assert!(data.get("reason").is_none());

        // Same fact repeated (new captured_at) is suppressed host-side.
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({"sessionID": "ses_test", "info": valid_info}),
            ),
        )
        .await;
        assert!(drain(&mut rx).iter().all(|e| e.r#type != "run.context"));

        // Malformed tokens -> unknown extraction_failed, repeated is deduped.
        let bad_info = json!({
            "id": "msg_b", "role": "assistant", "sessionID": "ses_test",
            "tokens": { "input": 10, "cache": { "read": 1 } }
        });
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({"sessionID": "ses_test", "info": bad_info.clone()}),
            ),
        )
        .await;
        let events = drain(&mut rx);
        let ctx_events: Vec<_> = events
            .iter()
            .filter(|e| e.r#type == "run.context")
            .collect();
        assert_eq!(ctx_events.len(), 1);
        assert_eq!(ctx_events[0].data["state"], "unknown");
        assert_eq!(ctx_events[0].data["reason"], "extraction_failed");
        for forbidden in ["used_tokens", "window_tokens", "percent", "categories"] {
            assert!(ctx_events[0].data.get(forbidden).is_none());
        }
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({"sessionID": "ses_test", "info": bad_info}),
            ),
        )
        .await;
        assert!(drain(&mut rx).iter().all(|e| e.r#type != "run.context"));

        // Model switch -> unknown model_changed with new model, then valid snapshot.
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "session.next.model.switched",
                json!({
                    "sessionID": "ses_test",
                    "model": { "providerID": "openai", "modelID": "gpt-6" }
                }),
            ),
        )
        .await;
        let events = drain(&mut rx);
        let ctx_events: Vec<_> = events
            .iter()
            .filter(|e| e.r#type == "run.context")
            .collect();
        assert_eq!(ctx_events.len(), 1);
        assert_eq!(ctx_events[0].data["reason"], "model_changed");
        assert_eq!(ctx_events[0].data["model"], "openai/gpt-6");

        let new_info = json!({
            "id": "msg_c", "role": "assistant", "sessionID": "ses_test",
            "providerID": "openai", "modelID": "gpt-6",
            "tokens": { "input": 40, "cache": { "read": 0, "write": 0 } }
        });
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({"sessionID": "ses_test", "info": new_info}),
            ),
        )
        .await;
        let events = drain(&mut rx);
        let ctx_events: Vec<_> = events
            .iter()
            .filter(|e| e.r#type == "run.context")
            .collect();
        assert_eq!(ctx_events.len(), 1);
        assert_eq!(ctx_events[0].data["state"], "estimate");
        assert_eq!(ctx_events[0].data["used_tokens"], 40);
        assert!(
            ctx_events[0].data.get("window_tokens").is_none(),
            "unknown window omitted"
        );
    }

    #[tokio::test]
    async fn context_compaction_events_settle_and_transition_unknown() {
        let (manager, run) = test_serve_run("ses_test");
        let mut rx = manager.subscribe();
        let mut state = ServePumpState::default();

        let valid_info = json!({
            "id": "msg_a", "role": "assistant", "sessionID": "ses_test",
            "tokens": { "input": 500, "cache": { "read": 0, "write": 0 } }
        });
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({"sessionID": "ses_test", "info": valid_info}),
            ),
        )
        .await;
        assert_eq!(
            drain(&mut rx)
                .iter()
                .filter(|e| e.r#type == "run.context")
                .count(),
            1
        );

        // started alone emits nothing; ended emits compaction + unknown after_compaction.
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "session.next.compaction.started",
                json!({"sessionID": "ses_test", "reason": "auto"}),
            ),
        )
        .await;
        assert!(drain(&mut rx).is_empty());

        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "session.next.compaction.ended",
                json!({
                    "sessionID": "ses_test",
                    "tokensAfter": 120,
                    "turnsCovered": 2
                }),
            ),
        )
        .await;
        let events = drain(&mut rx);
        let compaction = events
            .iter()
            .find(|e| e.r#type == "run.compaction")
            .expect("run.compaction");
        assert_eq!(compaction.data["trigger"], "auto");
        assert_eq!(compaction.data["tokens_before"], 500);
        assert_eq!(compaction.data["tokens_after"], 120);
        assert_eq!(compaction.data["turns_covered"], 2);
        assert!(compaction.data.get("percent").is_none());
        let unknown = events
            .iter()
            .find(|e| e.r#type == "run.context")
            .expect("after_compaction run.context");
        assert_eq!(unknown.data["state"], "unknown");
        assert_eq!(unknown.data["reason"], "after_compaction");
        assert!(unknown.data.get("used_tokens").is_none());
        assert!(unknown.data.get("window_tokens").is_none());

        // New valid snapshot clears suppression; manual compaction settled on idle
        // before turn terminal, then late ended is ignored.
        let next_info = json!({
            "id": "msg_b", "role": "assistant", "sessionID": "ses_test",
            "tokens": { "input": 700, "cache": { "read": 0, "write": 0 } }
        });
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "message.updated",
                json!({"sessionID": "ses_test", "info": next_info}),
            ),
        )
        .await;
        assert!(drain(&mut rx).iter().any(|e| e.r#type == "run.context"));
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "session.next.compaction.started",
                json!({"sessionID": "ses_test", "reason": "manual"}),
            ),
        )
        .await;
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event("session.idle", json!({"sessionID": "ses_test"})),
        )
        .await;
        let events = drain(&mut rx);
        let compaction = events
            .iter()
            .find(|e| e.r#type == "run.compaction")
            .expect("settled compaction");
        assert_eq!(compaction.data["trigger"], "provider_command");
        assert_eq!(compaction.data["tokens_before"], 700);
        // Unavailable optional fields are omitted, never filled with 0.
        assert!(compaction.data.get("tokens_after").is_none());
        assert!(compaction.data.get("turns_covered").is_none());
        let unknown = events
            .iter()
            .find(|e| e.r#type == "run.context")
            .expect("after_compaction run.context");
        assert_eq!(unknown.data["reason"], "after_compaction");
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "session.next.compaction.ended",
                json!({"sessionID": "ses_test", "tokensAfter": 80}),
            ),
        )
        .await;
        assert!(drain(&mut rx).iter().all(|e| e.r#type != "run.compaction"));
    }

    #[tokio::test]
    async fn context_unknown_dedupe_and_clear_initial_state() {
        let (manager, run) = test_serve_run("ses_test");
        let mut rx = manager.subscribe();
        super::emit_context_unknown(
            &manager.events,
            &manager.host_id,
            &run,
            relay_protocol::RunContextUnknownReason::AfterClear,
            None,
        );
        super::emit_context_unknown(
            &manager.events,
            &manager.host_id,
            &run,
            relay_protocol::RunContextUnknownReason::AfterClear,
            None,
        );
        let events = drain(&mut rx);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data["state"], "unknown");
        assert_eq!(events[0].data["reason"], "after_clear");
        assert!(events[0].data.get("used_tokens").is_none());
        super::emit_context_unknown(
            &manager.events,
            &manager.host_id,
            &run,
            relay_protocol::RunContextUnknownReason::NewRun,
            None,
        );
        let events = drain(&mut rx);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data["reason"], "new_run");
    }
    #[tokio::test]
    async fn serve_todo_updated_maps_normalizes_and_dedupes() {
        let (manager, run) = test_serve_run("ses_test");
        let mut rx = manager.subscribe();
        let mut state = ServePumpState::default();

        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "todo.updated",
                json!({
                    "sessionID": "ses_test",
                    "todos": [
                        { "content": "  阶段一  ", "status": "in_progress", "priority": "high" },
                        { "content": "   ", "status": "pending", "priority": "low" }
                    ]
                }),
            ),
        )
        .await;
        let got = drain(&mut rx);
        assert_eq!(got.len(), 1, "todo.updated must emit one run.todo: {got:?}");
        assert_eq!(got[0].r#type, "run.todo");
        assert_eq!(got[0].run_id.as_deref(), Some("run-test"));
        let todos = got[0].data["todos"].as_array().expect("todos array");
        assert_eq!(todos.len(), 1);
        assert_eq!(todos[0]["content"], "阶段一");
        assert_eq!(todos[0]["status"], "in_progress");
        assert_eq!(todos[0]["priority"], "high");

        // Identical payload is deduped.
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "todo.updated",
                json!({
                    "sessionID": "ses_test",
                    "todos": [{ "content": "阶段一", "status": "in_progress", "priority": "high" }]
                }),
            ),
        )
        .await;
        assert!(drain(&mut rx).is_empty());

        // Completed refresh emits a new event and empty structured todo stays [].
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "todo.updated",
                json!({
                    "sessionID": "ses_test",
                    "todos": [{ "content": "阶段一", "status": "completed", "priority": "high" }]
                }),
            ),
        )
        .await;
        let got = drain(&mut rx);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].data["todos"][0]["status"], "completed");

        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event("todo.updated", json!({ "sessionID": "ses_test", "todos": [] })),
        )
        .await;
        let got = drain(&mut rx);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].data["todos"], json!([]));

        // Another OpenCode session's todo must be ignored.
        map_serve_event(
            &manager,
            &run,
            &mut state,
            &serve_event(
                "todo.updated",
                json!({ "sessionID": "ses_other", "todos": [{ "content": "x", "status": "pending", "priority": "low" }] }),
            ),
        )
        .await;
        assert!(drain(&mut rx).is_empty());
    }

}
