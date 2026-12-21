//! Pi Coding Agent RPC runtime (`pi --mode rpc`).
//!
//! Pi speaks newline-delimited JSON over stdin/stdout. Requests carry a
//! client-chosen `id` and receive a `response` record with the same `id`;
//! session events are unsolicited records (usually without `id`). This module
//! owns the child process plumbing and pure payload parsers; `run_manager`
//! maps Pi events onto Relay's existing `run.*` event stream.

use anyhow::Context;
use serde_json::{Value as JsonValue, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot};

const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Handle for sending RPC commands to a live Pi process.
#[derive(Clone)]
pub struct PiRpcHandle {
    cmd_tx: mpsc::UnboundedSender<JsonValue>,
    pending: Arc<StdMutex<HashMap<String, oneshot::Sender<JsonValue>>>>,
    next_id: Arc<AtomicU64>,
    pid: u32,
}

impl PiRpcHandle {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    fn next_request_id(&self) -> String {
        let n = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        format!("relay-{n}")
    }

    fn enqueue(&self, value: JsonValue) -> anyhow::Result<()> {
        self.cmd_tx
            .send(value)
            .map_err(|_| anyhow::anyhow!("pi rpc stdin closed"))
    }

    /// Send a command with a generated `id` and await its matching response.
    pub async fn request(
        &self,
        mut command: JsonValue,
        timeout: Duration,
    ) -> anyhow::Result<JsonValue> {
        let id = self.next_request_id();
        let Some(obj) = command.as_object_mut() else {
            anyhow::bail!("pi rpc command must be a JSON object");
        };
        obj.insert("id".to_string(), JsonValue::String(id.clone()));

        let (tx, rx) = oneshot::channel();
        {
            let mut pending = self
                .pending
                .lock()
                .map_err(|_| anyhow::anyhow!("pi rpc pending lock poisoned"))?;
            pending.insert(id.clone(), tx);
        }
        if let Err(e) = self.enqueue(command) {
            if let Ok(mut pending) = self.pending.lock() {
                pending.remove(&id);
            }
            return Err(e);
        }
        match tokio::time::timeout(timeout, rx).await {
            Ok(res) => res.map_err(|_| anyhow::anyhow!("pi rpc response channel closed")),
            Err(_) => {
                if let Ok(mut pending) = self.pending.lock() {
                    pending.remove(&id);
                }
                Err(anyhow::anyhow!(
                    "pi rpc request timed out after {timeout:?}"
                ))
            }
        }
    }

    pub async fn request_default(&self, command: JsonValue) -> anyhow::Result<JsonValue> {
        self.request(command, DEFAULT_REQUEST_TIMEOUT).await
    }

    /// Response to an `extension_ui_request` dialog (one-way on our side).
    pub fn respond_extension(&self, id: &str, mut response: JsonValue) -> anyhow::Result<()> {
        if let Some(obj) = response.as_object_mut() {
            obj.insert(
                "type".to_string(),
                JsonValue::String("extension_ui_response".to_string()),
            );
            obj.insert("id".to_string(), JsonValue::String(id.to_string()));
        }
        self.enqueue(response)
    }
}

/// A spawned Pi RPC child and its event/exit plumbing.
pub struct SpawnedPi {
    pub handle: PiRpcHandle,
    pub events_rx: mpsc::UnboundedReceiver<JsonValue>,
    pub exit_rx: oneshot::Receiver<i32>,
}

/// Spawn `bin` with `args` in `cwd` and wire JSONL framing.
pub async fn spawn_rpc(bin: &str, args: &[String], cwd: &str) -> anyhow::Result<SpawnedPi> {
    let mut command = Command::new(bin);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(false);
    let mut child = command
        .spawn()
        .with_context(|| format!("spawn pi rpc: {bin}"))?;
    let pid = child.id().context("pi rpc child missing pid")?;

    let stdin = child.stdin.take().context("take pi stdin")?;
    let stdout = child.stdout.take().context("take pi stdout")?;
    let stderr = child.stderr.take().context("take pi stderr")?;

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<JsonValue>();
    tokio::spawn(async move {
        let mut stdin = stdin;
        while let Some(value) = cmd_rx.recv().await {
            let Ok(mut line) = serde_json::to_string(&value) else {
                continue;
            };
            line.push('\n');
            if stdin.write_all(line.as_bytes()).await.is_err() {
                break;
            }
            if stdin.flush().await.is_err() {
                break;
            }
        }
    });

    let pending: Arc<StdMutex<HashMap<String, oneshot::Sender<JsonValue>>>> =
        Arc::new(StdMutex::new(HashMap::new()));
    let (events_tx, events_rx) = mpsc::unbounded_channel::<JsonValue>();
    let reader_pending = pending.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        loop {
            match lines.next_line().await {
                Ok(Some(line)) => {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    let Ok(record) = serde_json::from_str::<JsonValue>(line) else {
                        tracing::warn!("pi rpc emitted non-JSON stdout line");
                        continue;
                    };
                    if record.get("type").and_then(JsonValue::as_str) == Some("response")
                        && let Some(id) = record.get("id").and_then(JsonValue::as_str)
                    {
                        let waiter = reader_pending
                            .lock()
                            .ok()
                            .and_then(|mut map| map.remove(id));
                        if let Some(tx) = waiter {
                            let _ = tx.send(record);
                            continue;
                        }
                    }
                    if events_tx.send(record).is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    tracing::warn!(error = %e, "pi rpc stdout read failed");
                    break;
                }
            }
        }
    });

    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let line = line.trim();
            if !line.is_empty() {
                tracing::debug!(target: "relay_hostd::pi_rpc", "{}", truncate_line(line, 500));
            }
        }
    });

    let (exit_tx, exit_rx) = oneshot::channel::<i32>();
    tokio::spawn(async move {
        let code = match child.wait().await {
            Ok(status) => status.code().unwrap_or(1),
            Err(_) => 1,
        };
        let _ = exit_tx.send(code);
    });

    Ok(SpawnedPi {
        handle: PiRpcHandle {
            cmd_tx,
            pending,
            next_id: Arc::new(AtomicU64::new(0)),
            pid,
        },
        events_rx,
        exit_rx,
    })
}

fn truncate_line(line: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in line.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

/// Runtime state persisted on `Run` while a Pi RPC process is active.
pub struct PiRunState {
    pub handle: PiRpcHandle,
    pub session_file: Option<String>,
    pub model: Option<String>,
    pub context_window: Option<u64>,
    pub pump_abort: Option<tokio::task::AbortHandle>,
}

#[derive(Debug)]
pub struct SetPiDefaultModelOutcome {
    pub previous_model: Option<String>,
    pub new_model: String,
    pub backup_path: PathBuf,
}

fn pi_backup_path(settings_path: &std::path::Path) -> PathBuf {
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let mut candidate = settings_path.with_file_name(format!("settings.json.bak-{stamp}"));
    for n in 2..1000 {
        if !candidate.exists() {
            break;
        }
        candidate = settings_path.with_file_name(format!("settings.json.bak-{stamp}-{n:02}"));
    }
    candidate
}

/// Rewrite `defaultProvider`/`defaultModel` in Pi's settings.json, keeping a
/// backup next to the file and restoring it if the post-write read fails.
pub fn set_pi_default_model_at_path(
    settings_path: &std::path::Path,
    new_model: &str,
) -> anyhow::Result<SetPiDefaultModelOutcome> {
    let wanted = new_model.trim();
    let Some((provider, model_id)) = wanted.split_once('/') else {
        anyhow::bail!("pi model must be formatted as provider/model");
    };
    let provider = provider.trim();
    let model_id = model_id.trim();
    anyhow::ensure!(
        !provider.is_empty() && !model_id.is_empty(),
        "pi model must be formatted as provider/model"
    );

    let existed = settings_path.exists();
    let raw = if existed {
        std::fs::read_to_string(settings_path)?
    } else {
        "{}\n".to_string()
    };
    let value = serde_json::from_str::<JsonValue>(&raw).unwrap_or_else(|_| json!({}));
    let Some(mut obj) = value.as_object().cloned() else {
        anyhow::bail!("pi settings.json must be a JSON object");
    };
    let previous_model = default_model_from_pi_settings(&JsonValue::Object(obj.clone()));
    obj.insert(
        "defaultProvider".to_string(),
        JsonValue::String(provider.to_string()),
    );
    obj.insert(
        "defaultModel".to_string(),
        JsonValue::String(model_id.to_string()),
    );
    let mut rendered = serde_json::to_string_pretty(&JsonValue::Object(obj))?;
    if !rendered.ends_with('\n') {
        rendered.push('\n');
    }

    let backup_path = pi_backup_path(settings_path);
    if existed {
        std::fs::copy(settings_path, &backup_path).with_context(|| {
            format!(
                "backup pi settings: {} -> {}",
                settings_path.display(),
                backup_path.display()
            )
        })?;
    }
    if let Err(e) = std::fs::write(settings_path, &rendered) {
        if existed {
            let _ = std::fs::copy(&backup_path, settings_path);
        }
        return Err(e).with_context(|| format!("write pi settings: {}", settings_path.display()));
    }
    let verify = std::fs::read_to_string(settings_path)
        .ok()
        .and_then(|text| serde_json::from_str::<JsonValue>(&text).ok())
        .and_then(|v| default_model_from_pi_settings(&v));
    if verify.as_deref() != Some(wanted) {
        if existed {
            let _ = std::fs::copy(&backup_path, settings_path);
        } else {
            let _ = std::fs::remove_file(settings_path);
        }
        anyhow::bail!("pi settings verification failed after write");
    }
    Ok(SetPiDefaultModelOutcome {
        previous_model,
        new_model: wanted.to_string(),
        backup_path,
    })
}

fn ensure_pi_model_is_available(models: &[String], wanted: &str) -> anyhow::Result<()> {
    anyhow::ensure!(!wanted.is_empty(), "refusing to set empty pi default model");
    if models.is_empty() {
        anyhow::bail!("host pi exposes no models; refusing to set default model");
    }
    if !models.iter().any(|m| m == wanted) {
        anyhow::bail!(
            "unknown model `{wanted}` for this host; choose one of: {}",
            models.join(", ")
        );
    }
    Ok(())
}

pub fn set_pi_default_model(new_model: &str) -> anyhow::Result<SetPiDefaultModelOutcome> {
    let Some(dir) = pi_agent_dir() else {
        anyhow::bail!("cannot resolve pi config dir (HOME and PI_CODING_AGENT_DIR are unset)");
    };
    let wanted = new_model.trim();
    let (models, _) = pi_model_choices()?;
    ensure_pi_model_is_available(&models, wanted)?;
    set_pi_default_model_at_path(&dir.join("settings.json"), wanted)
}

/// Parse a successful `response` and return its `data` object.
pub fn response_data(response: &JsonValue) -> anyhow::Result<JsonValue> {
    if response.get("success").and_then(JsonValue::as_bool) != Some(true) {
        let err = response
            .get("error")
            .and_then(JsonValue::as_str)
            .unwrap_or("pi rpc command failed");
        anyhow::bail!("{err}");
    }
    Ok(response.get("data").cloned().unwrap_or(JsonValue::Null))
}

/// Extract `provider/model` from Pi's model object.
pub fn model_key_from_pi_model(model: &JsonValue) -> Option<String> {
    let provider = model
        .get("provider")
        .and_then(JsonValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let id = model
        .get("id")
        .or_else(|| model.get("modelId"))
        .and_then(JsonValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match (provider, id) {
        (Some(p), Some(i)) => Some(format!("{p}/{i}")),
        (None, Some(i)) => Some(i.to_string()),
        _ => None,
    }
}

/// Extract `contextWindow` from Pi's model object.
pub fn model_window_from_pi_model(model: &JsonValue) -> Option<u64> {
    model
        .get("contextWindow")
        .and_then(JsonValue::as_u64)
        .filter(|n| *n > 0)
}

/// Context estimate from a Pi assistant message: input + cacheRead + cacheWrite.
/// Matches the Relay context contract (output tokens are excluded).
pub fn message_usage_tokens(message: &JsonValue) -> Option<u64> {
    let usage = message.get("usage")?;
    if !usage.is_object() {
        return None;
    }
    let field = |key: &str| usage.get(key).and_then(JsonValue::as_u64);
    let input = field("input")?;
    let cache_read = field("cacheRead").unwrap_or(0);
    let cache_write = field("cacheWrite").unwrap_or(0);
    input
        .checked_add(cache_read)
        .and_then(|v| v.checked_add(cache_write))
}

pub fn model_key_from_pi_message(message: &JsonValue) -> Option<String> {
    let provider = message
        .get("provider")
        .and_then(JsonValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let model = message
        .get("model")
        .and_then(JsonValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match (provider, model) {
        (Some(p), Some(m)) => Some(format!("{p}/{m}")),
        (None, Some(m)) => Some(m.to_string()),
        _ => None,
    }
}

pub fn message_role(message: &JsonValue) -> Option<&str> {
    message.get("role").and_then(JsonValue::as_str)
}

/// Concatenate text blocks from a Pi message `content` (string or array).
pub fn extract_text_blocks(content: &JsonValue) -> String {
    if let Some(text) = content.as_str() {
        return text.to_string();
    }
    let Some(items) = content.as_array() else {
        return String::new();
    };
    let mut out = String::new();
    for item in items {
        if item.get("type").and_then(JsonValue::as_str) == Some("text")
            && let Some(text) = item.get("text").and_then(JsonValue::as_str)
        {
            out.push_str(text);
        }
    }
    out
}

/// Error text from an assistant message, when Pi recorded a failure.
pub fn assistant_error_text(message: &JsonValue) -> Option<String> {
    if let Some(text) = message
        .get("errorMessage")
        .and_then(JsonValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(text.to_string());
    }
    let stop = message
        .get("stopReason")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    if stop == "error" {
        let text = extract_text_blocks(message.get("content").unwrap_or(&JsonValue::Null));
        if !text.trim().is_empty() {
            return Some(text);
        }
        return Some("assistant response ended with error".to_string());
    }
    None
}

pub fn extension_dialog_method(method: &str) -> bool {
    matches!(method, "select" | "confirm" | "input" | "editor")
}

/// Pi agent config directory (`PI_CODING_AGENT_DIR` or `~/.pi/agent`).
pub fn pi_agent_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("PI_CODING_AGENT_DIR") {
        let dir = dir.trim();
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    let home = std::env::var("HOME").ok()?;
    let home = home.trim();
    if home.is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join(".pi").join("agent"))
}

/// Parse settings.json default model (`provider/model`).
pub fn default_model_from_pi_settings(settings: &JsonValue) -> Option<String> {
    let provider = settings
        .get("defaultProvider")
        .and_then(JsonValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let model = settings
        .get("defaultModel")
        .and_then(JsonValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match (provider, model) {
        (Some(p), Some(m)) => Some(format!("{p}/{m}")),
        (None, Some(m)) => Some(m.to_string()),
        _ => None,
    }
}

/// Parse `pi --list-models` table output into `provider/model` entries.
pub fn parse_list_models_output(output: &str) -> Vec<String> {
    let mut models = Vec::new();
    for line in output.lines() {
        let mut cols = line.split_whitespace();
        let Some(provider) = cols.next() else {
            continue;
        };
        let Some(model) = cols.next() else {
            continue;
        };
        if provider.eq_ignore_ascii_case("provider") && model.eq_ignore_ascii_case("model") {
            continue;
        }
        let provider = provider.trim();
        let model = model.trim();
        if provider.is_empty() || model.is_empty() {
            continue;
        }
        models.push(format!("{provider}/{model}"));
    }
    models.sort();
    models.dedup();
    models
}

/// Combine discovered models with the configured default model.
pub fn merge_pi_model_choices(
    mut models: Vec<String>,
    default_model: Option<String>,
) -> (Vec<String>, Option<String>) {
    models.sort();
    models.dedup();
    if let Some(default_model) = default_model.as_ref()
        && !models.iter().any(|item| item == default_model)
    {
        models.insert(0, default_model.clone());
    }
    (models, default_model)
}

/// Read Pi's configured default model and installed models via `pi --list-models`.
pub fn pi_model_choices() -> anyhow::Result<(Vec<String>, Option<String>)> {
    let settings_default = pi_agent_dir()
        .and_then(|dir| std::fs::read_to_string(dir.join("settings.json")).ok())
        .and_then(|raw| serde_json::from_str::<JsonValue>(&raw).ok())
        .and_then(|v| default_model_from_pi_settings(&v));

    let bin = crate::runners::resolve_tool_bin("pi", "RELAY_PI_BIN", "pi");
    let output = std::process::Command::new(&bin)
        .args(["--list-models"])
        .output();
    let models = match output {
        Ok(out) if out.status.success() => {
            parse_list_models_output(&String::from_utf8_lossy(&out.stdout))
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            if settings_default.is_none() && stderr.trim().is_empty() {
                anyhow::bail!("pi --list-models failed");
            }
            Vec::new()
        }
        Err(e) => {
            if settings_default.is_none() {
                return Err(anyhow::anyhow!("run pi --list-models: {e}"));
            }
            Vec::new()
        }
    };
    Ok(merge_pi_model_choices(models, settings_default))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_list_models_table_and_skips_header() {
        let out = "\
provider  model              context  max-out  thinking  images
aipper    deepseek-v4-flash  1.0M     64K      yes       no    
aipper    glm                1M       131.1K   yes       no    
";
        assert_eq!(
            parse_list_models_output(out),
            vec!["aipper/deepseek-v4-flash", "aipper/glm"]
        );
    }

    #[test]
    fn merges_settings_default_into_models() {
        let settings = json!({
            "defaultProvider": "aipper",
            "defaultModel": "qwen3.6"
        });
        let default = default_model_from_pi_settings(&settings);
        let (models, default) = merge_pi_model_choices(vec!["aipper/glm".to_string()], default);
        assert_eq!(default.as_deref(), Some("aipper/qwen3.6"));
        assert_eq!(
            models,
            vec!["aipper/qwen3.6".to_string(), "aipper/glm".to_string()]
        );
    }

    #[test]
    fn extracts_model_key_window_and_context_estimate() {
        let model = json!({
            "provider": "aipper",
            "id": "deepseek-v4-flash",
            "contextWindow": 1048576
        });
        assert_eq!(
            model_key_from_pi_model(&model).as_deref(),
            Some("aipper/deepseek-v4-flash")
        );
        assert_eq!(model_window_from_pi_model(&model), Some(1048576));
        let message = json!({
            "role": "assistant",
            "usage": { "input": 100, "output": 50, "cacheRead": 20, "cacheWrite": 5, "totalTokens": 175 }
        });
        assert_eq!(message_usage_tokens(&message), Some(125));
    }

    #[test]
    fn extracts_text_blocks_and_error() {
        let message = json!({
            "role": "assistant",
            "content": [
                { "type": "thinking", "thinking": "hidden" },
                { "type": "text", "text": "hello " },
                { "type": "text", "text": "world" }
            ]
        });
        assert_eq!(
            extract_text_blocks(message.get("content").unwrap()),
            "hello world"
        );
        let failed = json!({ "role": "assistant", "stopReason": "error", "errorMessage": "boom" });
        assert_eq!(assistant_error_text(&failed).as_deref(), Some("boom"));
    }

    #[test]
    fn rewrites_pi_default_model_with_backup() {
        let dir = std::env::temp_dir().join(format!("relay-pi-settings-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(&path, "{\n  \"defaultProvider\": \"aipper\",\n  \"defaultModel\": \"old\",\n  \"keep\": 1\n}\n").unwrap();
        let out = set_pi_default_model_at_path(&path, "aipper/new-model").expect("update");
        assert_eq!(out.previous_model.as_deref(), Some("aipper/old"));
        assert_eq!(out.new_model, "aipper/new-model");
        assert!(out.backup_path.is_file());
        let after: JsonValue =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["defaultProvider"], "aipper");
        assert_eq!(after["defaultModel"], "new-model");
        assert_eq!(after["keep"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validates_pi_default_model_against_available_models() {
        let models = vec!["aipper/glm".to_string(), "aipper/qwen3".to_string()];
        assert!(ensure_pi_model_is_available(&models, "aipper/glm").is_ok());
        let unknown = ensure_pi_model_is_available(&models, "aipper/not-a-model")
            .expect_err("unknown model must be rejected");
        let msg = unknown.to_string();
        assert!(msg.contains("unknown model `aipper/not-a-model`"));
        assert!(msg.contains("aipper/glm, aipper/qwen3"));
        assert!(ensure_pi_model_is_available(&models, "  ").is_err());
        assert!(ensure_pi_model_is_available(&[], "aipper/glm").is_err());
    }

    #[tokio::test]
    async fn rpc_routes_responses_and_events() {
        let script = r#"
while IFS= read -r line; do
  case "$line" in
    *'"id":"relay-1"'*)
      echo '{"id":"relay-1","type":"response","command":"get_state","success":true,"data":{"sessionId":"s1","sessionFile":"/tmp/s1.jsonl","model":{"provider":"aipper","id":"deepseek-v4-flash","contextWindow":1000}}}'
      ;;
    *'"id":"relay-2"'*)
      echo '{"type":"message_update","assistantMessageEvent":{"type":"text_delta","delta":"hi"}}'
      echo '{"id":"relay-2","type":"response","command":"prompt","success":true,"data":{"disposition":"started"}}'
      ;;
  esac
done
"#;
        let args = vec!["-c".to_string(), script.to_string()];
        let spawned = spawn_rpc("sh", &args, "/tmp").await.expect("spawn");
        let resp = spawned
            .handle
            .request_default(json!({"type": "get_state"}))
            .await
            .expect("get_state response");
        let data = response_data(&resp).expect("success");
        assert_eq!(
            data.get("sessionId").and_then(JsonValue::as_str),
            Some("s1")
        );
        let mut events_rx = spawned.events_rx;
        let resp2 = spawned
            .handle
            .request_default(json!({"type": "prompt", "message": "hi"}))
            .await
            .expect("prompt response");
        assert_eq!(response_data(&resp2).unwrap()["disposition"], "started");
        let ev = events_rx.recv().await.expect("event");
        assert_eq!(ev["type"], "message_update");
        drop(spawned.handle);
        let code = spawned.exit_rx.await.expect("exit");
        assert_eq!(code, 0);
    }
}
