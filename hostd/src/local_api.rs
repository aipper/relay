use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::Response,
    routing::{get, post},
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::sync::{Mutex, broadcast, oneshot};

use crate::fs_git;
use crate::run_manager::{RunManager, RunSummary};

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut out = String::with_capacity(std::cmp::min(s.len(), max_chars));
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

#[derive(Clone)]
pub struct LocalState {
    pub rm: RunManager,
    pub pending_tool_permissions: Arc<Mutex<HashMap<String, oneshot::Sender<bool>>>>,
}

#[derive(Deserialize, Serialize)]
pub struct StartRunRequest {
    pub tool: String,
    pub cmd: String,
    pub cwd: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub thread_id: Option<serde_json::Value>,
    #[serde(default)]
    pub provider_session_id: Option<serde_json::Value>,
    #[serde(default)]
    pub provider_session: Option<serde_json::Value>,
    #[serde(default)]
    pub context_cleared: Option<serde_json::Value>,
    #[serde(default)]
    pub handoff_snapshot_path: Option<serde_json::Value>,
    #[serde(default)]
    pub initial_input: Option<serde_json::Value>,
}

#[derive(Serialize)]
pub struct StartRunResponse {
    pub run_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_session: Option<serde_json::Value>,
}

#[derive(Deserialize)]
pub struct EnsureProjectRequest {
    pub path: String,
}

async fn projects_ensure(
    Json(req): Json<EnsureProjectRequest>,
) -> Result<Json<fs_git::ResolvedProject>, (StatusCode, String)> {
    tokio::task::spawn_blocking(move || fs_git::resolve_project(&req.path))
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map(Json)
}
#[derive(Deserialize)]
pub struct InputRequest {
    pub input_id: String,
    pub text: String,
    #[serde(default)]
    pub actor: Option<String>,
}

#[derive(Deserialize)]
pub struct StopRequest {
    #[serde(default)]
    pub signal: Option<String>,
}

#[derive(Deserialize)]
pub struct ReadFileQuery {
    pub path: String,
    #[serde(default)]
    pub actor: Option<String>,
}

#[derive(Serialize)]
pub struct ReadFileResponse {
    pub path: String,
    pub content: String,
    pub truncated: bool,
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: String,
    #[serde(default)]
    pub actor: Option<String>,
}

#[derive(Serialize)]
pub struct SearchMatch {
    pub path: String,
    pub line: i64,
    pub column: i64,
    pub text: String,
}

#[derive(Serialize)]
pub struct SearchResponse {
    pub matches: Vec<SearchMatch>,
    pub truncated: bool,
}

#[derive(Serialize)]
pub struct GitTextResponse {
    pub stdout: String,
    pub truncated: bool,
}

async fn start_run(
    State(state): State<Arc<LocalState>>,
    Json(req): Json<StartRunRequest>,
) -> Result<Json<StartRunResponse>, (StatusCode, String)> {
    let cmd = if req.cmd.trim().is_empty() {
        req.tool.clone()
    } else {
        req.cmd.clone()
    };
    let raw =
        serde_json::to_value(&req).map_err(|e| (StatusCode::BAD_REQUEST, format!("{e:#}")))?;
    let ext = crate::run_manager::parse_run_start_extensions(&raw)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("{e:#}")))?;
    let info = state
        .rm
        .start_run_with_options(crate::run_manager::StartRunOptions {
            tool: req.tool,
            cmd,
            cwd: req.cwd,
            model: req.model,
            project_id: req.project_id,
            thread_id: ext.thread_id,
            provider_session_id: ext.provider_session_id,
            provider_session: ext.provider_session,
            context_cleared: ext.context_cleared,
            handoff_snapshot_path: ext.handoff_snapshot_path,
            initial_input: ext.initial_input,
        })
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("{e:#}")))?;
    Ok(Json(StartRunResponse {
        run_id: info.run_id,
        thread_id: info.thread_id,
        provider_session_id: info.provider_session_id,
        provider_session: info.provider_session,
    }))
}

async fn send_input(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
    Json(req): Json<InputRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let actor = req.actor.as_deref().unwrap_or("cli");
    state
        .rm
        .send_input(&run_id, actor, &req.input_id, &req.text)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn stop_run(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
    Json(req): Json<StopRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let signal = req.signal.as_deref().unwrap_or("term");
    state
        .rm
        .stop_run(&run_id, signal)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_runs(State(state): State<Arc<LocalState>>) -> Json<Vec<RunSummary>> {
    Json(state.rm.list_runs().await)
}

async fn stream_stdout(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
) -> Result<Response, (StatusCode, String)> {
    // Ensure the run exists.
    let _ = state
        .rm
        .get_run_cwd(&run_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let rx = state.rm.subscribe();
    let stream = futures_util::stream::unfold(Some(rx), move |maybe_rx| {
        let run_id = run_id.clone();
        async move {
            let mut rx = maybe_rx?;
            loop {
                match rx.recv().await {
                    Ok(env) => {
                        if env.run_id.as_deref() != Some(run_id.as_str()) {
                            continue;
                        }
                        if env.r#type == "run.exited" {
                            return None;
                        }
                        if env.r#type != "run.output" {
                            continue;
                        }
                        let text = env.data.get("text").and_then(|v| v.as_str()).unwrap_or("");
                        return Some((
                            Ok::<Bytes, std::io::Error>(Bytes::from(text.to_string())),
                            Some(rx),
                        ));
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => return None,
                }
            }
        }
    });

    let body = Body::from_stream(stream);
    let mut resp = Response::new(body);
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        "text/plain; charset=utf-8".parse().unwrap(),
    );
    Ok(resp)
}

async fn stream_stdin(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
    body: Body,
) -> Result<StatusCode, (StatusCode, String)> {
    // Ensure the run exists.
    let _ = state
        .rm
        .get_run_cwd(&run_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
        state
            .rm
            .write_stdin_bytes(&run_id, "cli", &chunk)
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn fs_read(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
    Query(q): Query<ReadFileQuery>,
) -> Result<Json<ReadFileResponse>, (StatusCode, String)> {
    let cwd = state
        .rm
        .get_run_cwd(&run_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let actor = q.actor.as_deref().unwrap_or("local");
    const MAX_BYTES: usize = 1024 * 1024;
    let rel = q.path.clone();
    let request_id = uuid::Uuid::new_v4().to_string();
    let started = std::time::Instant::now();
    let _ = state
        .rm
        .emit_run_event(
            &run_id,
            "tool.call",
            json!({
                "request_id": request_id,
                "tool": "fs.read",
                "actor": actor,
                "args": { "path": rel }
            }),
        )
        .await;
    let result = tokio::task::spawn_blocking({
        let cwd = cwd.clone();
        let rel = q.path.clone();
        move || fs_git::read_utf8_file(&cwd, &rel, MAX_BYTES)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
    let duration_ms = started.elapsed().as_millis() as i64;
    let (content, truncated) = match result {
        Ok(Ok(v)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "fs.read",
                        "actor": actor,
                        "ok": true,
                        "duration_ms": duration_ms,
                        "result": { "path": q.path, "truncated": v.1 }
                    }),
                )
                .await;
            v
        }
        Ok(Err((_, msg))) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "fs.read",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::BAD_REQUEST, "fs.read failed".into()));
        }
        Err((_, msg)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "fs.read",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, msg));
        }
    };

    Ok(Json(ReadFileResponse {
        path: q.path,
        content,
        truncated,
    }))
}

async fn fs_search(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<SearchResponse>, (StatusCode, String)> {
    let cwd = state
        .rm
        .get_run_cwd(&run_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let qstr = q.q.clone();
    let actor = q.actor.as_deref().unwrap_or("local");
    let request_id = uuid::Uuid::new_v4().to_string();
    let started = std::time::Instant::now();
    let _ = state
        .rm
        .emit_run_event(
            &run_id,
            "tool.call",
            json!({
                "request_id": request_id,
                "tool": "fs.search",
                "actor": actor,
                "args": { "q": qstr }
            }),
        )
        .await;
    let result = tokio::task::spawn_blocking({
        let cwd = cwd.clone();
        let qstr = q.q.clone();
        move || fs_git::rg_search(&cwd, &qstr, 200)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
    let duration_ms = started.elapsed().as_millis() as i64;
    let (rows, truncated) = match result {
        Ok(Ok(v)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "fs.search",
                        "actor": actor,
                        "ok": true,
                        "duration_ms": duration_ms,
                        "result": { "truncated": v.1, "count": v.0.len() }
                    }),
                )
                .await;
            v
        }
        Ok(Err((_, msg))) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "fs.search",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::BAD_REQUEST, "fs.search failed".into()));
        }
        Err((_, msg)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "fs.search",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, msg));
        }
    };
    let matches = rows
        .into_iter()
        .map(|(path, line, column, text)| SearchMatch {
            path,
            line,
            column,
            text,
        })
        .collect::<Vec<_>>();

    Ok(Json(SearchResponse { matches, truncated }))
}

#[derive(Deserialize)]
pub struct ActorQuery {
    #[serde(default)]
    pub actor: Option<String>,
}

async fn git_status(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
    Query(q): Query<ActorQuery>,
) -> Result<Json<GitTextResponse>, (StatusCode, String)> {
    let cwd = state
        .rm
        .get_run_cwd(&run_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    const MAX: usize = 200_000;
    let actor = q.actor.as_deref().unwrap_or("local");
    let request_id = uuid::Uuid::new_v4().to_string();
    let started = std::time::Instant::now();
    let _ = state
        .rm
        .emit_run_event(
            &run_id,
            "tool.call",
            json!({
                "request_id": request_id,
                "tool": "git.status",
                "actor": actor,
                "args": {}
            }),
        )
        .await;
    let result = tokio::task::spawn_blocking({
        let cwd = cwd.clone();
        move || fs_git::git_status(&cwd, MAX)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
    let duration_ms = started.elapsed().as_millis() as i64;
    let (stdout, truncated) = match result {
        Ok(Ok(v)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "git.status",
                        "actor": actor,
                        "ok": true,
                        "duration_ms": duration_ms,
                        "result": { "truncated": v.1 }
                    }),
                )
                .await;
            v
        }
        Ok(Err((_, msg))) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "git.status",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::BAD_REQUEST, "git.status failed".into()));
        }
        Err((_, msg)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "git.status",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, msg));
        }
    };

    Ok(Json(GitTextResponse { stdout, truncated }))
}

#[derive(Deserialize)]
pub struct GitDiffQuery {
    pub path: Option<String>,
    #[serde(default)]
    pub actor: Option<String>,
}

async fn git_diff(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
    Query(q): Query<GitDiffQuery>,
) -> Result<Json<GitTextResponse>, (StatusCode, String)> {
    let cwd = state
        .rm
        .get_run_cwd(&run_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    const MAX: usize = 400_000;
    let rel = q.path.clone();
    let actor = q.actor.as_deref().unwrap_or("local");
    let request_id = uuid::Uuid::new_v4().to_string();
    let started = std::time::Instant::now();
    let _ = state
        .rm
        .emit_run_event(
            &run_id,
            "tool.call",
            json!({
                "request_id": request_id,
                "tool": "git.diff",
                "actor": actor,
                "args": { "path": rel }
            }),
        )
        .await;
    let result = tokio::task::spawn_blocking({
        let cwd = cwd.clone();
        let rel = q.path.clone();
        move || fs_git::git_diff(&cwd, rel.as_deref(), MAX)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
    let duration_ms = started.elapsed().as_millis() as i64;
    let (stdout, truncated) = match result {
        Ok(Ok(v)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "git.diff",
                        "actor": actor,
                        "ok": true,
                        "duration_ms": duration_ms,
                        "result": { "truncated": v.1 }
                    }),
                )
                .await;
            v
        }
        Ok(Err((_, msg))) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "git.diff",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::BAD_REQUEST, "git.diff failed".into()));
        }
        Err((_, msg)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "git.diff",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, msg));
        }
    };

    Ok(Json(GitTextResponse { stdout, truncated }))
}

#[derive(Deserialize)]
pub struct WriteFileRequest {
    pub path: String,
    pub content: String,
    #[serde(default)]
    pub actor: Option<String>,
}

#[derive(Serialize)]
pub struct WriteFileResponse {
    pub path: String,
    pub bytes_written: i64,
    pub truncated: bool,
}

async fn fs_write(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
    Json(req): Json<WriteFileRequest>,
) -> Result<Json<WriteFileResponse>, (StatusCode, String)> {
    let cwd = state
        .rm
        .get_run_cwd(&run_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let actor = req.actor.as_deref().unwrap_or("local");
    let request_id = uuid::Uuid::new_v4().to_string();
    let started = std::time::Instant::now();

    let bytes = req.content.as_bytes().len() as i64;
    let preview_limit = 2000;
    let preview_raw = truncate_chars(&req.content, preview_limit);
    let content_preview = state.rm.redact_string(&preview_raw);
    let content_truncated = req.content.chars().count() > preview_limit;
    let rel = req.path.clone();
    let args_for_event = json!({
        "path": rel.clone(),
        "bytes": bytes,
        "content_preview": content_preview,
        "content_truncated": content_truncated
    });

    let _ = state
        .rm
        .emit_run_event(
            &run_id,
            "tool.call",
            json!({
                "request_id": request_id,
                "tool": "rpc.fs.write",
                "actor": actor,
                "args": args_for_event.clone()
            }),
        )
        .await;

    let op_args_summary = truncate_chars(&format!("path={} bytes={}", req.path, bytes), 80);
    let prompt = if op_args_summary.trim().is_empty() {
        "需要审批：rpc.fs.write".to_string()
    } else {
        format!("需要审批：rpc.fs.write {op_args_summary}")
    };

    let auto_approved = state.rm.is_tool_allowlisted(&run_id, "rpc.fs.write").await;

    let approved = if auto_approved {
        true
    } else {
        let key = format!("{run_id}:{request_id}");
        let (tx, rx) = oneshot::channel::<bool>();
        {
            let mut map = state.pending_tool_permissions.lock().await;
            map.insert(key.clone(), tx);
        }
        let _ = state
            .rm
            .emit_run_event(
                &run_id,
                "run.permission_requested",
                json!({
                    "request_id": request_id,
                    "reason": "permission",
                    "prompt": prompt,
                    "op_tool": "rpc.fs.write",
                    "op_args": args_for_event,
                    "op_args_summary": op_args_summary,
                    "approve_text": "",
                    "deny_text": "",
                    "actions": [
                        { "id": "approve", "label": "Approve", "behavior": "approve" },
                        { "id": "deny", "label": "Deny", "behavior": "deny" }
                    ]
                }),
            )
            .await;

        match tokio::time::timeout(Duration::from_secs(600), rx).await {
            Ok(Ok(v)) => v,
            Ok(Err(_)) => false,
            Err(_) => {
                let mut map = state.pending_tool_permissions.lock().await;
                map.remove(&key);
                let duration_ms = started.elapsed().as_millis() as i64;
                let _ = state
                    .rm
                    .emit_run_event(
                        &run_id,
                        "tool.result",
                        json!({
                            "request_id": request_id,
                            "tool": "rpc.fs.write",
                            "actor": actor,
                            "ok": false,
                            "duration_ms": duration_ms,
                            "error": "timeout"
                        }),
                    )
                    .await;
                return Err((StatusCode::REQUEST_TIMEOUT, "timeout".into()));
            }
        }
    };

    if !approved {
        let duration_ms = started.elapsed().as_millis() as i64;
        let _ = state
            .rm
            .emit_run_event(
                &run_id,
                "tool.result",
                json!({
                    "request_id": request_id,
                    "tool": "rpc.fs.write",
                    "actor": actor,
                    "ok": false,
                    "duration_ms": duration_ms,
                    "error": "denied"
                }),
            )
            .await;
        return Err((StatusCode::FORBIDDEN, "denied".into()));
    }

    let rel_for_exec = rel.clone();
    let content = req.content.clone();
    let result = tokio::task::spawn_blocking(move || {
        crate::fs_git::write_utf8_file(&cwd, &rel_for_exec, &content, 1024 * 1024)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
    let duration_ms = started.elapsed().as_millis() as i64;
    let (bytes_written, truncated) = match result {
        Ok(Ok(v)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "rpc.fs.write",
                        "actor": actor,
                        "ok": true,
                        "duration_ms": duration_ms,
                        "result": { "path": rel, "bytes_written": v.0, "truncated": v.1 }
                    }),
                )
                .await;
            v
        }
        Ok(Err((_, msg))) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "rpc.fs.write",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::BAD_REQUEST, "fs.write failed".into()));
        }
        Err((_, msg)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "rpc.fs.write",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, msg));
        }
    };

    Ok(Json(WriteFileResponse {
        path: req.path,
        bytes_written,
        truncated,
    }))
}

#[derive(Deserialize)]
pub struct BashRequest {
    pub cmd: String,
    #[serde(default)]
    pub actor: Option<String>,
}

#[derive(Serialize)]
pub struct BashResponse {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i64,
    pub truncated: bool,
}

async fn bash_run(
    State(state): State<Arc<LocalState>>,
    Path(run_id): Path<String>,
    Json(req): Json<BashRequest>,
) -> Result<Json<BashResponse>, (StatusCode, String)> {
    let cwd = state
        .rm
        .get_run_cwd(&run_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let actor = req.actor.as_deref().unwrap_or("local");
    let request_id = uuid::Uuid::new_v4().to_string();
    let started = std::time::Instant::now();

    let cmd_redacted = state.rm.redact_string(&req.cmd);
    let args_for_event = json!({ "cmd": cmd_redacted.clone() });
    let _ = state
        .rm
        .emit_run_event(
            &run_id,
            "tool.call",
            json!({
                "request_id": request_id,
                "tool": "rpc.bash",
                "actor": actor,
                "args": args_for_event.clone()
            }),
        )
        .await;

    let op_args_summary = truncate_chars(&format!("cmd={cmd_redacted}"), 80);
    let prompt = if op_args_summary.trim().is_empty() {
        "需要审批：bash".to_string()
    } else {
        format!("需要审批：bash {op_args_summary}")
    };

    let auto_approved = state.rm.is_tool_allowlisted(&run_id, "bash").await;

    let approved = if auto_approved {
        true
    } else {
        let key = format!("{run_id}:{request_id}");
        let (tx, rx) = oneshot::channel::<bool>();
        {
            let mut map = state.pending_tool_permissions.lock().await;
            map.insert(key.clone(), tx);
        }
        let _ = state
            .rm
            .emit_run_event(
                &run_id,
                "run.permission_requested",
                json!({
                    "request_id": request_id,
                    "reason": "permission",
                    "prompt": prompt,
                    "op_tool": "bash",
                    "op_args": args_for_event,
                    "op_args_summary": op_args_summary,
                    "approve_text": "",
                    "deny_text": "",
                    "actions": [
                        { "id": "approve", "label": "Approve", "behavior": "approve" },
                        { "id": "deny", "label": "Deny", "behavior": "deny" }
                    ]
                }),
            )
            .await;

        match tokio::time::timeout(Duration::from_secs(600), rx).await {
            Ok(Ok(v)) => v,
            Ok(Err(_)) => false,
            Err(_) => {
                let mut map = state.pending_tool_permissions.lock().await;
                map.remove(&key);
                let duration_ms = started.elapsed().as_millis() as i64;
                let _ = state
                    .rm
                    .emit_run_event(
                        &run_id,
                        "tool.result",
                        json!({
                            "request_id": request_id,
                            "tool": "rpc.bash",
                            "actor": actor,
                            "ok": false,
                            "duration_ms": duration_ms,
                            "error": "timeout"
                        }),
                    )
                    .await;
                return Err((StatusCode::REQUEST_TIMEOUT, "timeout".into()));
            }
        }
    };

    if !approved {
        let duration_ms = started.elapsed().as_millis() as i64;
        let _ = state
            .rm
            .emit_run_event(
                &run_id,
                "tool.result",
                json!({
                    "request_id": request_id,
                    "tool": "rpc.bash",
                    "actor": actor,
                    "ok": false,
                    "duration_ms": duration_ms,
                    "error": "denied"
                }),
            )
            .await;
        return Err((StatusCode::FORBIDDEN, "denied".into()));
    }

    let cmd = req.cmd.clone();
    let result =
        tokio::task::spawn_blocking(move || crate::fs_git::bash_exec(&cwd, &cmd, 200_000, 200_000))
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
    let duration_ms = started.elapsed().as_millis() as i64;

    let (stdout, stderr, exit_code, truncated) = match result {
        Ok(Ok(v)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "rpc.bash",
                        "actor": actor,
                        "ok": true,
                        "duration_ms": duration_ms,
                        "result": { "exit_code": v.2, "truncated": v.3, "stdout_len": v.0.len(), "stderr_len": v.1.len() }
                    }),
                )
                .await;
            v
        }
        Ok(Err((_, msg))) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "rpc.bash",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::BAD_REQUEST, "bash failed".into()));
        }
        Err((_, msg)) => {
            let _ = state
                .rm
                .emit_run_event(
                    &run_id,
                    "tool.result",
                    json!({
                        "request_id": request_id,
                        "tool": "rpc.bash",
                        "actor": actor,
                        "ok": false,
                        "duration_ms": duration_ms,
                        "error": msg
                    }),
                )
                .await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, msg));
        }
    };

    Ok(Json(BashResponse {
        stdout,
        stderr,
        exit_code,
        truncated,
    }))
}

#[derive(Deserialize)]
pub struct SetDefaultModelRequest {
    pub new_default_model: String,
}

#[derive(Serialize)]
pub struct SetDefaultModelResponse {
    pub previous_default_model: Option<String>,
    pub new_default_model: String,
    pub backup_file: String,
    pub serve_restarted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serve_restart_error: Option<String>,
}

async fn set_default_model(
    Json(req): Json<SetDefaultModelRequest>,
) -> Result<Json<SetDefaultModelResponse>, (StatusCode, String)> {
    let model = req.new_default_model.clone();
    let outcome =
        tokio::task::spawn_blocking(move || crate::run_manager::set_opencode_default_model(&model))
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("set default model task failed: {e}"),
                )
            })?
            .map_err(|e| (StatusCode::BAD_REQUEST, format!("{e:#}")))?;

    // Config changed: restart serve so the new default takes effect
    // (serve never hot-reloads opencode.json).
    let (serve_restarted, serve_restart_error) =
        match crate::opencode_serve::global().restart().await {
            Ok(restarted) => (restarted, None),
            Err(e) => (false, Some(format!("{e:#}"))),
        };
    let backup_file = outcome
        .backup_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    tracing::info!(
        backup_file = %backup_file,
        serve_restarted = serve_restarted,
        "opencode default model updated (local api)"
    );
    Ok(Json(SetDefaultModelResponse {
        previous_default_model: outcome.previous_model,
        new_default_model: outcome.new_model,
        backup_file,
        serve_restarted,
        serve_restart_error,
    }))
}

#[derive(Deserialize)]
pub struct ProviderSessionsListRequest {
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Deserialize)]
pub struct ProviderSessionsSearchRequest {
    #[serde(default)]
    pub provider: Option<String>,
    pub query: String,
    #[serde(default)]
    pub limit: Option<u32>,
}

async fn provider_sessions_list(
    Json(req): Json<ProviderSessionsListRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let provider = relay_protocol::normalize_provider(req.provider.as_deref())
        .map_err(|_| (StatusCode::BAD_REQUEST, "invalid_provider".to_string()))?;
    if let Some(q) = req.q.as_deref()
        && relay_protocol::validate_provider_query(q, false, "q").is_err()
    {
        return Err((StatusCode::BAD_REQUEST, "invalid_query".to_string()));
    }
    let limit = relay_protocol::clamp_provider_sessions_limit(req.limit) as usize;
    let (candidates, truncated) =
        crate::provider_sessions::scan_provider_sessions(&provider, req.q.as_deref(), limit)
            .await
            .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(json!({
        "provider_sessions": candidates,
        "truncated": truncated
    })))
}

async fn provider_sessions_search(
    Json(req): Json<ProviderSessionsSearchRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let provider = relay_protocol::normalize_provider(req.provider.as_deref())
        .map_err(|_| (StatusCode::BAD_REQUEST, "invalid_provider".to_string()))?;
    if relay_protocol::validate_provider_query(&req.query, true, "query").is_err() {
        return Err((StatusCode::BAD_REQUEST, "invalid_query".to_string()));
    }
    let limit = relay_protocol::clamp_provider_sessions_limit(req.limit) as usize;
    let (candidates, truncated) =
        crate::provider_sessions::scan_provider_sessions(&provider, Some(&req.query), limit)
            .await
            .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(json!({
        "provider_sessions": candidates,
        "truncated": truncated
    })))
}

#[derive(Deserialize)]
pub struct HandoffWriteRequest {
    pub snapshot_id: String,
    pub content: String,
}

async fn handoff_write(
    Json(req): Json<HandoffWriteRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let outcome = tokio::task::spawn_blocking(move || {
        crate::provider_sessions::write_handoff_snapshot(&req.snapshot_id, &req.content)
    })
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "handoff_write_failed".to_string(),
        )
    })?
    .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(Json(json!({
        "snapshot_id": outcome.snapshot_id,
        "absolute_path": outcome.absolute_path,
        "bytes": outcome.bytes
    })))
}

#[derive(Deserialize, Serialize)]
pub struct ProviderSessionsResumeRequest {
    pub thread_id: String,
    pub provider_session_id: String,
    #[serde(default)]
    pub provider: Option<String>,
    pub native_session_id: String,
    pub locator_kind: relay_protocol::ProviderSessionLocatorKind,
    pub locator: String,
    pub project_id: String,
    pub project_root: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub initial_input: Option<relay_protocol::ThreadInitialInput>,
}

async fn provider_sessions_resume(
    State(state): State<Arc<LocalState>>,
    Json(req): Json<ProviderSessionsResumeRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if !relay_protocol::scalars::is_valid_identifier(&req.thread_id) {
        return Err((StatusCode::BAD_REQUEST, "invalid_thread_id".to_string()));
    }
    if !relay_protocol::scalars::is_valid_identifier(&req.provider_session_id) {
        return Err((
            StatusCode::BAD_REQUEST,
            "invalid_provider_session_id".to_string(),
        ));
    }
    if !relay_protocol::scalars::is_valid_identifier(&req.project_id) {
        return Err((StatusCode::BAD_REQUEST, "invalid_project_id".to_string()));
    }
    let provider = relay_protocol::normalize_provider(req.provider.as_deref())
        .map_err(|_| (StatusCode::BAD_REQUEST, "invalid_provider".to_string()))?;
    let desc = relay_protocol::ProviderSessionDescriptor {
        provider: provider.clone(),
        native_session_id: req.native_session_id.clone(),
        locator_kind: req.locator_kind,
        locator: req.locator.clone(),
        title: None,
        cwd: None,
    };
    relay_protocol::validate_provider_session_descriptor(&desc).map_err(|f| {
        (
            StatusCode::BAD_REQUEST,
            format!("invalid_provider_session: {f}"),
        )
    })?;
    if let Some(input) = req.initial_input.as_ref() {
        let as_req = relay_protocol::ThreadInputRequestData {
            input_id: input.input_id.clone(),
            actor: input.actor.clone(),
            text: input.text.clone(),
        };
        if let Err(f) = relay_protocol::validate_thread_input(&as_req) {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("invalid_initial_input: {f}"),
            ));
        }
    }
    let tool = provider.clone();
    let info = state
        .rm
        .start_run_with_options(crate::run_manager::StartRunOptions {
            tool: tool.clone(),
            cmd: tool,
            cwd: Some(req.project_root),
            model: req.model.filter(|s| !s.trim().is_empty()),
            project_id: Some(req.project_id),
            thread_id: Some(req.thread_id),
            provider_session_id: Some(req.provider_session_id),
            provider_session: Some(desc),
            context_cleared: None,
            handoff_snapshot_path: None,
            initial_input: req.initial_input,
        })
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("{e:#}")))?;
    Ok(Json(json!({
        "run_id": info.run_id,
        "thread_id": info.thread_id,
        "provider_session_id": info.provider_session_id,
        "provider_session": info.provider_session,
    })))
}

pub fn router(state: Arc<LocalState>) -> Router {
    Router::new()
        .route("/runs", post(start_run).get(list_runs))
        .route("/runs/:run_id/stdout", get(stream_stdout))
        .route("/runs/:run_id/stdin", post(stream_stdin))
        .route("/runs/:run_id/input", post(send_input))
        .route("/runs/:run_id/stop", post(stop_run))
        .route("/runs/:run_id/fs/read", get(fs_read))
        .route("/runs/:run_id/fs/search", get(fs_search))
        .route("/runs/:run_id/fs/write", post(fs_write))
        .route("/runs/:run_id/git/status", get(git_status))
        .route("/runs/:run_id/git/diff", get(git_diff))
        .route("/runs/:run_id/bash", post(bash_run))
        .route("/opencode/default_model", post(set_default_model))
        .route("/projects/ensure", post(projects_ensure))
        .route("/provider_sessions/list", post(provider_sessions_list))
        .route("/provider_sessions/search", post(provider_sessions_search))
        .route("/provider_sessions/resume", post(provider_sessions_resume))
        .route("/handoff/write", post(handoff_write))
        .with_state(state)
}
