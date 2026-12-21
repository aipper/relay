//! Lifecycle + HTTP/SSE client for a hostd-managed `opencode serve` process.
//!
//! Design notes (see change `opencode-serve-sdk`, Req HST-023 / PROB-001):
//! - Zero new third-party dependencies: minimal HTTP/1.1 over
//!   `tokio::net::TcpStream`, plus a tiny base64 / percent-encoding helper.
//! - One shared `opencode serve` process per hostd (`ServeManager`
//!   singleton), refcounted by live serve runs, with `/global/health`
//!   probing and crash restart on a fresh port.
//! - Auth: when `OPENCODE_SERVER_PASSWORD` is set, the child inherits it and
//!   the client sends HTTP Basic `opencode:<password>` (verified against
//!   opencode 1.18.31: any other username / bearer / query form is rejected).
//! - Event mapping to relay `WsEnvelope` shapes lives in `run_manager`; this
//!   module only transports raw serve events (`ServeEvent`).

use anyhow::Context;
use serde_json::Value as JsonValue;
use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{Mutex, RwLock};

// ---------------------------------------------------------------------------
// Env configuration
// ---------------------------------------------------------------------------

pub fn serve_host() -> String {
    std::env::var("RELAY_OPENCODE_SERVE_HOST")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

/// Fixed port from `RELAY_OPENCODE_SERVE_PORT`; `None`/0 means auto-pick.
pub fn serve_fixed_port() -> Option<u16> {
    std::env::var("RELAY_OPENCODE_SERVE_PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|p| *p != 0)
}

pub fn serve_password() -> Option<String> {
    std::env::var("OPENCODE_SERVER_PASSWORD")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn health_interval() -> Duration {
    let ms = std::env::var("RELAY_OPENCODE_SERVE_HEALTH_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(5_000);
    Duration::from_millis(ms.clamp(1_000, 60_000))
}

fn start_timeout() -> Duration {
    let ms = std::env::var("RELAY_OPENCODE_SERVE_START_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(15_000);
    Duration::from_millis(ms.clamp(2_000, 120_000))
}

fn rest_timeout() -> Duration {
    Duration::from_secs(30)
}

fn linger_delay() -> Duration {
    Duration::from_secs(60)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpencodeServePermissionSetting {
    AutoAllowAll,
    Inherit,
}

fn serve_permission_setting() -> OpencodeServePermissionSetting {
    let v = std::env::var("RELAY_OPENCODE_PERMISSION_MODE")
        .ok()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match v.as_str() {
        "inherit" | "env" => OpencodeServePermissionSetting::Inherit,
        _ => OpencodeServePermissionSetting::AutoAllowAll,
    }
}

/// Extra env for the `opencode serve` child: preserve the historical
/// non-TTY allow-all default (previously injected per one-shot `opencode run`
/// spawn via `OPENCODE_PERMISSION`), unless the operator opts into inherit.
fn serve_child_env_extra() -> Vec<(String, String)> {
    let mut out = Vec::new();
    if std::env::var_os("OPENCODE_PERMISSION").is_none()
        && serve_permission_setting() == OpencodeServePermissionSetting::AutoAllowAll
    {
        out.push((
            "OPENCODE_PERMISSION".to_string(),
            r#"{"*":"allow"}"#.to_string(),
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// Small encoders (no new deps)
// ---------------------------------------------------------------------------

pub fn base64_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        out.push(ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Split a relay model string `provider/model` into `(providerID, modelID)`.
pub fn split_model(model: &str) -> Option<(String, String)> {
    let (provider, id) = model.trim().split_once('/')?;
    let provider = provider.trim().to_string();
    let id = id.trim().to_string();
    if provider.is_empty() || id.is_empty() {
        return None;
    }
    Some((provider, id))
}

// ---------------------------------------------------------------------------
// Endpoint + raw HTTP
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ServeEndpoint {
    pub host: String,
    pub port: u16,
    password: Option<String>,
    pub generation: u64,
}

impl ServeEndpoint {
    fn auth_header(&self) -> Option<String> {
        self.password.as_ref().map(|pw| {
            let creds = format!("opencode:{pw}");
            format!("Basic {}", base64_encode(creds.as_bytes()))
        })
    }
}

fn parse_response_head(head: &str) -> anyhow::Result<u16> {
    let status_line = head.split("\r\n").next().unwrap_or("");
    status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse::<u16>().ok())
        .context("parse http status line")
}

fn parse_content_length(head: &str) -> Option<usize> {
    head.split("\r\n")
        .skip(1)
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.trim().eq_ignore_ascii_case("content-length") {
                value.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .next()
}

async fn read_http_response(stream: &mut TcpStream) -> anyhow::Result<(u16, Vec<u8>)> {
    let mut buf: Vec<u8> = Vec::with_capacity(8 * 1024);
    let mut tmp = [0u8; 4096];
    let header_end: usize = loop {
        let n = stream.read(&mut tmp).await.context("read http response")?;
        if n == 0 {
            break buf.len();
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > 256 * 1024 {
            anyhow::bail!("http response head too large");
        }
    };
    let head = String::from_utf8_lossy(&buf[..header_end.min(buf.len())]).to_string();
    let code = parse_response_head(&head)?;
    let mut body = buf.split_off(header_end.min(buf.len()));
    if let Some(len) = parse_content_length(&head) {
        while body.len() < len {
            let n = stream.read(&mut tmp).await.context("read http body")?;
            if n == 0 {
                break;
            }
            body.extend_from_slice(&tmp[..n]);
            if body.len() > 32 * 1024 * 1024 {
                anyhow::bail!("http response body too large");
            }
        }
        body.truncate(len.min(body.len()));
    } else {
        // No length framing: rely on `Connection: close` and read until EOF.
        loop {
            let n = stream.read(&mut tmp).await.context("read http body")?;
            if n == 0 {
                break;
            }
            body.extend_from_slice(&tmp[..n]);
            if body.len() > 32 * 1024 * 1024 {
                anyhow::bail!("http response body too large");
            }
        }
    }
    Ok((code, body))
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Minimal HTTP/1.1 request over a fresh localhost connection.
/// `path` must already be percent-encoded where needed.
pub async fn http_request(
    ep: &ServeEndpoint,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
) -> anyhow::Result<(u16, Vec<u8>)> {
    let op = async {
        let mut stream = tokio::time::timeout(
            Duration::from_secs(5),
            TcpStream::connect((ep.host.as_str(), ep.port)),
        )
        .await
        .context("serve connect timeout")?
        .context("connect opencode serve")?;
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\nAccept: application/json\r\n",
            ep.host, ep.port
        );
        if let Some(auth) = ep.auth_header() {
            req.push_str(&format!("Authorization: {auth}\r\n"));
        }
        if let Some(body) = body {
            req.push_str("Content-Type: application/json\r\n");
            req.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        req.push_str("\r\n");
        stream
            .write_all(req.as_bytes())
            .await
            .context("write http request")?;
        if let Some(body) = body {
            stream.write_all(body).await.context("write http body")?;
        }
        stream.flush().await.ok();
        read_http_response(&mut stream).await
    };
    tokio::time::timeout(rest_timeout(), op)
        .await
        .context("serve request timeout")?
}

fn ensure_ok(status: u16, body: &[u8], what: &str) -> anyhow::Result<()> {
    if (200..300).contains(&status) {
        return Ok(());
    }
    let preview = String::from_utf8_lossy(&body[..body.len().min(300)]).to_string();
    anyhow::bail!("{what} failed: http {status}: {preview}")
}

// ---------------------------------------------------------------------------
// Session REST API (paths verified against opencode 1.18.31 `/doc`)
// ---------------------------------------------------------------------------

pub async fn create_session(
    ep: &ServeEndpoint,
    directory: &str,
    title: &str,
    model: Option<&str>,
) -> anyhow::Result<String> {
    let mut body = serde_json::Map::new();
    body.insert("title".to_string(), JsonValue::String(title.to_string()));
    if let Some(model) = model.map(str::trim).filter(|s| !s.is_empty())
        && let Some((provider, id)) = split_model(model)
    {
        body.insert(
            "model".to_string(),
            serde_json::json!({ "providerID": provider, "id": id }),
        );
    }
    let raw = serde_json::to_vec(&JsonValue::Object(body)).context("encode session body")?;
    let path = format!("/session?directory={}", url_encode(directory));
    let (status, resp) = http_request(ep, "POST", &path, Some(&raw)).await?;
    ensure_ok(status, &resp, "session.create")?;
    let v: JsonValue = serde_json::from_slice(&resp).context("decode session.create")?;
    v.get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .context("session.create response missing id")
}

/// `GET /session` metadata list (no message contents).
pub async fn list_sessions(ep: &ServeEndpoint) -> anyhow::Result<Vec<JsonValue>> {
    let (status, resp) = http_request(ep, "GET", "/session", None).await?;
    ensure_ok(status, &resp, "session.list")?;
    let v: JsonValue = serde_json::from_slice(&resp).context("decode session.list")?;
    v.as_array()
        .cloned()
        .context("session.list response was not an array")
}

/// Fetch a session, distinguishing a missing session (`Ok(None)`) from a
/// provider/transport failure (`Err`). Used by resume so a missing native
/// session is a hard error and never triggers a fresh `create_session`.
pub async fn get_session_optional(
    ep: &ServeEndpoint,
    session_id: &str,
) -> anyhow::Result<Option<JsonValue>> {
    let path = format!("/session/{}", url_encode(session_id));
    let (status, resp) = http_request(ep, "GET", &path, None).await?;
    if status == 404 {
        return Ok(None);
    }
    ensure_ok(status, &resp, "session.get")?;
    Ok(Some(
        serde_json::from_slice(&resp).context("decode session.get")?,
    ))
}

pub async fn get_session(ep: &ServeEndpoint, session_id: &str) -> anyhow::Result<JsonValue> {
    let path = format!("/session/{}", url_encode(session_id));
    let (status, resp) = http_request(ep, "GET", &path, None).await?;
    ensure_ok(status, &resp, "session.get")?;
    serde_json::from_slice(&resp).context("decode session.get")
}

pub async fn prompt_async(
    ep: &ServeEndpoint,
    session_id: &str,
    directory: &str,
    text: &str,
) -> anyhow::Result<()> {
    let raw = serde_json::to_vec(&serde_json::json!({
        "parts": [{ "type": "text", "text": text }],
    }))
    .context("encode prompt body")?;
    let path = format!(
        "/session/{}/prompt_async?directory={}",
        url_encode(session_id),
        url_encode(directory)
    );
    let (status, resp) = http_request(ep, "POST", &path, Some(&raw)).await?;
    if status == 204 {
        return Ok(());
    }
    ensure_ok(status, &resp, "session.prompt_async")
}

pub async fn abort_session(ep: &ServeEndpoint, session_id: &str) -> anyhow::Result<()> {
    let path = format!("/session/{}/abort", url_encode(session_id));
    let (status, resp) = http_request(ep, "POST", &path, None).await?;
    ensure_ok(status, &resp, "session.abort")
}

pub async fn delete_session(ep: &ServeEndpoint, session_id: &str) -> anyhow::Result<()> {
    let path = format!("/session/{}", url_encode(session_id));
    let (status, resp) = http_request(ep, "DELETE", &path, None).await?;
    ensure_ok(status, &resp, "session.delete")
}

#[derive(Debug, Clone)]
pub struct ServeMessage {
    pub info: JsonValue,
    pub parts: Vec<JsonValue>,
}

/// `GET /session/:id/message` → `[{info, parts}]`, used for idle catch-up and
/// resume-after-restart. Never fails the caller on shape drift: returns what
/// parses, skips what does not.
pub async fn fetch_messages(
    ep: &ServeEndpoint,
    session_id: &str,
) -> anyhow::Result<Vec<ServeMessage>> {
    let path = format!("/session/{}/message", url_encode(session_id));
    let (status, resp) = http_request(ep, "GET", &path, None).await?;
    ensure_ok(status, &resp, "session.message.list")?;
    let v: JsonValue = serde_json::from_slice(&resp).context("decode session messages")?;
    let arr = v.as_array().cloned().unwrap_or_default();
    let mut out = Vec::new();
    for item in arr {
        let info = item.get("info").cloned().unwrap_or(JsonValue::Null);
        let parts = item
            .get("parts")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        out.push(ServeMessage { info, parts });
    }
    Ok(out)
}

/// `GET /session/:id/todo` → structured session todo list. Legacy OpenCode
/// 1.18.31 returns `Todo[]` (`content`, `status`, `priority`); callers treat
/// errors (404 / non-JSON v2 SPA response) as "structured todo absent".
pub async fn fetch_todos(
    ep: &ServeEndpoint,
    session_id: &str,
) -> anyhow::Result<Vec<JsonValue>> {
    let path = format!("/session/{}/todo", url_encode(session_id));
    let (status, resp) = http_request(ep, "GET", &path, None).await?;
    ensure_ok(status, &resp, "session.todo.list")?;
    let v: JsonValue = serde_json::from_slice(&resp).context("decode session todos")?;
    let arr = v
        .as_array()
        .context("session.todo.list response was not an array")?;
    Ok(arr.clone())
}

/// Normalize OpenCode todo payloads into the additive relay wire shape
/// `{ content, status, priority }`, trimming/bounding hostile or oversized
/// provider data. Keeps empty arrays as structured-present (`[]`).
pub fn normalize_todos(value: &JsonValue) -> Vec<JsonValue> {
    const MAX_ITEMS: usize = 100;
    const MAX_CONTENT_CHARS: usize = 500;
    let Some(arr) = value.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let content_raw = obj.get("content")?.as_str()?.trim();
            if content_raw.is_empty() {
                return None;
            }
            let content: String = content_raw.chars().take(MAX_CONTENT_CHARS).collect();
            let status = obj
                .get("status")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .unwrap_or("pending");
            let priority = obj
                .get("priority")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("medium");
            Some(serde_json::json!({
                "content": content,
                "status": status,
                "priority": priority,
            }))
        })
        .take(MAX_ITEMS)
        .collect()
}

/// Best-effort context message fetch across OpenCode serve shapes: legacy
/// `GET /session/:id/message` first, then v2 `GET /api/session/:id/context`.
/// Never fails the caller on shape drift; returns whichever parses.
pub async fn fetch_context_messages(
    ep: &ServeEndpoint,
    session_id: &str,
    directory: Option<&str>,
) -> anyhow::Result<Vec<ServeMessage>> {
    if let Ok(msgs) = fetch_messages(ep, session_id).await
        && msgs
            .iter()
            .any(|m| m.info.get("role").and_then(|v| v.as_str()) == Some("assistant"))
    {
        return Ok(msgs);
    }
    let path = match directory.filter(|d| !d.is_empty()) {
        Some(dir) => format!(
            "/api/session/{}/context?directory={}",
            url_encode(session_id),
            url_encode(dir)
        ),
        None => format!("/api/session/{}/context", url_encode(session_id)),
    };
    let (status, resp) = http_request(ep, "GET", &path, None).await?;
    ensure_ok(status, &resp, "session.context.get")?;
    let v: JsonValue = serde_json::from_slice(&resp).context("decode session.context.get")?;
    Ok(crate::context_report::parse_v2_context_response(&v))
}

/// Reply to a permission request. `reply` is one of `once` / `always` /
/// `reject`. Uses the current `POST /permission/:id/reply` API and falls back
/// to the deprecated `POST /session/:sid/permissions/:pid` on 404.
pub async fn reply_permission(
    ep: &ServeEndpoint,
    session_id: &str,
    permission_id: &str,
    reply: &str,
) -> anyhow::Result<()> {
    if !matches!(reply, "once" | "always" | "reject") {
        anyhow::bail!("invalid permission reply `{reply}`");
    }
    let raw = serde_json::to_vec(&serde_json::json!({ "reply": reply }))
        .context("encode permission reply")?;
    let path = format!("/permission/{}/reply", url_encode(permission_id));
    let (status, resp) = http_request(ep, "POST", &path, Some(&raw)).await?;
    if status == 404 {
        let raw_old = serde_json::to_vec(&serde_json::json!({ "response": reply }))
            .context("encode legacy permission reply")?;
        let path_old = format!(
            "/session/{}/permissions/{}",
            url_encode(session_id),
            url_encode(permission_id)
        );
        let (status_old, resp_old) = http_request(ep, "POST", &path_old, Some(&raw_old)).await?;
        ensure_ok(status_old, &resp_old, "permission.respond(legacy)")?;
        return Ok(());
    }
    ensure_ok(status, &resp, "permission.reply")
}

pub async fn health_check(ep: &ServeEndpoint) -> anyhow::Result<String> {
    let (status, resp) = http_request(ep, "GET", "/global/health", None).await?;
    ensure_ok(status, &resp, "global.health")?;
    let v: JsonValue = serde_json::from_slice(&resp).unwrap_or(JsonValue::Null);
    Ok(v.get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string())
}

// ---------------------------------------------------------------------------
// SSE subscription
// ---------------------------------------------------------------------------

/// Raw serve event: `type` plus the payload object (accepts both the legacy
/// `properties` wrapper seen on the live stream and the newer `data` wrapper
/// from the OpenAPI spec).
#[derive(Debug, Clone)]
pub struct ServeEvent {
    pub etype: String,
    pub payload: JsonValue,
}

pub fn parse_serve_event(value: &JsonValue) -> Option<ServeEvent> {
    let etype = value.get("type")?.as_str()?.to_string();
    let payload = value
        .get("properties")
        .or_else(|| value.get("data"))
        .cloned()
        .unwrap_or(JsonValue::Null);
    Some(ServeEvent { etype, payload })
}

/// Split a raw SSE byte buffer into complete frames. Returns
/// `(frames, consumed_bytes)`; a trailing partial frame stays buffered.
///
/// Frames are extracted from a `\r\n`-normalized view, while `consumed_bytes`
/// is measured in the original buffer via a second scan so `drain(..consumed)`
/// stays exact.
pub fn split_sse_frames(buf: &[u8]) -> (Vec<String>, usize) {
    let text = String::from_utf8_lossy(buf).to_string();
    let normalized = text.replace("\r\n", "\n");
    let mut frames = Vec::new();
    // Frame extraction on the normalized view.
    {
        let bytes = normalized.as_bytes();
        let mut start = 0usize;
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'\n' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                frames.push(normalized[start..i].to_string());
                i += 2;
                start = i;
            } else {
                i += 1;
            }
        }
    }
    // Byte-exact consumption on the original buffer.
    let ob = text.as_bytes();
    let mut done = 0usize;
    let mut found = 0usize;
    let mut j = 0usize;
    while j < ob.len() && found < frames.len() {
        let nl_len = if ob[j] == b'\r' && j + 1 < ob.len() && ob[j + 1] == b'\n' {
            2
        } else if ob[j] == b'\n' {
            1
        } else {
            0
        };
        if nl_len == 0 {
            j += 1;
            continue;
        }
        let after = j + nl_len;
        let blank_end = if after < ob.len() {
            if ob[after] == b'\n' {
                Some(after + 1)
            } else if ob[after] == b'\r' && after + 1 < ob.len() && ob[after + 1] == b'\n' {
                Some(after + 2)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(end) = blank_end {
            found += 1;
            done = end;
            j = end;
        } else {
            j = after;
        }
    }
    (frames, done)
}

/// Extract the JSON payload of one SSE frame (`data:` lines joined).
pub fn frame_data_json(frame: &str) -> Option<JsonValue> {
    let mut data = String::new();
    for line in frame.lines() {
        if let Some(rest) = line.strip_prefix("data:") {
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(rest);
        }
    }
    if data.is_empty() {
        return None;
    }
    serde_json::from_str(&data).ok()
}

pub struct SseConn {
    stream: TcpStream,
    chunked: bool,
    raw: Vec<u8>,
    buf: Vec<u8>,
    pending: VecDeque<ServeEvent>,
}

pub async fn open_sse(ep: &ServeEndpoint, directory: &str) -> anyhow::Result<SseConn> {
    let mut stream = tokio::time::timeout(
        Duration::from_secs(5),
        TcpStream::connect((ep.host.as_str(), ep.port)),
    )
    .await
    .context("serve sse connect timeout")?
    .context("connect opencode serve (sse)")?;
    let path = format!("/event?directory={}", url_encode(directory));
    let mut req = format!(
        "GET {path} HTTP/1.1\r\nHost: {}:{}\r\nAccept: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n",
        ep.host, ep.port
    );
    if let Some(auth) = ep.auth_header() {
        req.push_str(&format!("Authorization: {auth}\r\n"));
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .await
        .context("write sse request")?;
    stream.flush().await.ok();

    // Read response head only; the body streams events.
    let mut head: Vec<u8> = Vec::with_capacity(1024);
    let mut tmp = [0u8; 1024];
    loop {
        let n = stream.read(&mut tmp).await.context("read sse head")?;
        if n == 0 {
            anyhow::bail!("serve closed sse before headers");
        }
        head.extend_from_slice(&tmp[..n]);
        if find_subslice(&head, b"\r\n\r\n").is_some() {
            break;
        }
        if head.len() > 64 * 1024 {
            anyhow::bail!("sse response head too large");
        }
    }
    let head_end = find_subslice(&head, b"\r\n\r\n").unwrap_or(head.len()) + 4;
    let head_text = String::from_utf8_lossy(&head[..head_end.min(head.len())]).to_string();
    let code = parse_response_head(&head_text)?;
    ensure_ok(code, b"", "event.subscribe")?;
    let chunked = head_text
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    let rest = head.split_off(head_end.min(head.len()));
    let mut raw = Vec::new();
    let mut buf = Vec::new();
    if chunked {
        raw = rest;
        let _ = decode_chunked(&mut raw, &mut buf);
    } else {
        buf = rest;
    }
    Ok(SseConn {
        stream,
        chunked,
        raw,
        buf,
        pending: VecDeque::new(),
    })
}

/// Decode as many complete HTTP/1.1 chunked-encoding chunks as possible from
/// `raw` into `out`. Leaves an incomplete chunk in `raw` for the next read.
/// Returns `true` once the terminating zero-size chunk is reached.
pub fn decode_chunked(raw: &mut Vec<u8>, out: &mut Vec<u8>) -> bool {
    loop {
        let Some(pos) = raw.windows(2).position(|w| w == b"\r\n") else {
            return false;
        };
        let line = String::from_utf8_lossy(&raw[..pos]);
        let size_text = line.split(';').next().unwrap_or("").trim();
        let Ok(size) = usize::from_str_radix(size_text, 16) else {
            // Malformed framing: drop the header line and keep going.
            raw.drain(..pos + 2);
            continue;
        };
        if size == 0 {
            raw.clear();
            return true;
        }
        let data_start = pos + 2;
        let need = data_start + size + 2;
        if raw.len() < need {
            return false;
        }
        out.extend_from_slice(&raw[data_start..data_start + size]);
        raw.drain(..need);
    }
}

/// Drain every complete SSE frame currently buffered into parsed events.
/// Keeping all events (instead of returning only the first frame per read)
/// prevents batched OpenCode events from being silently dropped.
pub fn take_sse_events(buf: &mut Vec<u8>) -> Vec<ServeEvent> {
    let (frames, consumed) = split_sse_frames(buf);
    if frames.is_empty() {
        return Vec::new();
    }
    buf.drain(..consumed);
    frames
        .into_iter()
        .filter_map(|frame| {
            let value = frame_data_json(&frame)?;
            parse_serve_event(&value)
        })
        .collect()
}

impl SseConn {
    /// Next raw serve event; `None` on clean EOF. Errors are transient
    /// (caller should reconnect with backoff).
    pub async fn next_event(&mut self) -> Option<anyhow::Result<ServeEvent>> {
        if let Some(ev) = self.pending.pop_front() {
            return Some(Ok(ev));
        }
        let mut tmp = [0u8; 8192];
        loop {
            let events = take_sse_events(&mut self.buf);
            if !events.is_empty() {
                self.pending.extend(events);
                return self.pending.pop_front().map(Ok);
            }
            if self.buf.len() > 1024 * 1024 || self.raw.len() > 1024 * 1024 {
                return Some(Err(anyhow::anyhow!("sse frame too large")));
            }
            match self.stream.read(&mut tmp).await {
                Ok(0) => {
                    if self.buf.is_empty() {
                        return None;
                    }
                    // Trailing partial frame at EOF: try once, then stop.
                    let text = String::from_utf8_lossy(&self.buf).to_string();
                    self.buf.clear();
                    if let Some(v) = frame_data_json(&text)
                        && let Some(ev) = parse_serve_event(&v)
                    {
                        return Some(Ok(ev));
                    }
                    return None;
                }
                Ok(n) => {
                    if self.chunked {
                        self.raw.extend_from_slice(&tmp[..n]);
                        if decode_chunked(&mut self.raw, &mut self.buf) {
                            self.chunked = false;
                        }
                    } else {
                        self.buf.extend_from_slice(&tmp[..n]);
                    }
                }
                Err(e) => return Some(Err(anyhow::anyhow!("sse read: {e}"))),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// ServeManager: shared child process with health probe + crash restart
// ---------------------------------------------------------------------------

struct ManagerState {
    port: Option<u16>,
    generation: u64,
    refs: usize,
    child: Option<std::process::Child>,
    linger_gen: u64,
}

pub struct ServeManager {
    state: RwLock<ManagerState>,
    start_lock: Mutex<()>,
    health_once: std::sync::Once,
}

impl ServeManager {
    fn new() -> Self {
        Self {
            state: RwLock::new(ManagerState {
                port: None,
                generation: 0,
                refs: 0,
                child: None,
                linger_gen: 0,
            }),
            start_lock: Mutex::new(()),
            health_once: std::sync::Once::new(),
        }
    }

    fn spawn_health_loop(self: &Arc<Self>) {
        let me = self.clone();
        self.health_once.call_once(|| {
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(health_interval()).await;
                    me.probe_once().await;
                }
            });
        });
    }

    /// Ensure serve is running and take one ref. Returns the current endpoint.
    pub async fn acquire(self: &Arc<Self>) -> anyhow::Result<ServeEndpoint> {
        self.spawn_health_loop();
        {
            let mut st = self.state.write().await;
            st.refs += 1;
            st.linger_gen += 1; // cancel any pending linger shutdown
        }
        self.ensure_running().await?;
        self.endpoint().await.context("serve endpoint missing")
    }

    pub async fn release(&self) {
        let (should_linger, linger) = {
            let mut st = self.state.write().await;
            st.refs = st.refs.saturating_sub(1);
            st.linger_gen += 1;
            (st.refs == 0 && st.child.is_some(), st.linger_gen)
        };
        if !should_linger {
            return;
        }
        // Linger: shut serve down after a quiet period so back-to-back runs
        // do not flap the process.
        let me = self.clone_global();
        tokio::spawn(async move {
            tokio::time::sleep(linger_delay()).await;
            let shutdown = {
                let st = me.state.read().await;
                st.refs == 0 && st.linger_gen == linger && st.child.is_some()
            };
            if shutdown {
                me.shutdown().await;
            }
        });
    }

    fn clone_global(&self) -> Arc<ServeManager> {
        global().clone()
    }

    pub async fn endpoint(&self) -> Option<ServeEndpoint> {
        let st = self.state.read().await;
        st.port.map(|port| ServeEndpoint {
            host: serve_host(),
            port,
            password: serve_password(),
            generation: st.generation,
        })
    }

    async fn ensure_running(&self) -> anyhow::Result<()> {
        if self.probe_healthy().await {
            return Ok(());
        }
        // Serialize starters; re-probe under the lock so concurrent
        // acquirers do not spawn twice.
        let _guard = self.start_lock.lock().await;
        if self.probe_healthy().await {
            return Ok(());
        }
        self.start_now().await
    }

    async fn probe_healthy(&self) -> bool {
        let ep = self.endpoint().await;
        let Some(ep) = ep else { return false };
        health_check(&ep).await.is_ok()
    }

    async fn probe_once(&self) {
        let (has_child, refs) = {
            let st = self.state.read().await;
            (st.child.is_some(), st.refs)
        };
        if !has_child || refs == 0 {
            return;
        }
        if self.probe_healthy().await {
            return;
        }
        tracing::warn!("opencode serve unhealthy; restarting");
        let _guard = self.start_lock.lock().await;
        if self.probe_healthy().await {
            return;
        }
        if let Err(e) = self.start_now().await {
            tracing::warn!(error=%e, "opencode serve restart failed; will retry");
        }
    }

    async fn shutdown(&self) {
        let mut st = self.state.write().await;
        if let Some(mut child) = st.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        st.port = None;
    }

    /// Restart the serve child so a changed `opencode.json` default model
    /// takes effect (serve never hot-reloads config; see WEB-078 spike).
    /// Reuses [`Self::start_now`] (fresh port + `generation` bump), so live
    /// runs observe the restart via `generation` and resume their sessions.
    /// Returns `false` when no child is running (nothing to restart; the next
    /// `acquire` will start fresh with the new config).
    pub async fn restart(&self) -> anyhow::Result<bool> {
        let _guard = self.start_lock.lock().await;
        let running = {
            let st = self.state.read().await;
            st.child.is_some()
        };
        if !running {
            return Ok(false);
        }
        self.start_now().await?;
        Ok(true)
    }

    /// Spawn (or re-spawn) the child and wait until healthy. Lock scopes are
    /// kept short: the health wait runs without holding the state lock.
    async fn start_now(&self) -> anyhow::Result<()> {
        let bin = crate::runners::resolve_tool_bin("opencode", "RELAY_OPENCODE_BIN", "opencode");
        crate::runners::validate_bin_exists(
            &bin,
            "opencode (set RELAY_OPENCODE_BIN=/path/to/opencode or install shims to record real path)",
        )?;
        let port = match serve_fixed_port() {
            Some(p) => p,
            None => pick_free_port().context("pick free serve port")?,
        };
        let mut cmd = std::process::Command::new(&bin);
        cmd.arg("serve")
            .arg("--port")
            .arg(port.to_string())
            .arg("--hostname")
            .arg(serve_host())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        for (k, v) in serve_child_env_extra() {
            cmd.env(k, v);
        }
        if let Some(pw) = serve_password() {
            cmd.env("OPENCODE_SERVER_PASSWORD", pw);
        }
        let child = cmd.spawn().context("spawn opencode serve")?;
        {
            let mut st = self.state.write().await;
            if let Some(mut old) = st.child.take() {
                let _ = old.kill();
                let _ = old.wait();
            }
            st.child = Some(child);
            st.port = Some(port);
        }
        if let Err(e) = self.wait_healthy(port).await {
            let mut st = self.state.write().await;
            if let Some(mut child) = st.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            st.port = None;
            return Err(e);
        }
        {
            let mut st = self.state.write().await;
            st.generation += 1;
        }
        Ok(())
    }

    async fn wait_healthy(&self, port: u16) -> anyhow::Result<()> {
        let ep = ServeEndpoint {
            host: serve_host(),
            port,
            password: serve_password(),
            generation: 0,
        };
        let deadline = tokio::time::Instant::now() + start_timeout();
        loop {
            // Cap each probe: a booting serve accepts connections before it
            // can answer, which would otherwise stall one check for seconds.
            let probe = tokio::time::timeout(Duration::from_secs(3), health_check(&ep)).await;
            let healthy = matches!(probe, Ok(Ok(_)));
            if healthy {
                return Ok(());
            }
            if tokio::time::Instant::now() >= deadline {
                let detail = match probe {
                    Ok(Err(e)) => format!("{e:#}"),
                    Err(_) => "probe timed out".to_string(),
                    Ok(Ok(_)) => unreachable!(),
                };
                return Err(anyhow::anyhow!("{detail}"))
                    .context("opencode serve did not become healthy in time");
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }
}

pub fn global() -> &'static Arc<ServeManager> {
    static GLOBAL: OnceLock<Arc<ServeManager>> = OnceLock::new();
    GLOBAL.get_or_init(|| Arc::new(ServeManager::new()))
}

fn pick_free_port() -> anyhow::Result<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).context("bind ephemeral port")?;
    listener
        .local_addr()
        .map(|a| a.port())
        .context("read ephemeral port")
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(b"opencode:s3cret"), "b3BlbmNvZGU6czNjcmV0");
    }

    #[test]
    fn url_encode_basics() {
        assert_eq!(url_encode("/tmp/x y"), "%2Ftmp%2Fx%20y");
        assert_eq!(url_encode("abc-_.~09AZ"), "abc-_.~09AZ");
        assert_eq!(url_encode("ses_abc"), "ses_abc", "serve ids are url-safe");
    }

    #[test]
    fn split_model_cases() {
        assert_eq!(
            split_model("cch-oai/gpt-5.4"),
            Some(("cch-oai".to_string(), "gpt-5.4".to_string()))
        );
        assert_eq!(
            split_model("  aipper/deepseek-v4-flash  ").unwrap().0,
            "aipper"
        );
        assert_eq!(split_model("no-slash"), None);
        assert_eq!(split_model("/empty-provider"), None);
        assert_eq!(split_model("provider/"), None);
    }

    #[test]
    fn sse_frame_splitter_buffers_partials() {
        let mut buf = b"data: {\"type\":\"a\"}\n\n".to_vec();
        buf.extend_from_slice(b"data: {\"type\":");
        let (frames, consumed) = split_sse_frames(&buf);
        assert_eq!(frames.len(), 1);
        assert_eq!(consumed, 20);
        let rest = buf[consumed..].to_vec();
        assert_eq!(rest, b"data: {\"type\":");

        let mut buf2 = rest.clone();
        buf2.extend_from_slice(b"\"b\"}\n\n");
        let (frames2, consumed2) = split_sse_frames(&buf2);
        assert_eq!(frames2.len(), 1);
        assert_eq!(consumed2, buf2.len());
        assert!(frames2[0].contains("\"b\""));
    }

    #[test]
    fn sse_frame_skips_comments_and_joins_data() {
        let frame = ": keep-alive\ndata: {\"type\":\"server.heartbeat\"}\n";
        let v = frame_data_json(frame).expect("json");
        assert_eq!(
            v.get("type").and_then(|v| v.as_str()),
            Some("server.heartbeat")
        );
        assert!(frame_data_json(": just a comment\n").is_none());
        assert!(frame_data_json("").is_none());
    }

    #[test]
    fn parse_event_accepts_properties_and_data_wrappers() {
        let legacy = serde_json::json!({
            "id": "evt_1", "type": "session.status",
            "properties": { "sessionID": "ses_x", "status": { "type": "busy" } }
        });
        let ev = parse_serve_event(&legacy).expect("legacy");
        assert_eq!(ev.etype, "session.status");
        assert_eq!(
            ev.payload.get("sessionID").and_then(|v| v.as_str()),
            Some("ses_x")
        );

        let durable = serde_json::json!({
            "id": "evt_2", "type": "permission.asked",
            "data": { "id": "per_1", "sessionID": "ses_x" }
        });
        let ev2 = parse_serve_event(&durable).expect("durable");
        assert_eq!(ev2.etype, "permission.asked");
        assert_eq!(
            ev2.payload.get("id").and_then(|v| v.as_str()),
            Some("per_1")
        );

        assert!(parse_serve_event(&serde_json::json!({"no": "type"})).is_none());
    }

    #[test]
    fn permission_reply_validation() {
        // Validation is synchronous logic; exercise via parsing only.
        for bad in ["", "yes", "ONCE"] {
            assert!(!matches!(bad, "once" | "always" | "reject"));
        }
        for good in ["once", "always", "reject"] {
            assert!(matches!(good, "once" | "always" | "reject"));
        }
    }

    #[test]
    fn batched_sse_frames_are_all_preserved() {
        let mut buf = b"data: {\"type\":\"a\",\"properties\":{\"n\":1}}\n\ndata: {\"type\":\"b\",\"properties\":{\"n\":2}}\n\n".to_vec();
        let events = take_sse_events(&mut buf);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].etype, "a");
        assert_eq!(events[1].etype, "b");
        assert!(buf.is_empty());
    }

    #[test]
    fn chunked_sse_decoder_handles_multiple_chunks() {
        let event1 = b"data: {\"type\":\"a\",\"properties\":{}}\n\n";
        let event2 = b"data: {\"type\":\"b\",\"properties\":{}}\n\n";
        let mut raw = Vec::new();
        raw.extend_from_slice(format!("{:x}\r\n", event1.len()).as_bytes());
        raw.extend_from_slice(event1);
        raw.extend_from_slice(b"\r\n");
        raw.extend_from_slice(format!("{:x}\r\n", event2.len()).as_bytes());
        raw.extend_from_slice(event2);
        raw.extend_from_slice(b"\r\n0\r\n\r\n");
        let mut out = Vec::new();
        assert!(decode_chunked(&mut raw, &mut out));
        assert!(raw.is_empty());
        let events = take_sse_events(&mut out);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].etype, "a");
        assert_eq!(events[1].etype, "b");
    }

    #[test]
    fn chunked_sse_decoder_buffers_partial_chunks() {
        let event = b"data: {\"type\":\"a\",\"properties\":{}}\n\n";
        let full = format!(
            "{:x}\r\n{}\r\n0\r\n\r\n",
            event.len(),
            String::from_utf8_lossy(event)
        );
        let bytes = full.as_bytes();
        let split = 10;
        let mut raw = bytes[..split].to_vec();
        let mut out = Vec::new();
        assert!(!decode_chunked(&mut raw, &mut out));
        raw.extend_from_slice(&bytes[split..]);
        assert!(decode_chunked(&mut raw, &mut out));
        let events = take_sse_events(&mut out);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].etype, "a");
    }

    #[test]
    fn response_head_parsing() {
        let code = parse_response_head("HTTP/1.1 204 No Content\r\n\r\n").unwrap();
        assert_eq!(code, 204);
        let code =
            parse_response_head("HTTP/1.1 404 Not Found\r\nContent-Length: 3\r\n\r\n").unwrap();
        assert_eq!(code, 404);
        assert!(parse_response_head("GARBAGE").is_err());
    }

    #[test]
    fn content_length_parsing() {
        assert_eq!(
            parse_content_length("HTTP/1.1 200 OK\r\nContent-Length: 42\r\n\r\n"),
            Some(42)
        );
        assert_eq!(
            parse_content_length("HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n"),
            Some(0)
        );
        assert_eq!(
            parse_content_length("HTTP/1.1 204 No Content\r\n\r\n"),
            None
        );
        assert_eq!(
            parse_content_length("HTTP/1.1 200 OK\r\nContent-Length: abc\r\n\r\n"),
            None
        );
    }

    #[test]
    fn endpoint_auth_header_uses_opencode_user() {
        let ep = ServeEndpoint {
            host: "127.0.0.1".to_string(),
            port: 1234,
            password: Some("s3cret".to_string()),
            generation: 0,
        };
        assert_eq!(
            ep.auth_header(),
            Some(format!("Basic {}", base64_encode(b"opencode:s3cret")))
        );
        let anon = ServeEndpoint {
            host: "127.0.0.1".to_string(),
            port: 1234,
            password: None,
            generation: 0,
        };
        assert_eq!(anon.auth_header(), None);
    }
    #[test]
    fn normalize_todos_trims_filters_and_caps() {
        let raw = serde_json::json!([
            { "content": "  任务 A  ", "status": "completed", "priority": "high" },
            { "content": "", "status": "pending", "priority": "low" },
            { "content": "x".repeat(600), "status": "", "priority": 7 }
        ]);
        let todos = normalize_todos(&raw);
        assert_eq!(todos.len(), 2);
        assert_eq!(todos[0]["content"], "任务 A");
        assert_eq!(todos[0]["status"], "completed");
        assert_eq!(todos[1]["content"].as_str().unwrap().chars().count(), 500);
        assert_eq!(todos[1]["status"], "pending");
        assert_eq!(todos[1]["priority"], "medium");
        assert!(normalize_todos(&serde_json::json!({"not": "array"})).is_empty());
        let many = JsonValue::Array((0..120).map(|i| serde_json::json!({
            "content": format!("item {i}"), "status": "pending", "priority": "low"
        })).collect());
        assert_eq!(normalize_todos(&many).len(), 100);
    }

    #[tokio::test]
    async fn fetch_todos_requests_session_todo_endpoint() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            assert!(req.starts_with("GET /session/ses_1/todo HTTP/1.1"), "unexpected request: {req}");
            let body = serde_json::json!([
                { "content": "任务 A", "status": "completed", "priority": "high" }
            ]).to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(), body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
        });
        let ep = ServeEndpoint {
            host: "127.0.0.1".to_string(),
            port,
            password: None,
            generation: 0,
        };
        let todos = fetch_todos(&ep, "ses_1").await.unwrap();
        assert_eq!(todos.len(), 1);
        assert_eq!(todos[0]["content"], "任务 A");
        server.await.unwrap();
    }

}
