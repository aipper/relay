mod coalescer;
mod config;
mod db;
mod push;
mod transport;
use argon2::PasswordHasher;
use argon2::PasswordVerifier;
use argon2::password_hash::SaltString;
use axum::{
    Json, Router,
    extract::{
        ConnectInfo, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::HeaderMap,
    http::HeaderValue,
    http::StatusCode,
    http::header,
    response::IntoResponse,
    routing::{get, post},
};
use chrono::{Duration, Utc};
use futures_util::StreamExt;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation};
use rand_core::OsRng;
use relay_protocol::{
    HostHello, WsEnvelope,
    close_codes::HostCloseReason,
    limits::{RELAY_LIMITS, RelayLimits},
    payload::bound_envelope_payload,
    redaction::Redactor,
    scalars::{is_valid_identifier, validate_envelope_identifiers},
};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use sqlx::Executor;
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::Arc,
    time::{Duration as StdDuration, Instant},
};
use tokio::sync::RwLock;
use tokio::sync::{broadcast, mpsc};
use tokio::time::{MissedTickBehavior, interval_at, sleep, timeout};
use tracing_subscriber::prelude::*;

#[derive(Serialize)]
struct HealthResponse {
    name: &'static str,
    version: &'static str,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        name: "relay-server",
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[derive(Clone)]
struct AppState {
    cfg: config::Config,
    db: db::Db,
    app_tx: broadcast::Sender<WsEnvelope>,
    jwt_encoding: EncodingKey,
    jwt_decoding: DecodingKey,
    redactor: Arc<Redactor>,
    hosts_tx: Arc<RwLock<transport::HostRegistry>>,
    run_to_host: Arc<RwLock<HashMap<String, String>>>,
    web_dist_dir: Option<std::path::PathBuf>,
    server_log_path: Option<std::path::PathBuf>,
    pre_auth: Arc<transport::PreAuthLimiter>,
    metrics: Arc<transport::RelayMetrics>,
    limits: RelayLimits,
    push: push::PushService,
}

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Serialize)]
struct LoginResponse {
    access_token: String,
    expires_at: String,
}

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String,
    exp: usize,
}

async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<axum::response::Response, (StatusCode, String)> {
    if req.username != state.cfg.admin_username {
        return Err((StatusCode::UNAUTHORIZED, "invalid credentials".into()));
    }

    let parsed_hash = argon2::PasswordHash::new(&state.cfg.admin_password_hash).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "bad password hash".into(),
        )
    })?;
    argon2::Argon2::default()
        .verify_password(req.password.as_bytes(), &parsed_hash)
        .map_err(|_| (StatusCode::UNAUTHORIZED, "invalid credentials".into()))?;

    let now = Utc::now();
    let expires_at = now + RELAY_LIMITS.app_session_ttl();
    let session_id = format!("sess_{}", uuid::Uuid::new_v4().simple());
    let session_token = push::random_token();
    db::create_app_session(
        &state.db,
        &session_id,
        &sha256_hex(&session_token),
        &now.to_rfc3339(),
        &expires_at.to_rfc3339(),
    )
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "session create failed".into(),
        )
    })?;

    let exp = (Utc::now() + Duration::hours(24)).timestamp() as usize;
    let claims = Claims {
        sub: "admin".into(),
        exp,
    };
    let token =
        jsonwebtoken::encode(&Header::default(), &claims, &state.jwt_encoding).map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "token encode failed".into(),
            )
        })?;
    let cookie = build_session_cookie(
        &session_token,
        is_https_request(&headers),
        RELAY_LIMITS.app_session_ttl_secs,
    );
    let mut resp = Json(LoginResponse {
        access_token: token,
        expires_at: expires_at.to_rfc3339(),
    })
    .into_response();
    let cookie_value = HeaderValue::from_str(&cookie).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "cookie encode failed".into(),
        )
    })?;
    resp.headers_mut().insert(header::SET_COOKIE, cookie_value);
    Ok(resp)
}

#[derive(Deserialize)]
struct PairCompleteRequest {
    code: String,
}

#[derive(Deserialize)]
struct PushSubscriptionKeys {
    p256dh: String,
    auth: String,
}

#[derive(Deserialize)]
struct PushSubscribeRequest {
    endpoint: String,
    keys: PushSubscriptionKeys,
}

#[derive(Deserialize)]
struct PushUnsubscribeRequest {
    endpoint: String,
}

fn pairing_origin(state: &AppState, headers: &HeaderMap) -> String {
    if let Some(base) = state.cfg.public_base_url.as_deref() {
        return base.trim_end_matches('/').to_string();
    }
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(',').next().unwrap_or("").trim())
        .filter(|v| *v == "http" || *v == "https")
        .unwrap_or("http");
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|h| !h.is_empty() && !h.chars().any(|c| c.is_whitespace() || c.is_control()))
        .unwrap_or("localhost:8787");
    format!("{scheme}://{host}")
}

async fn auth_session(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    match authenticate_request(&state, &headers).await {
        Ok(auth) => Json(serde_json::json!({
            "authenticated": true,
            "username": auth.subject,
            "expires_at": auth.expires_at.to_rfc3339(),
        }))
        .into_response(),
        Err((StatusCode::UNAUTHORIZED, _)) => (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "authenticated": false })),
        )
            .into_response(),
        Err(err) => err.into_response(),
    }
}

async fn auth_logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Some(token) = cookie_value(&headers, "relay_session") {
        let now = Utc::now().to_rfc3339();
        if let Ok(Some(session)) =
            db::find_valid_app_session_by_token_hash(&state.db, &sha256_hex(&token), &now).await
        {
            let _ = db::revoke_app_session(&state.db, &session.id, &now).await;
        }
    }
    let mut resp = StatusCode::NO_CONTENT.into_response();
    if let Ok(cookie) = HeaderValue::from_str(&clear_session_cookie(is_https_request(&headers))) {
        resp.headers_mut().insert(header::SET_COOKIE, cookie);
    }
    resp
}

async fn pair_start(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(err) = authenticate_request(&state, &headers).await {
        return err.into_response();
    }
    let now = Utc::now();
    let expires_at = now + RELAY_LIMITS.pairing_code_ttl();
    let code = push::random_token();
    if db::create_pairing_code(
        &state.db,
        &sha256_hex(&code),
        &now.to_rfc3339(),
        &expires_at.to_rfc3339(),
    )
    .await
    .is_err()
    {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "pairing code create failed",
        )
            .into_response();
    }
    let url = format!("{}/#/pair?code={code}", pairing_origin(&state, &headers));
    let qr_svg = match qrcode::QrCode::new(url.as_bytes()) {
        Ok(qr) => qr
            .render::<qrcode::render::svg::Color>()
            .dark_color(qrcode::render::svg::Color("currentColor"))
            .light_color(qrcode::render::svg::Color("transparent"))
            .min_dimensions(240, 240)
            .build(),
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "pairing QR render failed",
            )
                .into_response();
        }
    };
    Json(serde_json::json!({
        "code": code,
        "url": url,
        "qr_svg": qr_svg,
        "expires_at": expires_at.to_rfc3339(),
    }))
    .into_response()
}

async fn pair_complete(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<PairCompleteRequest>,
) -> impl IntoResponse {
    if !state.pre_auth.check_and_record(addr.ip(), Instant::now()) {
        state.metrics.inc_pre_auth_rate_limited();
        return (StatusCode::TOO_MANY_REQUESTS, "too many attempts").into_response();
    }
    let code = req.code.trim();
    if code.is_empty() || code.len() > 128 {
        return (StatusCode::UNAUTHORIZED, "invalid or expired pairing code").into_response();
    }
    let now = Utc::now();
    let session_id = format!("sess_{}", uuid::Uuid::new_v4().simple());
    let session_token = push::random_token();
    let expires_at = now + RELAY_LIMITS.app_session_ttl();
    match db::consume_pairing_code_and_create_session(
        &state.db,
        &sha256_hex(code),
        &now.to_rfc3339(),
        &session_id,
        &sha256_hex(&session_token),
        &now.to_rfc3339(),
        &expires_at.to_rfc3339(),
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => {
            return (StatusCode::UNAUTHORIZED, "invalid or expired pairing code").into_response();
        }
        Err(_) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, "pairing complete failed").into_response();
        }
    }
    let cookie = build_session_cookie(
        &session_token,
        is_https_request(&headers),
        RELAY_LIMITS.app_session_ttl_secs,
    );
    let mut resp = Json(serde_json::json!({
        "username": state.cfg.admin_username,
        "expires_at": expires_at.to_rfc3339(),
    }))
    .into_response();
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, value);
    }
    resp
}

async fn push_config(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.push.config_json())
}

fn validate_push_endpoint(endpoint: &str, allow_insecure: bool) -> Result<(), String> {
    let endpoint = endpoint.trim();
    if endpoint.len() < 8 || endpoint.len() > 2048 {
        return Err("invalid endpoint length".to_string());
    }
    if endpoint
        .chars()
        .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("invalid endpoint characters".to_string());
    }
    let https = endpoint.starts_with("https://");
    let http = endpoint.starts_with("http://");
    if !https && !(allow_insecure && http) {
        return Err("endpoint must use https".to_string());
    }
    Ok(())
}

async fn push_subscribe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PushSubscribeRequest>,
) -> impl IntoResponse {
    let auth = match require_cookie_session(&state, &headers).await {
        Ok(a) => a,
        Err(err) => return err.into_response(),
    };
    let endpoint = req.endpoint.trim();
    if let Err(msg) = validate_push_endpoint(endpoint, state.cfg.push_allow_insecure) {
        return (StatusCode::BAD_REQUEST, msg).into_response();
    }
    let p256dh = req.keys.p256dh.trim();
    let auth_key = req.keys.auth.trim();
    let key_ok = |s: &str, min: usize, max: usize| {
        s.len() >= min && s.len() <= max && !s.chars().any(|c| c.is_whitespace() || c.is_control())
    };
    if !key_ok(p256dh, 20, 256) || !key_ok(auth_key, 8, 128) {
        return (StatusCode::BAD_REQUEST, "invalid subscription keys").into_response();
    }
    let session_id = auth.session_id.unwrap_or_default();
    let id = format!("push_{}", uuid::Uuid::new_v4().simple());
    if db::upsert_push_subscription(
        &state.db,
        &id,
        &session_id,
        endpoint,
        p256dh,
        auth_key,
        &Utc::now().to_rfc3339(),
    )
    .await
    .is_err()
    {
        return (StatusCode::INTERNAL_SERVER_ERROR, "push subscribe failed").into_response();
    }
    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn push_unsubscribe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PushUnsubscribeRequest>,
) -> impl IntoResponse {
    let auth = match require_cookie_session(&state, &headers).await {
        Ok(a) => a,
        Err(err) => return err.into_response(),
    };
    let endpoint = req.endpoint.trim();
    if endpoint.is_empty() || endpoint.len() > 2048 {
        return (StatusCode::BAD_REQUEST, "invalid endpoint").into_response();
    }
    let session_id = auth.session_id.unwrap_or_default();
    match db::unsubscribe_push_subscription(&state.db, &session_id, endpoint).await {
        Ok(deleted) => Json(serde_json::json!({ "ok": true, "deleted": deleted })).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "push unsubscribe failed").into_response(),
    }
}

#[derive(Deserialize)]
struct WsAuthQuery {
    token: Option<String>,
    host_token: Option<String>,
    host_id: Option<String>,
}

#[derive(Deserialize)]
struct SendInputBody {
    input_id: String,
    text: String,
    #[serde(default)]
    actor: Option<String>,
}

enum InputTarget {
    Unknown,
    Stale,
    Live(String),
}

fn classify_input_target(run: Option<&db::RunRow>, host_offline: bool) -> InputTarget {
    match run {
        None => InputTarget::Unknown,
        Some(row) if row.status == "stale" => InputTarget::Stale,
        Some(_row) if host_offline => InputTarget::Stale,
        Some(row) => InputTarget::Live(row.host_id.clone()),
    }
}

async fn is_host_offline(state: &AppState, host_id: &str) -> bool {
    {
        let hosts = state.hosts_tx.read().await;
        if hosts.is_online(host_id) {
            return false;
        }
    }
    let Ok(last_seen) = db::host_last_seen_at(&state.db, host_id).await else {
        return false;
    };
    let Some(last_seen) = last_seen else {
        return false;
    };
    let Ok(ts) = chrono::DateTime::parse_from_rfc3339(&last_seen) else {
        return false;
    };
    let age = (Utc::now() - ts.with_timezone(&Utc)).num_seconds().max(0) as u64;
    age >= state.cfg.host_offline_stale_secs
}

async fn http_send_input(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(run_id): axum::extract::Path<String>,
    Json(body): Json<SendInputBody>,
) -> impl IntoResponse {
    if let Err(err) = authenticate_request(&state, &headers).await {
        return err.into_response();
    }

    let run = db::get_run(&state.db, &run_id).await.ok().flatten();
    let host_offline = match &run {
        Some(row) => is_host_offline(&state, &row.host_id).await,
        None => false,
    };
    let target = classify_input_target(run.as_ref(), host_offline);
    let host_id = match target {
        InputTarget::Unknown => {
            return (
                StatusCode::GONE,
                Json(serde_json::json!({"reason": "unknown_run", "run_id": run_id})),
            )
                .into_response();
        }
        InputTarget::Stale => {
            if let Some(row) = &run {
                let _ = db::mark_stale_runs_for_host(&state.db, &row.host_id).await;
            }
            return (
                StatusCode::GONE,
                Json(
                    serde_json::json!({"reason": "stale_run", "run_id": run_id, "status": "stale"}),
                ),
            )
                .into_response();
        }
        InputTarget::Live(host_id) => host_id,
    };

    let routed = resolve_host_id_for_run(&state, &run_id).await;
    let host_id = routed.unwrap_or(host_id);

    let actor = body.actor.as_deref().unwrap_or("web");
    tracing::warn!(
        "http_send_input: input_id={}, text={:?}",
        body.input_id,
        body.text
    );
    let data = serde_json::json!({
        "input_id": body.input_id,
        "actor": actor,
        "text": body.text
    });
    let mut cmd = WsEnvelope::new("run.send_input", data);
    cmd.host_id = Some(host_id.clone());
    cmd.run_id = Some(run_id);

    let payload = match serde_json::to_string(&cmd) {
        Ok(p) => p,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "encode failed").into_response(),
    };

    let tx = {
        let hosts = state.hosts_tx.read().await;
        hosts.primary_tx(&host_id)
    };
    if let Some(tx) = tx {
        let _ = tx.send(Message::Text(payload)).await;
        return StatusCode::NO_CONTENT.into_response();
    }

    (StatusCode::BAD_GATEWAY, "host offline").into_response()
}

async fn resolve_host_id_for_run(state: &AppState, run_id: &str) -> Option<String> {
    let host_id = {
        let map = state.run_to_host.read().await;
        map.get(run_id).cloned()
    };
    if host_id.is_some() {
        return host_id;
    }

    let host_id = sqlx::query_scalar::<_, String>("SELECT host_id FROM runs WHERE id=?1")
        .bind(run_id)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten();
    if let Some(host_id) = host_id {
        let mut map = state.run_to_host.write().await;
        map.insert(run_id.to_string(), host_id.clone());
        return Some(host_id);
    }

    let fallback_host = {
        let hosts = state.hosts_tx.read().await;
        hosts.only_online_host()
    };
    if let Some(host_id) = fallback_host {
        tracing::warn!(%run_id, %host_id, "run host mapping missing; falling back to sole connected host");
        let mut map = state.run_to_host.write().await;
        map.insert(run_id.to_string(), host_id.clone());
        return Some(host_id);
    }

    None
}

async fn http_list_runs(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(err) = authenticate_request(&state, &headers).await {
        return err.into_response();
    }

    match db::list_runs(&state.db).await {
        Ok(rows) => Json(rows).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn http_list_sessions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    // MVP: sessions are backed by the runs table. Expose a stable semantic alias to align with
    // session-based clients (e.g. hapi/happy) while keeping existing /runs compatibility.
    http_list_runs(State(state), headers).await
}

#[derive(Deserialize)]
struct SessionsQuery {
    #[serde(default)]
    limit: Option<i64>,
}

async fn http_list_recent_sessions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<SessionsQuery>,
) -> impl IntoResponse {
    if let Err(err) = authenticate_request(&state, &headers).await {
        return err.into_response();
    }
    let limit = q.limit.unwrap_or(50);
    match db::list_recent_runs(&state.db, limit).await {
        Ok(rows) => Json(rows).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct ProjectsQuery {
    #[serde(default)]
    host_id: Option<String>,
    #[serde(default)]
    include_archived: Option<bool>,
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
}

async fn http_list_projects(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ProjectsQuery>,
) -> impl IntoResponse {
    if let Err(err) = authenticate_request(&state, &headers).await {
        return err.into_response();
    }
    let limit = q.limit.unwrap_or(200);
    match db::list_projects(
        &state.db,
        q.host_id.as_deref(),
        q.include_archived.unwrap_or(false),
        q.q.as_deref(),
        limit,
    )
    .await
    {
        Ok(rows) => Json(rows).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn http_get_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(session_id): axum::extract::Path<String>,
) -> impl IntoResponse {
    if let Err(err) = authenticate_request(&state, &headers).await {
        return err.into_response();
    }
    match db::get_run(&state.db, &session_id).await {
        Ok(Some(row)) => Json(row).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, "unknown session_id").into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

#[derive(Serialize)]
struct HostInfo {
    id: String,
    name: Option<String>,
    last_seen_at: Option<String>,
    online: bool,
    protocol_version: Option<u32>,
    capabilities: Vec<String>,
}

async fn http_list_hosts(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Err(err) = authenticate_request(&state, &headers).await {
        return err.into_response();
    }

    let online = {
        let hosts = state.hosts_tx.read().await;
        hosts.online_ids()
    };

    match db::list_hosts(&state.db).await {
        Ok(rows) => {
            let out = rows
                .into_iter()
                .map(|h| HostInfo {
                    online: online.contains(&h.id),
                    id: h.id,
                    name: h.name,
                    last_seen_at: h.last_seen_at,
                    protocol_version: h.protocol_version.map(|v| v as u32),
                    capabilities: h
                        .capabilities_json
                        .as_deref()
                        .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
                        .unwrap_or_default(),
                })
                .collect::<Vec<_>>();
            Json(out).into_response()
        }
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct LogsTailQuery {
    #[serde(default)]
    lines: Option<i64>,
    #[serde(default)]
    max_bytes: Option<i64>,
}

#[derive(Serialize)]
struct LogsTailResponse {
    path: String,
    text: String,
    truncated: bool,
}

async fn http_server_logs_tail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<LogsTailQuery>,
) -> impl IntoResponse {
    if let Err(err) = authenticate_request(&state, &headers).await {
        return err.into_response();
    }

    let Some(path) = state.server_log_path.clone() else {
        return (
            StatusCode::NOT_FOUND,
            "server log file is not enabled (set SERVER_LOG_PATH or run with DATABASE_URL under /data)",
        )
            .into_response();
    };

    let lines = q.lines.unwrap_or(200).clamp(1, 2000) as usize;
    let max_bytes = q.max_bytes.unwrap_or(200_000).clamp(1, 2_000_000) as usize;

    let read = tokio::task::spawn_blocking(move || tail_log_file(&path, lines, max_bytes)).await;
    let Ok(read) = read else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "failed to read log file").into_response();
    };
    match read {
        Ok(out) => Json(out).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct MessagesQuery {
    before_id: Option<i64>,
    after_seq: Option<i64>,
    limit: Option<i64>,
    include_output: Option<bool>,
}

#[derive(Serialize)]
struct ChatMessage {
    id: i64,
    seq: Option<i64>,
    ts: String,
    role: &'static str,
    kind: String,
    actor: Option<String>,
    request_id: Option<String>,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<JsonValue>,
}

fn truncate_text(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut out = String::with_capacity(std::cmp::min(s.len(), max_chars));
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push_str("…");
            break;
        }
        out.push(ch);
    }
    out
}

fn json_compact(v: &JsonValue) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "null".to_string())
}

async fn http_list_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(run_id): axum::extract::Path<String>,
    Query(q): Query<MessagesQuery>,
) -> impl IntoResponse {
    if let Err(err) = authenticate_request(&state, &headers).await {
        return err.into_response();
    }

    let limit = q.limit.unwrap_or(200);
    let include_output = q.include_output.unwrap_or(true);
    let rows = match db::list_message_events(
        &state.db,
        &run_id,
        include_output,
        q.before_id,
        q.after_seq,
        limit,
    )
    .await
    {
        Ok(r) => r,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    };

    let mut out = Vec::with_capacity(rows.len());
    for row in rows.into_iter().rev() {
        let parsed_data = row
            .data_json
            .as_deref()
            .and_then(|s| serde_json::from_str::<JsonValue>(s).ok());

        let (role, text, request_id, data) = match row.r#type.as_str() {
            "run.output" => ("assistant", row.text.unwrap_or_default(), None, None),
            "run.input" => (
                "user",
                row.text_redacted.or(row.text).unwrap_or_default(),
                row.input_id.clone(),
                None,
            ),
            "run.permission_requested" => {
                let parsed = parsed_data.clone().unwrap_or(JsonValue::Null);
                let prompt = parsed
                    .get("prompt")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let req = parsed
                    .get("request_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                ("system", prompt, req, parsed_data)
            }
            "tool.call" => {
                let parsed = parsed_data.clone().unwrap_or(JsonValue::Null);
                let tool = parsed
                    .get("tool")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                let req = parsed
                    .get("request_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let args = parsed.get("args").unwrap_or(&JsonValue::Null);
                let args = truncate_text(&json_compact(args), 2000);
                (
                    "system",
                    format!("tool.call {tool} {args}"),
                    req,
                    parsed_data,
                )
            }
            "tool.result" => {
                let parsed = parsed_data.clone().unwrap_or(JsonValue::Null);
                let tool = parsed
                    .get("tool")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                let req = parsed
                    .get("request_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let ok = parsed.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                let duration_ms = parsed
                    .get("duration_ms")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let mut text = format!("tool.result {tool} ok={ok} duration_ms={duration_ms}");
                if ok {
                    if let Some(result) = parsed.get("result") {
                        let res = truncate_text(&json_compact(result), 2000);
                        text.push(' ');
                        text.push_str(&res);
                    }
                } else {
                    let err = parsed
                        .get("error")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown error");
                    text.push(' ');
                    text.push_str(&truncate_text(err, 2000));
                }
                ("system", text, req, parsed_data)
            }
            "run.permission_decided" => {
                let parsed = parsed_data.clone().unwrap_or(JsonValue::Null);
                let req = parsed
                    .get("request_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let decision = parsed
                    .get("decision")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                let text = format!(
                    "permission.decided decision={decision} request_id={}",
                    req.clone().unwrap_or_else(|| "unknown".to_string())
                );
                ("system", text, req, parsed_data)
            }
            "run.started" => ("system", "run started".to_string(), None, parsed_data),
            "run.exited" => ("system", "run exited".to_string(), None, parsed_data),
            _ => continue,
        };

        out.push(ChatMessage {
            id: row.id,
            seq: row.seq,
            ts: row.ts,
            role,
            kind: row.r#type,
            actor: row.actor,
            request_id,
            text,
            data,
        });
    }

    Json(out).into_response()
}

async fn http_list_session_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(session_id): axum::extract::Path<String>,
    Query(q): Query<MessagesQuery>,
) -> impl IntoResponse {
    http_list_messages(
        State(state),
        headers,
        axum::extract::Path(session_id),
        Query(q),
    )
    .await
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let v = headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let v = v.strip_prefix("Bearer ")?;
    Some(v.to_string())
}
#[derive(Debug, Clone)]
struct AppAuth {
    subject: String,
    expires_at: chrono::DateTime<Utc>,
    session_id: Option<String>,
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    for v in headers.get_all(header::COOKIE) {
        let Ok(s) = v.to_str() else {
            continue;
        };
        for part in s.split(';') {
            let Some((k, val)) = part.trim().split_once('=') else {
                continue;
            };
            if k.trim() == name {
                let val = val.trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

fn is_https_request(headers: &HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(|v| {
            v.split(',')
                .next()
                .unwrap_or("")
                .trim()
                .eq_ignore_ascii_case("https")
        })
        .unwrap_or(false)
}

fn build_session_cookie(token: &str, secure: bool, max_age_secs: u64) -> String {
    let mut cookie =
        format!("relay_session={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}");
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

fn clear_session_cookie(secure: bool) -> String {
    let mut cookie = "relay_session=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0".to_string();
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

async fn authenticate_request(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AppAuth, (StatusCode, String)> {
    if let Some(token) = bearer_token(headers) {
        let claims = validate_jwt(state, &token)
            .map_err(|_| (StatusCode::UNAUTHORIZED, "invalid token".to_string()))?;
        let expires_at =
            chrono::DateTime::from_timestamp(claims.exp as i64, 0).unwrap_or_else(Utc::now);
        return Ok(AppAuth {
            subject: claims.sub,
            expires_at,
            session_id: None,
        });
    }
    if let Some(token) = cookie_value(headers, "relay_session") {
        let now = Utc::now();
        let hash = sha256_hex(&token);
        if let Ok(Some(session)) =
            db::find_valid_app_session_by_token_hash(&state.db, &hash, &now.to_rfc3339()).await
        {
            let expires_at = chrono::DateTime::parse_from_rfc3339(&session.expires_at)
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or(now);
            return Ok(AppAuth {
                subject: state.cfg.admin_username.clone(),
                expires_at,
                session_id: Some(session.id),
            });
        }
    }
    Err((
        StatusCode::UNAUTHORIZED,
        "missing/invalid credentials".to_string(),
    ))
}

async fn require_cookie_session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AppAuth, (StatusCode, String)> {
    let auth = authenticate_request(state, headers).await?;
    if auth.session_id.is_none() {
        return Err((
            StatusCode::UNAUTHORIZED,
            "session cookie required".to_string(),
        ));
    }
    Ok(auth)
}

fn sha256_hex(input: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn redact_json_strings(redactor: &Redactor, v: &serde_json::Value) -> serde_json::Value {
    match v {
        serde_json::Value::String(s) => serde_json::Value::String(redactor.redact(s).text_redacted),
        serde_json::Value::Array(arr) => serde_json::Value::Array(
            arr.iter()
                .map(|x| redact_json_strings(redactor, x))
                .collect(),
        ),
        serde_json::Value::Object(map) => {
            let mut out = serde_json::Map::with_capacity(map.len());
            for (k, val) in map.iter() {
                out.insert(k.clone(), redact_json_strings(redactor, val));
            }
            serde_json::Value::Object(out)
        }
        _ => v.clone(),
    }
}

async fn tofu_register_or_verify_host(
    db: &db::Db,
    host_id: &str,
    host_token: &str,
) -> anyhow::Result<bool> {
    tofu_register_or_verify_host_at(db, host_id, host_token, Utc::now()).await
}

async fn tofu_register_or_verify_host_at(
    db: &db::Db,
    host_id: &str,
    host_token: &str,
    now: chrono::DateTime<Utc>,
) -> anyhow::Result<bool> {
    let host_id = host_id.trim();
    let host_token = host_token.trim();
    anyhow::ensure!(!host_id.is_empty(), "empty host_id");
    anyhow::ensure!(!host_token.is_empty(), "empty host_token");

    let token_hash = sha256_hex(host_token);
    let now_rfc = now.to_rfc3339();

    // TOFU: first connection "claims" host_id by inserting token_hash.
    // Subsequent connections must match the current hash, or the previous
    // hash while inside the rotation grace window (now < grace_until).
    let inserted = sqlx::query(
        r#"
INSERT INTO hosts (id, token_hash, last_seen_at) VALUES (?1, ?2, ?3)
ON CONFLICT(id) DO NOTHING
"#,
    )
    .bind(host_id)
    .bind(&token_hash)
    .bind(&now_rfc)
    .execute(db)
    .await?
    .rows_affected()
        == 1;

    let Some(auth) = db::get_host_auth(db, host_id).await? else {
        anyhow::bail!("missing host record after TOFU insert");
    };

    let mut previous_valid_hash: Option<String> = None;
    match (auth.token_hash_prev.as_deref(), auth.grace_until.as_deref()) {
        (Some(prev), Some(until)) => {
            let deadline = chrono::DateTime::parse_from_rfc3339(until)
                .ok()
                .map(|dt| dt.with_timezone(&Utc));
            match deadline {
                Some(deadline) if now < deadline => {
                    previous_valid_hash = Some(prev.to_string());
                }
                _ => {
                    // Expired (or malformed) grace slot: clear both columns so
                    // the pair stays all-present-or-absent.
                    db::clear_host_grace(db, host_id).await?;
                }
            }
        }
        (None, None) => {}
        _ => {
            // Defensive cleanup if an old DB row violates the pair invariant.
            db::clear_host_grace(db, host_id).await?;
            anyhow::bail!("host token grace state invalid");
        }
    }

    if auth.token_hash == token_hash {
        return Ok(inserted);
    }
    if previous_valid_hash.as_deref() == Some(token_hash.as_str()) {
        return Ok(false);
    }
    anyhow::bail!("host_token mismatch");
}

async fn ws_app(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(q): Query<WsAuthQuery>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    if !state.pre_auth.check_and_record(addr.ip(), Instant::now()) {
        state.metrics.inc_pre_auth_rate_limited();
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "too many connection attempts",
        )
            .into_response();
    }
    let mut token_exp: Option<usize> = None;
    if let Some(token) = q.token.as_deref() {
        token_exp = validate_jwt(&state, token).ok().map(|claims| claims.exp);
    } else if let Some(token) = bearer_token(&headers) {
        token_exp = validate_jwt(&state, &token).ok().map(|claims| claims.exp);
    } else if let Some(token) = cookie_value(&headers, "relay_session") {
        let now = Utc::now();
        if let Ok(Some(session)) = db::find_valid_app_session_by_token_hash(
            &state.db,
            &sha256_hex(&token),
            &now.to_rfc3339(),
        )
        .await
        {
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&session.expires_at) {
                token_exp = Some(dt.timestamp().max(0) as usize);
            }
        }
    }
    let Some(exp) = token_exp else {
        return (StatusCode::UNAUTHORIZED, "missing/invalid token").into_response();
    };

    let limits = state.limits;
    ws.max_message_size(limits.max_frame_bytes)
        .max_frame_size(limits.max_frame_bytes)
        .on_upgrade(move |socket| handle_app_socket(state, socket, exp))
}
async fn ws_host(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(q): Query<WsAuthQuery>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    if !state.pre_auth.check_and_record(addr.ip(), Instant::now()) {
        state.metrics.inc_pre_auth_rate_limited();
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "too many connection attempts",
        )
            .into_response();
    }
    let (Some(raw_host_id), Some(host_token)) = (q.host_id.clone(), q.host_token.clone()) else {
        return (
            StatusCode::UNAUTHORIZED,
            "missing host_id/host_token query params",
        )
            .into_response();
    };
    let host_id = raw_host_id.trim().to_string();
    if !is_valid_identifier(&host_id) {
        // Never write the raw invalid value to DB or logs.
        state.metrics.inc_invalid_identifier_frame();
        return (StatusCode::UNAUTHORIZED, "invalid host_id/host_token").into_response();
    }

    let inserted = match tofu_register_or_verify_host(&state.db, &host_id, &host_token).await {
        Ok(inserted) => inserted,
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("mismatch") || msg.contains("grace") {
                tracing::warn!(%host_id, "host auth failed: token rejected");
                return (StatusCode::UNAUTHORIZED, "invalid host_id/host_token").into_response();
            }
            tracing::error!(%host_id, error=?e, "host auth failed");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "host auth failed".to_string(),
            )
                .into_response();
        }
    };

    if inserted {
        tracing::info!(%host_id, "host registered (TOFU)");
    } else {
        tracing::info!(%host_id, "host authenticated");
    }

    let limits = state.limits;
    ws.max_message_size(limits.max_frame_bytes)
        .max_frame_size(limits.max_frame_bytes)
        .on_upgrade(move |socket| handle_host_socket(state, socket, host_id))
}

fn validate_jwt(state: &AppState, token: &str) -> anyhow::Result<Claims> {
    let claims =
        jsonwebtoken::decode::<Claims>(token, &state.jwt_decoding, &Validation::default())?.claims;
    Ok(claims)
}

fn output_visible(subscribed_runs: &HashMap<String, bool>, env: &WsEnvelope) -> bool {
    let Some(run_id) = env.run_id.as_deref() else {
        return false;
    };
    let Some(include_output) = subscribed_runs.get(run_id) else {
        return false;
    };
    *include_output
}

#[derive(Debug, Clone, Deserialize)]
struct HostProjectDescriptor {
    root_path: String,
    name: String,
    kind: String,
    #[serde(default)]
    git_remote: Option<String>,
    #[serde(default)]
    default_branch: Option<String>,
}

impl HostProjectDescriptor {
    fn normalized(mut self) -> anyhow::Result<Self> {
        self.root_path = self.root_path.trim().to_string();
        self.name = self.name.trim().to_string();
        self.kind = self.kind.trim().to_string();
        self.git_remote = self
            .git_remote
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self.default_branch = self
            .default_branch
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if self.root_path.is_empty() {
            anyhow::bail!("missing root_path");
        }
        if self.name.is_empty() {
            anyhow::bail!("missing project name");
        }
        if self.kind != "git" && self.kind != "folder" {
            anyhow::bail!("invalid project kind: {}", self.kind);
        }
        Ok(self)
    }
}

fn check_host_rpc_target(host_id: Option<&str>, connected: bool) -> Result<String, String> {
    let Some(host_id) = host_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return Err("missing host_id".to_string());
    };
    if !connected {
        return Err(format!("host not connected: {host_id}"));
    }
    Ok(host_id.to_string())
}

async fn prepare_run_start_data(
    db: &db::Db,
    host_id: &str,
    data: &mut JsonValue,
) -> anyhow::Result<()> {
    let request_id = data
        .get("request_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    if request_id.is_empty() {
        anyhow::bail!("missing request_id");
    }
    let project_id = data
        .get("project_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let Some(project_id) = project_id else {
        return Ok(());
    };
    let project = db::get_project(db, &project_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("unknown project_id: {project_id}"))?;
    if project.host_id != host_id {
        anyhow::bail!("project {project_id} belongs to host {}", project.host_id);
    }
    if project.archived_at.is_some() {
        anyhow::bail!("project {project_id} is archived");
    }
    let cwd_in = data
        .get("cwd")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let cwd = match cwd_in {
        None => project.root_path.clone(),
        Some(raw) => {
            let cwd_path = std::path::Path::new(raw);
            if !cwd_path.is_absolute() {
                anyhow::bail!("cwd must be an absolute path when project_id is set");
            }
            if !cwd_path.starts_with(std::path::Path::new(&project.root_path)) {
                anyhow::bail!("cwd is outside project root_path");
            }
            raw.to_string()
        }
    };
    let Some(obj) = data.as_object_mut() else {
        anyhow::bail!("invalid rpc data");
    };
    obj.insert("cwd".to_string(), JsonValue::String(cwd));
    obj.insert("project_id".to_string(), JsonValue::String(project.id));
    Ok(())
}

async fn resolve_run_project_id(
    state: &AppState,
    host_id: &str,
    data: &JsonValue,
    ts: chrono::DateTime<Utc>,
) -> anyhow::Result<String> {
    if let Some(project_id) = data
        .get("project_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let project = db::get_project(&state.db, project_id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("unknown project_id: {project_id}"))?;
        if project.host_id != host_id {
            anyhow::bail!("project {project_id} belongs to host {}", project.host_id);
        }
        return Ok(project.id);
    }
    if let Some(raw_project) = data.get("project") {
        let descriptor = serde_json::from_value::<HostProjectDescriptor>(raw_project.clone())
            .map_err(|e| anyhow::anyhow!("invalid project descriptor: {e}"))?
            .normalized()?;
        let project = db::upsert_project_from_resolved(
            &state.db,
            host_id,
            &descriptor.root_path,
            &descriptor.name,
            &descriptor.kind,
            descriptor.git_remote.as_deref(),
            descriptor.default_branch.as_deref(),
            ts,
        )
        .await?;
        return Ok(project.id);
    }
    anyhow::bail!("run.started missing project binding (project_id or project descriptor)")
}

async fn attach_project_to_ensure_response(
    state: &AppState,
    host_id: &str,
    env: &mut WsEnvelope,
) -> anyhow::Result<()> {
    if env.r#type != "rpc.response" {
        return Ok(());
    }
    let Some(obj) = env.data.as_object() else {
        return Ok(());
    };
    if obj.get("rpc_type").and_then(|v| v.as_str()) != Some("rpc.projects.ensure") {
        return Ok(());
    }
    if obj.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return Ok(());
    }
    let request_id = obj.get("request_id").cloned().unwrap_or(JsonValue::Null);
    let result = obj.get("result").cloned().unwrap_or(JsonValue::Null);
    let descriptor = serde_json::from_value::<HostProjectDescriptor>(result)
        .map_err(|e| anyhow::anyhow!("invalid project ensure result: {e}"))?
        .normalized()?;
    let project = db::upsert_project_from_resolved(
        &state.db,
        host_id,
        &descriptor.root_path,
        &descriptor.name,
        &descriptor.kind,
        descriptor.git_remote.as_deref(),
        descriptor.default_branch.as_deref(),
        env.ts,
    )
    .await?;
    let project_json = serde_json::to_value(&project)?;
    let project_id = project.id.clone();
    env.data = serde_json::json!({
        "request_id": request_id,
        "ok": true,
        "rpc_type": "rpc.projects.ensure",
        "result": {
            "root_path": project.root_path,
            "name": project.name,
            "kind": project.kind,
            "git_remote": project.git_remote,
            "default_branch": project.default_branch,
            "project_id": project_id,
            "project": project_json,
        }
    });
    Ok(())
}

async fn handle_server_project_rpc(state: &AppState, env: &WsEnvelope) -> WsEnvelope {
    let rpc_type = env.r#type.clone();
    let request_id = env
        .data
        .get("request_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let outcome: anyhow::Result<JsonValue> = async {
        if request_id.is_empty() {
            anyhow::bail!("missing request_id");
        }
        let project_id = env
            .data
            .get("project_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow::anyhow!("missing project_id"))?;
        if rpc_type == "rpc.projects.rename" {
            let name = env.data.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let Some(project) = db::rename_project(&state.db, project_id, name).await? else {
                anyhow::bail!("unknown project_id: {project_id}");
            };
            Ok(serde_json::json!({ "project": project }))
        } else {
            let archived = env
                .data
                .get("archived")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let Some(project) =
                db::archive_project(&state.db, project_id, archived, Utc::now()).await?
            else {
                anyhow::bail!("unknown project_id: {project_id}");
            };
            Ok(serde_json::json!({ "project": project }))
        }
    }
    .await;
    match outcome {
        Ok(result) => WsEnvelope::new(
            "rpc.response",
            serde_json::json!({
                "request_id": request_id,
                "ok": true,
                "rpc_type": rpc_type,
                "result": result,
            }),
        ),
        Err(err) => WsEnvelope::new(
            "rpc.response",
            serde_json::json!({
                "request_id": request_id,
                "ok": false,
                "rpc_type": rpc_type,
                "error": format!("{err:#}"),
            }),
        ),
    }
}

fn direct_rpc_error(request_id: &str, rpc_type: &str, error: &str) -> WsEnvelope {
    WsEnvelope::new(
        "rpc.response",
        serde_json::json!({
            "request_id": request_id,
            "ok": false,
            "rpc_type": rpc_type,
            "error": error,
        }),
    )
}

enum HostHelloReadError {
    Protocol,
    InvalidIdentifier,
}

async fn read_host_hello(
    receiver: &mut futures_util::stream::SplitStream<WebSocket>,
) -> Result<HostHello, HostHelloReadError> {
    loop {
        let Some(next) = receiver.next().await else {
            return Err(HostHelloReadError::Protocol);
        };
        let Ok(msg) = next else {
            return Err(HostHelloReadError::Protocol);
        };
        match msg {
            Message::Text(text) => {
                let Ok(env) = serde_json::from_str::<WsEnvelope>(&text) else {
                    return Err(HostHelloReadError::Protocol);
                };
                if validate_envelope_identifiers(&env).is_err() {
                    return Err(HostHelloReadError::InvalidIdentifier);
                }
                if env.r#type != "host.hello" {
                    return Err(HostHelloReadError::Protocol);
                }
                let Ok(hello) = serde_json::from_value::<HostHello>(env.data) else {
                    return Err(HostHelloReadError::Protocol);
                };
                if hello.validate().is_err() {
                    return Err(HostHelloReadError::Protocol);
                }
                return Ok(hello);
            }
            Message::Binary(_) => return Err(HostHelloReadError::Protocol),
            Message::Ping(_) | Message::Pong(_) => continue,
            Message::Close(_) => return Err(HostHelloReadError::Protocol),
        }
    }
}

async fn handle_rotate_host_token(state: &AppState, env: &WsEnvelope) -> WsEnvelope {
    let rpc_type = env.r#type.clone();
    let request_id = env
        .data
        .get("request_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let outcome: anyhow::Result<JsonValue> = async {
        if request_id.is_empty() {
            anyhow::bail!("missing request_id");
        }
        let host_id = env
            .data
            .get("host_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow::anyhow!("missing host_id"))?;
        if !is_valid_identifier(host_id) {
            anyhow::bail!("invalid host_id");
        }
        let new_token = env
            .data
            .get("new_token")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .ok_or_else(|| anyhow::anyhow!("missing new_token"))?;
        if new_token.is_empty() {
            anyhow::bail!("new_token must not be empty");
        }
        if new_token.len() > 512 {
            anyhow::bail!("new_token is too long");
        }
        let new_hash = sha256_hex(new_token);
        let now = Utc::now();
        let grace_until = (now + RELAY_LIMITS.token_grace()).to_rfc3339();
        let Some(()) = db::rotate_host_token(&state.db, host_id, &new_hash, &grace_until).await?
        else {
            anyhow::bail!("unknown host_id");
        };
        Ok(serde_json::json!({
            "host_id": host_id,
            "rotated_at": now.to_rfc3339(),
            "grace_until": grace_until,
        }))
    }
    .await;
    match outcome {
        Ok(result) => WsEnvelope::new(
            "rpc.response",
            serde_json::json!({
                "request_id": request_id,
                "ok": true,
                "rpc_type": rpc_type,
                "result": result,
            }),
        ),
        Err(err) => WsEnvelope::new(
            "rpc.response",
            serde_json::json!({
                "request_id": request_id,
                "ok": false,
                "rpc_type": rpc_type,
                "error": format!("{err:#}"),
            }),
        ),
    }
}

async fn broadcast_host_offline(state: &AppState, host_id: &str) {
    let run_ids = match db::list_active_run_ids_for_host(&state.db, host_id).await {
        Ok(ids) => ids,
        Err(err) => {
            tracing::warn!(host_id = %host_id, error = %format!("{err:#}"), "list active runs for host offline failed");
            return;
        }
    };
    for run_id in run_ids {
        let mut env = WsEnvelope::new(
            "run.host_offline",
            serde_json::json!({
                "host_id": host_id,
                "reason": "host_disconnected",
                "close_code": relay_protocol::close_codes::WS_CLOSE_HOST_OFFLINE,
                "host_close_reason": HostCloseReason::HostOffline.as_str(),
            }),
        );
        env.host_id = Some(host_id.to_string());
        env.run_id = Some(run_id);
        if state.app_tx.send(env).is_ok() {
            state.metrics.inc_host_offline_event();
        }
    }
}

async fn handle_app_socket(state: AppState, socket: WebSocket, token_exp: usize) {
    let limits = state.limits;
    let (ws_sender, mut ws_receiver) = socket.split();
    let (out_tx, out_rx) = mpsc::channel::<Message>(limits.max_app_send_queue.max(1));
    let (mut close, close_rx) = transport::CloseSignal::new();
    let mut writer = tokio::spawn(transport::run_ws_writer(ws_sender, out_rx, close_rx));
    // Immediate Ping gives browsers/tungstenite clients an automatic Pong that
    // satisfies the first-frame deadline for /ws/app.
    let _ = out_tx.try_send(Message::Ping(Vec::new()));

    let mut rx = state.app_tx.subscribe();
    let mut subscribed_runs: HashMap<String, bool> = HashMap::new();
    // Phase B: per-connection leading-edge output coalescer. Raw chunks are
    // still persisted per-chunk in handle_host_socket before fan-out, so this
    // only shapes what each PWA client receives.
    let mut coalescer = coalescer::OutputCoalescer::from_env();
    let coalesce_delay = coalescer.delay();
    let mut flush_tick = tokio::time::interval(coalesce_delay);
    flush_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut ping_tick = interval_at(
        tokio::time::Instant::now() + limits.ping_interval(),
        limits.ping_interval(),
    );
    ping_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let idle = sleep(limits.idle_timeout());
    tokio::pin!(idle);
    let first_frame = sleep(limits.first_frame_deadline());
    tokio::pin!(first_frame);
    let now_ts = Utc::now().timestamp().max(0) as u64;
    let auth_deadline = sleep(StdDuration::from_secs(
        (token_exp as u64).saturating_sub(now_ts),
    ));
    tokio::pin!(auth_deadline);
    let mut first_frame_received = false;

    macro_rules! try_send_msg {
        ($msg:expr) => {{
            match out_tx.try_send($msg) {
                Ok(()) => true,
                Err(mpsc::error::TrySendError::Full(_)) => {
                    state.metrics.inc_slow_client();
                    close.send_reason(HostCloseReason::SlowClient);
                    false
                }
                Err(mpsc::error::TrySendError::Closed(_)) => false,
            }
        }};
    }

    'main: loop {
        tokio::select! {
            biased;
            _ = &mut auth_deadline => {
                close.send_reason(HostCloseReason::AuthExpired);
                break 'main;
            }
            _ = &mut first_frame, if !first_frame_received => {
                state.metrics.inc_first_frame_timeout();
                close.send_reason(HostCloseReason::FirstFrameTimeout);
                break 'main;
            }
            _ = &mut idle => {
                state.metrics.inc_idle_timeout();
                close.send_reason(HostCloseReason::IdleTimeout);
                break 'main;
            }
            _ = ping_tick.tick() => {
                if !try_send_msg!(Message::Ping(Vec::new())) {
                    break 'main;
                }
            }
            _ = flush_tick.tick() => {
                for mut env in coalescer.collect_due(Instant::now()) {
                    if output_visible(&subscribed_runs, &env) {
                        let _ = bound_envelope_payload(&mut env.data, &env.r#type);
                        let Ok(text) = serde_json::to_string(&env) else { continue; };
                        if !try_send_msg!(Message::Text(text)) {
                            break 'main;
                        }
                    }
                }
            }
            msg = rx.recv() => {
                match msg {
                    Ok(env) => {
                        if coalescer::OutputCoalescer::should_coalesce(&env) {
                            match coalescer.push(env, Instant::now()) {
                                coalescer::PushOutcome::EmitNow { mut envelope } => {
                                    if output_visible(&subscribed_runs, &envelope) {
                                        let _ = bound_envelope_payload(&mut envelope.data, &envelope.r#type);
                                        let Ok(text) = serde_json::to_string(&envelope) else { continue; };
                                        if !try_send_msg!(Message::Text(text)) {
                                            break 'main;
                                        }
                                    }
                                }
                                coalescer::PushOutcome::Buffered => {}
                            }
                            continue;
                        }
                        if env.r#type == "run.output" {
                            let Some(run_id) = env.run_id.as_deref() else { continue; };
                            let Some(include_output) = subscribed_runs.get(run_id) else { continue; };
                            if !*include_output {
                                continue;
                            }
                        } else if !subscribed_runs.is_empty() {
                            let is_high_volume = env.r#type == "tool.call" || env.r#type == "tool.result";
                            if is_high_volume {
                                let Some(run_id) = env.run_id.as_deref() else { continue; };
                                let Some(_) = subscribed_runs.get(run_id) else { continue; };
                            }
                        }
                        let Ok(text) = serde_json::to_string(&env) else { continue; };
                        if !try_send_msg!(Message::Text(text)) {
                            break 'main;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break 'main,
                }
            }
            incoming = ws_receiver.next() => {
                let Some(Ok(incoming)) = incoming else { break 'main; };
                first_frame_received = true;
                idle.as_mut().reset(tokio::time::Instant::now() + limits.idle_timeout());
                match incoming {
                    Message::Text(text) => {
                        if text.len() > limits.max_frame_bytes {
                            state.metrics.inc_frame_too_large();
                            close.send_command(transport::CloseCommand {
                                code: relay_protocol::close_codes::WS_CLOSE_MESSAGE_TOO_BIG,
                                reason: HostCloseReason::FrameTooLarge.as_str(),
                            });
                            break 'main;
                        }
                        let Ok(env) = serde_json::from_str::<WsEnvelope>(&text) else { continue; };
                        if validate_envelope_identifiers(&env).is_err() {
                            state.metrics.inc_invalid_identifier_frame();
                            continue;
                        }
                        let is_rpc = env.r#type.starts_with("rpc.");
                        if env.r#type != "run.send_input"
                            && env.r#type != "run.send_stdin"
                            && env.r#type != "run.stop"
                            && env.r#type != "run.resize"
                            && env.r#type != "run.permission.approve"
                            && env.r#type != "run.permission.deny"
                            && env.r#type != "run.subscribe"
                            && env.r#type != "run.unsubscribe"
                            && !is_rpc
                        {
                            continue;
                        }
                        if env.r#type == "run.subscribe" {
                            let run_id = env
                                .run_id
                                .clone()
                                .or_else(|| env.data.get("run_id").and_then(|v| v.as_str()).map(str::to_string));
                            if let Some(run_id) = run_id {
                                let replace = env.data.get("replace").and_then(|v| v.as_bool()).unwrap_or(false);
                                let include_output = env.data.get("include_output").and_then(|v| v.as_bool()).unwrap_or(true);
                                if replace {
                                    subscribed_runs.clear();
                                }
                                subscribed_runs.insert(run_id, include_output);
                            }
                            continue;
                        }
                        if env.r#type == "run.unsubscribe" {
                            let run_id = env
                                .run_id
                                .clone()
                                .or_else(|| env.data.get("run_id").and_then(|v| v.as_str()).map(str::to_string));
                            if let Some(run_id) = run_id {
                                subscribed_runs.remove(&run_id);
                            } else {
                                subscribed_runs.clear();
                            }
                            continue;
                        }
                        if env.r#type == "rpc.projects.rename" || env.r#type == "rpc.projects.archive" {
                            let resp = handle_server_project_rpc(&state, &env).await;
                            if let Ok(text) = serde_json::to_string(&resp) {
                                if !try_send_msg!(Message::Text(text)) {
                                    break 'main;
                                }
                            }
                            continue;
                        }
                        if env.r#type == "rpc.host.rotate_token" {
                            let resp = handle_rotate_host_token(&state, &env).await;
                            if let Ok(text) = serde_json::to_string(&resp) {
                                if !try_send_msg!(Message::Text(text)) {
                                    break 'main;
                                }
                            }
                            continue;
                        }

                        let is_host_level = matches!(
                            env.r#type.as_str(),
                            "rpc.run.start"
                                | "rpc.projects.ensure"
                                | "rpc.host.info"
                                | "rpc.host.doctor"
                                | "rpc.host.capabilities"
                                | "rpc.host.logs.tail"
                                | "rpc.host.set_default_model"
                        );
                        let (host_id, run_id, routed_data) = if is_host_level {
                            let request_id = env
                                .data
                                .get("request_id")
                                .and_then(|v| v.as_str())
                                .map(str::trim)
                                .unwrap_or("")
                                .to_string();
                            let raw_host_id = env.data.get("host_id").and_then(|v| v.as_str());
                            let connected = match raw_host_id.map(str::trim).filter(|s| !s.is_empty()) {
                                Some(h) => state.hosts_tx.read().await.is_online(h),
                                None => false,
                            };
                            let host_id = match check_host_rpc_target(raw_host_id, connected) {
                                Ok(h) => h,
                                Err(err) => {
                                    let resp = direct_rpc_error(&request_id, &env.r#type, &err);
                                    if let Ok(text) = serde_json::to_string(&resp) {
                                        if !try_send_msg!(Message::Text(text)) {
                                            break 'main;
                                        }
                                    }
                                    continue;
                                }
                            };
                            let mut data = env.data.clone();
                            if env.r#type == "rpc.run.start" {
                                if let Err(err) = prepare_run_start_data(&state.db, &host_id, &mut data).await {
                                    let resp = direct_rpc_error(&request_id, &env.r#type, &format!("{err:#}"));
                                    if let Ok(text) = serde_json::to_string(&resp) {
                                        if !try_send_msg!(Message::Text(text)) {
                                            break 'main;
                                        }
                                    }
                                    continue;
                                }
                            }
                            (host_id, None, data)
                        } else {
                            let Some(run_id) = env.run_id.clone() else { continue; };
                            let host_id = resolve_host_id_for_run(&state, &run_id).await;
                            let Some(host_id) = host_id else { continue; };
                            (host_id, Some(run_id), env.data.clone())
                        };

                        let mut cmd = WsEnvelope::new(env.r#type.clone(), routed_data);
                        cmd.host_id = Some(host_id.clone());
                        cmd.run_id = run_id;

                        // Persist permission decisions for replay (SRV-020).
                        if cmd.r#type == "run.permission.approve" || cmd.r#type == "run.permission.deny" {
                            if let Some(run_id) = cmd.run_id.as_deref() {
                                let mut data = cmd.data.clone();
                                if data.get("decision").is_none() {
                                    let decision = if cmd.r#type == "run.permission.approve" {
                                        "approve"
                                    } else {
                                        "deny"
                                    };
                                    if let JsonValue::Object(map) = &mut data {
                                        map.insert(
                                            "decision".to_string(),
                                            JsonValue::String(decision.to_string()),
                                        );
                                    }
                                }
                                if let JsonValue::Object(map) = &mut data {
                                    if let Some(ans) = map.get("answers").cloned() {
                                        map.insert(
                                            "answers".to_string(),
                                            redact_json_strings(&state.redactor, &ans),
                                        );
                                    }
                                }
                                let actor = data
                                    .get("actor")
                                    .and_then(|v| v.as_str())
                                    .map(str::to_string);
                                let _ = bound_envelope_payload(&mut data, "run.permission_decided");
                                let data_json = serde_json::to_string(&data).ok();
                                let _ = db::insert_event(
                                    &state.db,
                                    run_id,
                                    None,
                                    cmd.ts,
                                    "run.permission_decided",
                                    None,
                                    actor.as_deref(),
                                    None,
                                    None,
                                    None,
                                    None,
                                    data_json.as_deref(),
                                )
                                .await;
                            }
                        }

                        let payload = match serde_json::to_string(&cmd) {
                            Ok(p) => p,
                            Err(_) => continue,
                        };
                        let tx = {
                            let hosts = state.hosts_tx.read().await;
                            hosts.primary_tx(&host_id)
                        };
                        if let Some(tx) = tx {
                            let _ = tx.send(Message::Text(payload)).await;
                        }
                    }
                    Message::Binary(_) => {}
                    Message::Ping(p) => {
                        if !try_send_msg!(Message::Pong(p)) {
                            break 'main;
                        }
                    }
                    Message::Pong(_) => {}
                    Message::Close(_) => break 'main,
                }
            }
        }
    }

    drop(out_tx);
    drop(close);
    if timeout(StdDuration::from_secs(1), &mut writer)
        .await
        .is_err()
    {
        writer.abort();
    }
}

async fn handle_host_socket(state: AppState, socket: WebSocket, host_id: String) {
    let limits = state.limits;
    let (mut ws_sender, mut ws_receiver) = socket.split();

    // P2 first-frame handshake: host.hello MUST arrive within the deadline and
    // before any spool replay, heartbeat, or event. Invalid hosts are never
    // registered or written to the host registry.
    let hello = match timeout(
        limits.first_frame_deadline(),
        read_host_hello(&mut ws_receiver),
    )
    .await
    {
        Err(_) => {
            state.metrics.inc_first_frame_timeout();
            transport::send_close_direct(&mut ws_sender, HostCloseReason::FirstFrameTimeout).await;
            return;
        }
        Ok(Err(HostHelloReadError::InvalidIdentifier)) => {
            state.metrics.inc_invalid_identifier_frame();
            transport::send_close_direct(&mut ws_sender, HostCloseReason::InvalidIdentifier).await;
            return;
        }
        Ok(Err(HostHelloReadError::Protocol)) => {
            transport::send_close_direct(&mut ws_sender, HostCloseReason::ProtocolError).await;
            return;
        }
        Ok(Ok(hello)) => hello,
    };
    let caps_json = match serde_json::to_string(&hello.capabilities) {
        Ok(s) => s,
        Err(_) => return,
    };

    let (out_tx, out_rx) = mpsc::channel::<Message>(limits.max_app_send_queue.max(1));
    let (mut close, close_rx) = transport::CloseSignal::new();
    let mut writer = tokio::spawn(transport::run_ws_writer(ws_sender, out_rx, close_rx));

    let conn_id = {
        let mut hosts = state.hosts_tx.write().await;
        match hosts.register(&host_id, out_tx.clone(), limits.max_connections_per_host) {
            Ok(id) => id,
            Err(_) => {
                state.metrics.inc_host_connection_limit();
                close.send_reason(HostCloseReason::ConnectionLimit);
                drop(out_tx);
                drop(close);
                if timeout(StdDuration::from_secs(1), &mut writer)
                    .await
                    .is_err()
                {
                    writer.abort();
                }
                return;
            }
        }
    };

    if let Err(err) = db::store_host_hello(
        &state.db,
        &host_id,
        hello.protocol_version as i64,
        &caps_json,
        &Utc::now().to_rfc3339(),
    )
    .await
    {
        tracing::error!(%host_id, error = %format!("{err:#}"), "host hello persist failed");
    }

    let _ = sqlx::query("UPDATE hosts SET last_seen_at=?2 WHERE id=?1")
        .bind(&host_id)
        .bind(Utc::now().to_rfc3339())
        .execute(&state.db)
        .await;
    let _ = db::unstale_runs_for_host(&state.db, &host_id).await;

    let seen_update_interval = StdDuration::from_secs(5);
    let run_touch_interval = StdDuration::from_secs(1);
    let mut last_seen_written_at = Instant::now();
    let mut last_active_written_by_run: HashMap<String, Instant> = HashMap::new();

    let mut ping_tick = interval_at(
        tokio::time::Instant::now() + limits.ping_interval(),
        limits.ping_interval(),
    );
    ping_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let idle = sleep(limits.idle_timeout());
    tokio::pin!(idle);

    macro_rules! try_send_msg {
        ($msg:expr) => {{
            match out_tx.try_send($msg) {
                Ok(()) => true,
                Err(mpsc::error::TrySendError::Full(_)) => {
                    state.metrics.inc_slow_client();
                    close.send_reason(HostCloseReason::SlowClient);
                    false
                }
                Err(mpsc::error::TrySendError::Closed(_)) => false,
            }
        }};
    }

    'main: loop {
        tokio::select! {
            biased;
            _ = &mut idle => {
                state.metrics.inc_idle_timeout();
                close.send_reason(HostCloseReason::IdleTimeout);
                break 'main;
            }
            _ = ping_tick.tick() => {
                if !try_send_msg!(Message::Ping(Vec::new())) {
                    break 'main;
                }
            }
            incoming = ws_receiver.next() => {
                let Some(Ok(msg)) = incoming else { break 'main; };
                idle.as_mut().reset(tokio::time::Instant::now() + limits.idle_timeout());
                match msg {
                    Message::Text(text) => {
                        if text.len() > limits.max_frame_bytes {
                            state.metrics.inc_frame_too_large();
                            close.send_command(transport::CloseCommand {
                                code: relay_protocol::close_codes::WS_CLOSE_MESSAGE_TOO_BIG,
                                reason: HostCloseReason::FrameTooLarge.as_str(),
                            });
                            break 'main;
                        }
                        let Ok(mut env) = serde_json::from_str::<WsEnvelope>(&text) else {
                            continue;
                        };
                        if validate_envelope_identifiers(&env).is_err() {
                            state.metrics.inc_invalid_identifier_frame();
                            continue;
                        }
                        let now_inst = Instant::now();
                        if now_inst.duration_since(last_seen_written_at) >= seen_update_interval {
                            let _ = sqlx::query("UPDATE hosts SET last_seen_at=?2 WHERE id=?1")
                                .bind(&host_id)
                                .bind(Utc::now().to_rfc3339())
                                .execute(&state.db)
                                .await;
                            last_seen_written_at = now_inst;
                        }
                        // Control frames are never persisted or broadcast to apps.
                        if env.r#type == "host.hello" || env.r#type == "host.heartbeat" {
                            continue;
                        }
                        let run_id = env.run_id.clone().unwrap_or_else(|| "unknown".into());
                        let seq = env.seq;

                        if env.r#type == "rpc.response" {
                            if let Err(err) =
                                attach_project_to_ensure_response(&state, &host_id, &mut env).await
                            {
                                if env.data.get("rpc_type").and_then(|v| v.as_str())
                                    == Some("rpc.projects.ensure")
                                {
                                    let request_id = env
                                        .data
                                        .get("request_id")
                                        .cloned()
                                        .unwrap_or(JsonValue::Null);
                                    env.data = serde_json::json!({
                                        "request_id": request_id,
                                        "ok": false,
                                        "rpc_type": "rpc.projects.ensure",
                                        "error": format!("{err:#}"),
                                    });
                                } else {
                                    tracing::warn!(
                                        error = %format!("{err:#}"),
                                        "project ensure response handling failed"
                                    );
                                }
                            }
                        }

                        // Keep an always-fresh run_id -> host_id mapping so app-side inputs can be routed
                        // even after a relay-server restart (mapping is in-memory only).
                        if run_id != "unknown" {
                            let mut map = state.run_to_host.write().await;
                            map.insert(run_id.clone(), host_id.clone());
                        }

                        if env.r#type == "run.started" {
                            let tool = env
                                .data
                                .get("tool")
                                .and_then(|v| v.as_str())
                                .unwrap_or("unknown")
                                .to_string();
                            let opencode_session_id = env
                                .data
                                .get("opencode_session_id")
                                .and_then(|v| v.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(str::to_string);
                            let cwd = env
                                .data
                                .get("cwd")
                                .and_then(|v| v.as_str())
                                .unwrap_or(".")
                                .to_string();
                            match resolve_run_project_id(&state, &host_id, &env.data, env.ts).await {
                                Ok(project_id) => {
                                    if let Some(map) = env.data.as_object_mut() {
                                        map.insert(
                                            "project_id".to_string(),
                                            JsonValue::String(project_id.clone()),
                                        );
                                    }
                                    let _ = db::upsert_run_started(
                                        &state.db,
                                        &run_id,
                                        &project_id,
                                        &host_id,
                                        &tool,
                                        opencode_session_id.as_deref(),
                                        &cwd,
                                        env.ts,
                                    )
                                    .await;
                                }
                                Err(err) => {
                                    tracing::error!(
                                        run_id = %run_id,
                                        host_id = %host_id,
                                        error = %format!("{err:#}"),
                                        "run.started missing valid project binding; run not persisted"
                                    );
                                }
                            }
                        } else if env.r#type == "run.awaiting_input" {
                            let has_request_id = env
                                .data
                                .get("request_id")
                                .and_then(|v| v.as_str())
                                .is_some();
                            if has_request_id {
                                let _ = db::mark_run_awaiting_approval(&state.db, &run_id, env.ts).await;
                            } else {
                                let _ = db::mark_run_awaiting_input(&state.db, &run_id, env.ts).await;
                            }
                        } else if env.r#type == "run.permission_requested" {
                            let request_id = env.data.get("request_id").and_then(|v| v.as_str());
                            if let Some(request_id) = request_id {
                                let reason = env.data.get("reason").and_then(|v| v.as_str());
                                let prompt = env.data.get("prompt").and_then(|v| v.as_str());
                                let op_tool = env.data.get("op_tool").and_then(|v| v.as_str());
                                let mut op_args_summary = env
                                    .data
                                    .get("op_args_summary")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string());
                                if op_args_summary.is_none() {
                                    if let Some(op_args) = env.data.get("op_args") {
                                        if !op_args.is_null() {
                                            let s = truncate_text(&json_compact(op_args), 80);
                                            if s != "null" && !s.is_empty() {
                                                op_args_summary = Some(s);
                                            }
                                        }
                                    }
                                }
                                let _ = db::set_run_pending_permission(
                                    &state.db,
                                    &run_id,
                                    env.ts,
                                    request_id,
                                    reason,
                                    prompt,
                                    op_tool,
                                    op_args_summary.as_deref(),
                                )
                                .await;
                            }
                        } else if env.r#type == "run.exited" {
                            let exit_code = env
                                .data
                                .get("exit_code")
                                .and_then(|v| v.as_i64())
                                .unwrap_or(-1);
                            let _ = db::finish_run(&state.db, &run_id, env.ts, exit_code).await;
                        } else if env.r#type == "run.input" {
                            let _ = db::mark_run_running(&state.db, &run_id, env.ts).await;
                        } else if env.r#type == "tool.result" {
                            if let Some(request_id) = env.data.get("request_id").and_then(|v| v.as_str()) {
                                let _ = db::clear_run_pending_permission_by_request_id(
                                    &state.db, &run_id, env.ts, request_id,
                                )
                                .await;
                            }
                        } else if env.r#type == "rpc.response" && run_id != "unknown" {
                            let mut map = state.run_to_host.write().await;
                            map.insert(run_id.clone(), host_id.clone());
                        }

                        if let Some(opencode_session_id) = env
                            .data
                            .get("opencode_session_id")
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            let _ = db::set_run_opencode_session_id(
                                &state.db,
                                &run_id,
                                opencode_session_id,
                                env.ts,
                            )
                            .await;
                        }

                        if run_id != "unknown" {
                            let should_touch = match last_active_written_by_run.get(&run_id) {
                                Some(last) => now_inst.duration_since(*last) >= run_touch_interval,
                                None => true,
                            };
                            if should_touch {
                                let _ = db::touch_run_last_active(&state.db, &run_id, env.ts).await;
                                last_active_written_by_run.insert(run_id.clone(), now_inst);
                            }
                        }

                        // Enforce the single payload budget at the server boundary
                        // before persistence, ack, and broadcast.
                        let _ = bound_envelope_payload(&mut env.data, &env.r#type);

                        // Persist minimal event. Skip RPC responses that don't belong to any run to avoid polluting
                        // the DB with an "unknown" run_id.
                        let should_persist = !(env.run_id.is_none() && env.r#type == "rpc.response");
                        if should_persist {
                            let data_json = serde_json::to_string(&env.data).ok();
                            let _ = db::insert_event(
                                &state.db,
                                &run_id,
                                seq,
                                env.ts,
                                &env.r#type,
                                env.data.get("stream").and_then(|v| v.as_str()),
                                env.data.get("actor").and_then(|v| v.as_str()),
                                env.data.get("input_id").and_then(|v| v.as_str()),
                                env.data.get("text").and_then(|v| v.as_str()),
                                env.data.get("text_redacted").and_then(|v| v.as_str()),
                                env.data.get("text_sha256").and_then(|v| v.as_str()),
                                data_json.as_deref(),
                            )
                            .await;
                        }

                        // Ack to host for spool replay.
                        if should_persist {
                            if let Some(last_seq) = seq {
                                let ack = WsEnvelope::new(
                                    "run.ack",
                                    serde_json::json!({
                                        "run_id": run_id,
                                        "last_seq": last_seq
                                    }),
                                );
                                if let Ok(payload) = serde_json::to_string(&ack) {
                                    if !try_send_msg!(Message::Text(payload)) {
                                        break 'main;
                                    }
                                }
                            }
                        }

                        state.push.trigger_from_envelope(&env);

                        // Fan-out to apps.
                        let mut broadcast_env = env;
                        broadcast_env.host_id = Some(host_id.clone());
                        let _ = state.app_tx.send(broadcast_env);
                    }
                    Message::Binary(_) => {}
                    Message::Ping(p) => {
                        if !try_send_msg!(Message::Pong(p)) {
                            break 'main;
                        }
                    }
                    Message::Pong(_) => {}
                    Message::Close(_) => break 'main,
                }
            }
        }
    }

    let became_offline = {
        let mut hosts = state.hosts_tx.write().await;
        hosts.remove(&host_id, conn_id)
    };
    if became_offline {
        broadcast_host_offline(&state, &host_id).await;
    }
    drop(out_tx);
    drop(close);
    if timeout(StdDuration::from_secs(1), &mut writer)
        .await
        .is_err()
    {
        writer.abort();
    }
}

async fn http_static_fallback(
    State(state): State<AppState>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> impl IntoResponse {
    let Some(root) = state.web_dist_dir.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let mut path = uri.path().trim_start_matches('/').to_string();
    if path.is_empty() {
        path = "index.html".to_string();
    }

    // Basic traversal prevention: reject any parent-dir component.
    if path.split('/').any(|c| c == "..") {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let full = root.join(&path);
    let mut served_path = path.clone();
    let data = match tokio::fs::read(&full).await {
        Ok(d) => d,
        Err(_) => {
            if path != "index.html" {
                let index = root.join("index.html");
                match tokio::fs::read(&index).await {
                    Ok(d) => {
                        served_path = "index.html".to_string();
                        d
                    }
                    Err(_) => return StatusCode::NOT_FOUND.into_response(),
                }
            } else {
                return StatusCode::NOT_FOUND.into_response();
            }
        }
    };

    let mime = match std::path::Path::new(&served_path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "txt" => "text/plain; charset=utf-8",
        "map" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    };

    let mut resp = axum::response::Response::new(axum::body::Body::from(data));
    resp.headers_mut()
        .insert(axum::http::header::CONTENT_TYPE, mime.parse().unwrap());
    // Avoid caching index.html so that deploys pick up new hashed asset URLs.
    // Cache hashed assets aggressively for performance.
    let cache_control = if served_path == "index.html"
        || served_path == "manifest.webmanifest"
        || served_path == "sw.js"
        || served_path == "registerSW.js"
    {
        "no-store"
    } else if served_path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else if served_path.starts_with("workbox-") {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600"
    };
    resp.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        cache_control.parse().unwrap(),
    );
    resp
}

fn detect_server_log_path() -> Option<std::path::PathBuf> {
    let env = std::env::var("SERVER_LOG_PATH")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(v) = env {
        return Some(std::path::PathBuf::from(v));
    }

    // Default: in docker we store SQLite under /data, so write logs alongside it.
    let database_url = std::env::var("DATABASE_URL").unwrap_or_default();
    if database_url.contains("/data/") && std::path::Path::new("/data").is_dir() {
        return Some(std::path::PathBuf::from("/data/relay-server.log"));
    }
    None
}

fn init_tracing(server_log_path: Option<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("relay_server=info"));

    let stdout_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(std::io::stdout);

    if let Some(path) = server_log_path.clone() {
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            Ok(file) => {
                let path2 = path.clone();
                let file_writer = move || {
                    file.try_clone()
                        .or_else(|_| {
                            std::fs::OpenOptions::new()
                                .create(true)
                                .append(true)
                                .open(&path2)
                        })
                        .unwrap_or_else(|_| std::fs::File::open("/dev/null").unwrap())
                };
                let file_layer = tracing_subscriber::fmt::layer()
                    .with_ansi(false)
                    .with_writer(file_writer);
                tracing_subscriber::registry()
                    .with(filter)
                    .with(stdout_layer)
                    .with(file_layer)
                    .init();
                return Some(path);
            }
            Err(err) => {
                eprintln!(
                    "failed to open SERVER_LOG_PATH {}: {err}; logs will go to stdout only",
                    path.display()
                );
            }
        }
    }

    tracing_subscriber::registry()
        .with(filter)
        .with(stdout_layer)
        .init();
    None
}

fn tail_log_file(
    path: &std::path::Path,
    lines: usize,
    max_bytes: usize,
) -> anyhow::Result<LogsTailResponse> {
    use std::io::{Read, Seek, SeekFrom};

    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    let start = len.saturating_sub(max_bytes as u64);
    f.seek(SeekFrom::Start(start))?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    let truncated = len > max_bytes as u64;

    let text = String::from_utf8_lossy(&buf).to_string();
    let mut parts = text.lines().collect::<Vec<_>>();
    if parts.len() > lines {
        parts = parts[parts.len() - lines..].to_vec();
    }
    let out_text = parts.join("\n");

    Ok(LogsTailResponse {
        path: path.display().to_string(),
        text: out_text,
        truncated,
    })
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() == 2 && args[0] == "--hash-password" {
        let password = args.remove(1);
        let salt = SaltString::generate(&mut OsRng);
        let hash = argon2::Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| anyhow::anyhow!(e.to_string()))?
            .to_string();
        println!("{hash}");
        return Ok(());
    }

    let server_log_path = init_tracing(detect_server_log_path());

    let cfg = config::Config::from_env()?;
    let bind_addr = cfg.bind_addr.clone();

    let db = db::connect(&cfg.database_url).await?;
    db::init(&db).await?;

    // Best-effort: enable WAL for better concurrency.
    let _ = db.execute("PRAGMA journal_mode = WAL;").await;

    let (app_tx, _) = broadcast::channel::<WsEnvelope>(1024);
    let redactor = Arc::new(Redactor::new(&cfg.redaction_extra_regex)?);

    let push_service = push::PushService::from_config(&cfg);
    let state = AppState {
        jwt_encoding: EncodingKey::from_secret(cfg.jwt_secret.as_bytes()),
        jwt_decoding: DecodingKey::from_secret(cfg.jwt_secret.as_bytes()),
        cfg,
        db,
        app_tx,
        redactor,
        hosts_tx: Arc::new(RwLock::new(transport::HostRegistry::default())),
        run_to_host: Arc::new(RwLock::new(HashMap::new())),
        web_dist_dir: None,
        server_log_path,
        pre_auth: Arc::new(transport::PreAuthLimiter::new(RELAY_LIMITS)),
        metrics: Arc::new(transport::RelayMetrics::default()),
        limits: RELAY_LIMITS,
        push: push_service,
    };

    let mut state = state;
    let web_dist_dir = std::env::var("WEB_DIST_DIR").unwrap_or_else(|_| "web/dist".into());
    if std::path::Path::new(&web_dist_dir).is_dir() {
        state.web_dist_dir = Some(std::path::PathBuf::from(web_dist_dir));
    }

    tracing::info!(
        bind_addr = %state.cfg.bind_addr,
        admin_username = %state.cfg.admin_username,
        web_dist_dir = ?state.web_dist_dir,
        server_log_path = ?state.server_log_path,
        "relay-server starting"
    );
    state.push.start_worker(state.db.clone(), state.limits);

    // Background cleanup: keep 3 days of finished runs/events (MVP: only events table).
    let cleanup_db = state.db.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            interval.tick().await;
            let cutoff = (Utc::now() - RELAY_LIMITS.spool_ttl()).to_rfc3339();
            let _ = sqlx::query("DELETE FROM events WHERE ts < ?1")
                .bind(&cutoff)
                .execute(&cleanup_db)
                .await;
            let _ = db::cleanup_expired_app_data(&cleanup_db, &Utc::now().to_rfc3339()).await;
        }
    });

    // HST-024: host offline watchdog. Emits a WARN log when a known host has
    // been silent longer than RELAY_HOST_OFFLINE_STALE_SECS (default 60s).
    // Reads hosts.last_seen_at directly, so it works independently of
    // SRV-001's stale-run marking (parallel worker); this task only logs
    // (one WARN per offline episode), never mutates business state.
    let watchdog_db = state.db.clone();
    let watchdog_hosts = state.hosts_tx.clone();
    let watchdog_stale_secs = state.cfg.host_offline_stale_secs;
    tokio::spawn(async move {
        let mut warned: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut interval = tokio::time::interval(StdDuration::from_secs(30));
        loop {
            interval.tick().await;
            let rows = match db::list_hosts(&watchdog_db).await {
                Ok(rows) => rows,
                Err(_) => continue,
            };
            let online = watchdog_hosts.read().await.online_ids();
            let now = Utc::now();
            for h in rows {
                let Some(last_seen) = h.last_seen_at.as_deref() else {
                    continue;
                };
                let age_secs = chrono::DateTime::parse_from_rfc3339(last_seen)
                    .map(|ts| (now - ts.with_timezone(&Utc)).num_seconds())
                    .unwrap_or(-1);
                if online.contains(&h.id)
                    || age_secs < 0
                    || (age_secs as u64) <= watchdog_stale_secs
                {
                    warned.remove(&h.id);
                    continue;
                }
                if warned.insert(h.id.clone()) {
                    tracing::warn!(
                        host_id = %h.id,
                        last_seen = %last_seen,
                        age_secs,
                        stale_threshold_secs = watchdog_stale_secs,
                        "host offline: no heartbeat beyond threshold",
                    );
                }
            }
        }
    });

    let app = build_app(state);

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("listening on {}", listener.local_addr()?);

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

fn build_app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/auth/login", post(login))
        .route("/auth/session", get(auth_session))
        .route("/auth/logout", post(auth_logout))
        .route("/pair/start", post(pair_start))
        .route("/pair/complete", post(pair_complete))
        .route("/push/config", get(push_config))
        .route("/push/subscribe", post(push_subscribe))
        .route("/push/unsubscribe", post(push_unsubscribe))
        .route("/runs", get(http_list_runs))
        .route("/sessions", get(http_list_sessions))
        .route("/sessions/recent", get(http_list_recent_sessions))
        .route("/projects", get(http_list_projects))
        .route("/hosts", get(http_list_hosts))
        .route("/server/logs/tail", get(http_server_logs_tail))
        .route("/runs/:run_id/messages", get(http_list_messages))
        .route("/sessions/:session_id", get(http_get_session))
        .route(
            "/sessions/:session_id/messages",
            get(http_list_session_messages),
        )
        .route("/runs/:run_id/input", post(http_send_input))
        .route("/ws/app", get(ws_app))
        .route("/ws/host", get(ws_host))
        .fallback(http_static_fallback)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn tofu_registers_then_verifies() {
        let db = db::connect("sqlite::memory:").await.unwrap();
        db::init(&db).await.unwrap();

        let inserted = tofu_register_or_verify_host(&db, "host-1", "token-1")
            .await
            .unwrap();
        assert!(inserted);

        let inserted_again = tofu_register_or_verify_host(&db, "host-1", "token-1")
            .await
            .unwrap();
        assert!(!inserted_again);

        let stored_hash =
            sqlx::query_scalar::<_, String>("SELECT token_hash FROM hosts WHERE id=?1")
                .bind("host-1")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(stored_hash, sha256_hex("token-1"));

        let err = tofu_register_or_verify_host(&db, "host-1", "token-2")
            .await
            .unwrap_err();
        assert!(err.to_string().contains("mismatch"));
    }

    #[tokio::test]
    async fn list_message_events_can_exclude_run_output() {
        let db = db::connect("sqlite::memory:").await.unwrap();
        db::init(&db).await.unwrap();

        let ts = Utc::now();
        db::insert_event(
            &db,
            "run-1",
            Some(1),
            ts,
            "run.output",
            Some("stdout"),
            None,
            None,
            Some("hidden raw output"),
            None,
            None,
            None,
        )
        .await
        .unwrap();
        db::insert_event(
            &db,
            "run-1",
            Some(2),
            ts,
            "tool.result",
            None,
            Some("assistant"),
            None,
            Some("structured result"),
            None,
            None,
            Some("{}"),
        )
        .await
        .unwrap();

        let without_output = db::list_message_events(&db, "run-1", false, None, None, 50)
            .await
            .unwrap();
        assert_eq!(without_output.len(), 1);
        assert_eq!(without_output[0].r#type, "tool.result");

        let with_output = db::list_message_events(&db, "run-1", true, None, None, 50)
            .await
            .unwrap();
        assert_eq!(with_output.len(), 2);
        assert_eq!(with_output[0].r#type, "tool.result");
        assert_eq!(with_output[1].r#type, "run.output");
    }

    #[tokio::test]
    async fn list_message_events_after_seq_filters_by_seq() {
        let db = db::connect("sqlite::memory:").await.unwrap();
        db::init(&db).await.unwrap();

        let ts = Utc::now();
        for (seq, text) in [(1, "one"), (2, "two"), (3, "three")] {
            db::insert_event(
                &db,
                "run-1",
                Some(seq),
                ts,
                "run.output",
                Some("stdout"),
                None,
                None,
                Some(text),
                None,
                None,
                None,
            )
            .await
            .unwrap();
        }

        let all = db::list_message_events(&db, "run-1", true, None, None, 50)
            .await
            .unwrap();
        assert_eq!(all.len(), 3);

        let filtered = db::list_message_events(&db, "run-1", true, None, Some(1), 50)
            .await
            .unwrap();
        assert_eq!(filtered.len(), 2);
        assert!(filtered.iter().all(|r| r.seq.unwrap_or(0) > 1));

        let no_output = db::list_message_events(&db, "run-1", false, None, Some(0), 50)
            .await
            .unwrap();
        assert!(no_output.is_empty());
    }

    #[test]
    fn classify_unknown_run_is_unknown() {
        assert!(matches!(
            classify_input_target(None, false),
            InputTarget::Unknown
        ));
    }

    #[test]
    fn classify_stale_run_is_stale() {
        let row = stale_test_row("run-1", "host-1");
        assert!(matches!(
            classify_input_target(Some(&row), false),
            InputTarget::Stale
        ));
    }

    #[test]
    fn classify_running_run_with_live_host_is_live() {
        let row = running_test_row("run-1", "host-1");
        match classify_input_target(Some(&row), false) {
            InputTarget::Live(host) => assert_eq!(host, "host-1"),
            other => panic!("expected Live, got {}", target_name(&other)),
        }
    }

    #[test]
    fn classify_running_run_with_offline_host_is_stale() {
        let row = running_test_row("run-1", "host-1");
        assert!(matches!(
            classify_input_target(Some(&row), true),
            InputTarget::Stale
        ));
    }

    #[tokio::test]
    async fn stale_mark_and_unstale_roundtrip() {
        let db = db::connect("sqlite::memory:").await.unwrap();
        db::init(&db).await.unwrap();
        let ts = Utc::now();
        let project = db::upsert_project_from_resolved(
            &db,
            "host-1",
            ".",
            "workspace",
            "folder",
            None,
            None,
            ts,
        )
        .await
        .unwrap();
        db::upsert_run_started(
            &db,
            "run-1",
            &project.id,
            "host-1",
            "opencode",
            None,
            ".",
            ts,
        )
        .await
        .unwrap();
        let n = db::mark_stale_runs_for_host(&db, "host-1").await.unwrap();
        assert_eq!(n, 1);
        let row = db::get_run(&db, "run-1").await.unwrap().unwrap();
        assert_eq!(row.status, "stale");
        let m = db::unstale_runs_for_host(&db, "host-1").await.unwrap();
        assert_eq!(m, 1);
        let row = db::get_run(&db, "run-1").await.unwrap().unwrap();
        assert_eq!(row.status, "running");
    }

    fn target_name(t: &InputTarget) -> &'static str {
        match t {
            InputTarget::Unknown => "unknown",
            InputTarget::Stale => "stale",
            InputTarget::Live(_) => "live",
        }
    }

    fn running_test_row(id: &str, host: &str) -> db::RunRow {
        db::RunRow {
            id: id.to_string(),
            host_id: host.to_string(),
            project_id: "proj-test".to_string(),
            tool: "opencode".to_string(),
            opencode_session_id: None,
            cwd: ".".to_string(),
            status: "running".to_string(),
            started_at: Utc::now().to_rfc3339(),
            last_active_at: None,
            pending_request_id: None,
            pending_reason: None,
            pending_prompt: None,
            pending_op_tool: None,
            pending_op_args_summary: None,
            ended_at: None,
            exit_code: None,
        }
    }

    fn stale_test_row(id: &str, host: &str) -> db::RunRow {
        let mut row = running_test_row(id, host);
        row.status = "stale".to_string();
        row
    }
    #[test]
    fn unknown_host_reports_error() {
        assert_eq!(
            check_host_rpc_target(None, true).unwrap_err(),
            "missing host_id"
        );
        let err = check_host_rpc_target(Some("ghost-host"), false).unwrap_err();
        assert!(err.contains("host not connected"));
        assert!(err.contains("ghost-host"));
        assert!(check_host_rpc_target(Some("host-1"), true).is_ok());
    }

    #[tokio::test]
    async fn run_start_validates_project_binding_and_cwd() {
        let db = db::connect("sqlite::memory:").await.unwrap();
        db::init(&db).await.unwrap();
        let ts = Utc::now();
        let project = db::upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo",
            "repo",
            "git",
            None,
            Some("main"),
            ts,
        )
        .await
        .unwrap();

        let mut data = serde_json::json!({
            "request_id": "req-1",
            "host_id": "host-1",
            "project_id": project.id,
            "tool": "opencode",
            "cmd": "opencode",
            "cwd": null
        });
        prepare_run_start_data(&db, "host-1", &mut data)
            .await
            .unwrap();
        assert_eq!(data.get("cwd").and_then(|v| v.as_str()), Some("/work/repo"));

        let mut sub = serde_json::json!({
            "request_id": "req-2",
            "host_id": "host-1",
            "project_id": project.id,
            "cwd": "/work/repo/sub/dir"
        });
        prepare_run_start_data(&db, "host-1", &mut sub)
            .await
            .unwrap();
        assert_eq!(
            sub.get("cwd").and_then(|v| v.as_str()),
            Some("/work/repo/sub/dir")
        );

        let mut outside = serde_json::json!({
            "request_id": "req-3",
            "project_id": project.id,
            "cwd": "/work/other"
        });
        let err = prepare_run_start_data(&db, "host-1", &mut outside)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("outside project root_path"));

        let mut rel = serde_json::json!({
            "request_id": "req-4",
            "project_id": project.id,
            "cwd": "sub"
        });
        let err = prepare_run_start_data(&db, "host-1", &mut rel)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("absolute"));

        let mut wrong_host = serde_json::json!({
            "request_id": "req-5",
            "project_id": project.id
        });
        let err = prepare_run_start_data(&db, "host-2", &mut wrong_host)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("belongs to host"));

        let mut unknown = serde_json::json!({
            "request_id": "req-6",
            "project_id": "proj_missing"
        });
        let err = prepare_run_start_data(&db, "host-1", &mut unknown)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("unknown project_id"));

        let _ = db::archive_project(&db, &project.id, true, ts)
            .await
            .unwrap()
            .unwrap();
        let mut archived_req = serde_json::json!({
            "request_id": "req-7",
            "project_id": project.id
        });
        let err = prepare_run_start_data(&db, "host-1", &mut archived_req)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("archived"));
    }

    #[test]
    fn project_descriptor_rejects_invalid_fields() {
        assert!(
            HostProjectDescriptor {
                root_path: " ".into(),
                name: "repo".into(),
                kind: "git".into(),
                git_remote: None,
                default_branch: None,
            }
            .normalized()
            .is_err()
        );
        assert!(
            HostProjectDescriptor {
                root_path: "/work/repo".into(),
                name: "repo".into(),
                kind: "svn".into(),
                git_remote: None,
                default_branch: None,
            }
            .normalized()
            .is_err()
        );
        let ok = HostProjectDescriptor {
            root_path: " /work/repo ".into(),
            name: " repo ".into(),
            kind: " git ".into(),
            git_remote: Some("  ".into()),
            default_branch: Some(" main ".into()),
        }
        .normalized()
        .unwrap();
        assert_eq!(ok.root_path, "/work/repo");
        assert_eq!(ok.name, "repo");
        assert_eq!(ok.kind, "git");
        assert!(ok.git_remote.is_none());
        assert_eq!(ok.default_branch.as_deref(), Some("main"));
    }

    use futures_util::{SinkExt, StreamExt};
    use std::sync::atomic::Ordering;
    use tokio_tungstenite::tungstenite::Message as TMessage;

    type TestWs = tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >;

    fn test_cfg() -> config::Config {
        config::Config {
            bind_addr: "127.0.0.1:0".to_string(),
            database_url: "sqlite::memory:".to_string(),
            jwt_secret: "test-jwt-secret".to_string(),
            admin_username: "admin".to_string(),
            admin_password_hash: "unused".to_string(),
            store_raw_input: false,
            redaction_extra_regex: Vec::new(),
            host_offline_stale_secs: 60,
            public_base_url: None,
            vapid_private_key: None,
            vapid_subject: "mailto:admin@localhost".to_string(),
            push_allow_insecure: false,
        }
    }

    fn fast_limits() -> RelayLimits {
        let mut l = RELAY_LIMITS;
        l.first_frame_deadline_ms = 200;
        l.ping_interval_ms = 50;
        l.idle_timeout_ms = 2_000;
        l.pre_auth_attempts_per_source_per_window = 30;
        l.pre_auth_window_ms = 60_000;
        l
    }

    async fn spawn_test_server(
        limits: RelayLimits,
    ) -> (AppState, String, SocketAddr, tokio::task::JoinHandle<()>) {
        spawn_test_server_with_cfg(limits, test_cfg()).await
    }

    async fn spawn_test_server_with_cfg(
        limits: RelayLimits,
        cfg: config::Config,
    ) -> (AppState, String, SocketAddr, tokio::task::JoinHandle<()>) {
        let db = db::connect("sqlite::memory:").await.unwrap();
        db::init(&db).await.unwrap();
        let (app_tx, _) = broadcast::channel(1024);
        let redactor = Arc::new(Redactor::new(&cfg.redaction_extra_regex).unwrap());
        let push_service = push::PushService::from_config(&cfg);
        let state = AppState {
            jwt_encoding: EncodingKey::from_secret(cfg.jwt_secret.as_bytes()),
            jwt_decoding: DecodingKey::from_secret(cfg.jwt_secret.as_bytes()),
            cfg,
            db,
            app_tx,
            redactor,
            hosts_tx: Arc::new(RwLock::new(transport::HostRegistry::default())),
            run_to_host: Arc::new(RwLock::new(HashMap::new())),
            web_dist_dir: None,
            server_log_path: None,
            pre_auth: Arc::new(transport::PreAuthLimiter::new(limits)),
            metrics: Arc::new(transport::RelayMetrics::default()),
            limits,
            push: push_service,
        };
        state.push.start_worker(state.db.clone(), limits);
        let token = jsonwebtoken::encode(
            &Header::default(),
            &Claims {
                sub: "admin".into(),
                exp: (Utc::now() + Duration::hours(1)).timestamp() as usize,
            },
            &state.jwt_encoding,
        )
        .unwrap();
        let app = build_app(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        });
        (state, token, addr, handle)
    }

    async fn connect_ws(
        addr: SocketAddr,
        path: &str,
    ) -> Result<TestWs, tokio_tungstenite::tungstenite::Error> {
        tokio_tungstenite::connect_async(format!("ws://{addr}{path}"))
            .await
            .map(|(ws, _)| ws)
    }

    async fn send_json(ws: &mut TestWs, v: serde_json::Value) {
        ws.send(TMessage::Text(serde_json::to_string(&v).unwrap().into()))
            .await
            .unwrap();
    }

    async fn read_until_close(ws: &mut TestWs) -> (u16, String) {
        let fut = async {
            loop {
                match ws.next().await {
                    Some(Ok(TMessage::Close(Some(frame)))) => {
                        return (u16::from(frame.code), frame.reason.to_string());
                    }
                    Some(Ok(TMessage::Close(None))) => return (0, String::new()),
                    Some(Ok(_)) => continue,
                    Some(Err(err)) => return (0, format!("error:{err}")),
                    None => return (0, "eof".to_string()),
                }
            }
        };
        timeout(StdDuration::from_secs(3), fut)
            .await
            .expect("timed out waiting for close frame")
    }

    #[tokio::test]
    async fn tofu_grace_window_is_accepted_then_expired_and_cleared() {
        let db = db::connect("sqlite::memory:").await.unwrap();
        db::init(&db).await.unwrap();
        let t0 = Utc::now();
        assert!(
            tofu_register_or_verify_host_at(&db, "host-1", "old-token", t0)
                .await
                .unwrap()
        );
        assert!(
            !tofu_register_or_verify_host_at(&db, "host-1", "old-token", t0 + Duration::seconds(1))
                .await
                .unwrap()
        );
        let grace_until = (t0 + Duration::hours(24)).to_rfc3339();
        db::rotate_host_token(&db, "host-1", &sha256_hex("new-token"), &grace_until)
            .await
            .unwrap()
            .unwrap();
        // Old token accepted inside the grace window.
        assert!(
            !tofu_register_or_verify_host_at(&db, "host-1", "old-token", t0 + Duration::hours(1))
                .await
                .unwrap()
        );
        // At/after grace_until it is rejected and the prev slot is cleared.
        let err =
            tofu_register_or_verify_host_at(&db, "host-1", "old-token", t0 + Duration::hours(24))
                .await
                .unwrap_err();
        assert!(err.to_string().contains("mismatch") || err.to_string().contains("grace"));
        let auth = db::get_host_auth(&db, "host-1").await.unwrap().unwrap();
        assert!(auth.token_hash_prev.is_none());
        assert!(auth.grace_until.is_none());
        assert!(
            !tofu_register_or_verify_host_at(&db, "host-1", "new-token", t0 + Duration::hours(25))
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn rotate_token_rpc_updates_both_slots_without_echoing_secret() {
        let (state, _token, _addr, handle) = spawn_test_server(fast_limits()).await;
        tofu_register_or_verify_host(&state.db, "host-1", "old-token")
            .await
            .unwrap();
        let env = WsEnvelope::new(
            "rpc.host.rotate_token",
            serde_json::json!({
                "request_id": "req-1",
                "host_id": "host-1",
                "new_token": "new-secret-token"
            }),
        );
        let resp = handle_rotate_host_token(&state, &env).await;
        assert_eq!(resp.data["ok"], true);
        let text = serde_json::to_string(&resp.data).unwrap();
        assert!(!text.contains("new-secret-token"));
        assert!(resp.data["result"].get("token").is_none());
        assert!(resp.data["result"].get("new_token").is_none());
        assert!(resp.data["result"].get("grace_until").is_some());

        let auth = db::get_host_auth(&state.db, "host-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(auth.token_hash, sha256_hex("new-secret-token"));
        assert_eq!(
            auth.token_hash_prev.as_deref(),
            Some(sha256_hex("old-token").as_str())
        );
        assert!(auth.grace_until.is_some());

        let same = WsEnvelope::new(
            "rpc.host.rotate_token",
            serde_json::json!({
                "request_id": "req-2",
                "host_id": "host-1",
                "new_token": "new-secret-token"
            }),
        );
        let same_resp = handle_rotate_host_token(&state, &same).await;
        assert_eq!(same_resp.data["ok"], false);
        assert!(
            !serde_json::to_string(&same_resp.data)
                .unwrap()
                .contains("new-secret-token")
        );

        let unknown = WsEnvelope::new(
            "rpc.host.rotate_token",
            serde_json::json!({
                "request_id": "req-3",
                "host_id": "host-missing",
                "new_token": "another-secret"
            }),
        );
        let unknown_resp = handle_rotate_host_token(&state, &unknown).await;
        assert_eq!(unknown_resp.data["ok"], false);
        handle.abort();
    }

    #[tokio::test]
    async fn pre_auth_rate_limit_returns_429_after_threshold() {
        let mut limits = fast_limits();
        limits.pre_auth_attempts_per_source_per_window = 2;
        let (state, _token, addr, handle) = spawn_test_server(limits).await;
        let url = format!("ws://{addr}/ws/app?token=invalid-token");
        for expected in [401u16, 401, 429] {
            let err = tokio_tungstenite::connect_async(&url).await.unwrap_err();
            match err {
                tokio_tungstenite::tungstenite::Error::Http(resp) => {
                    assert_eq!(resp.status().as_u16(), expected);
                }
                other => panic!("unexpected ws error: {other:?}"),
            }
        }
        assert_eq!(
            state.metrics.pre_auth_rate_limited.load(Ordering::Relaxed),
            1
        );
        handle.abort();
    }

    #[tokio::test]
    async fn invalid_host_id_query_is_rejected_before_db_or_online() {
        let (state, _token, addr, handle) = spawn_test_server(fast_limits()).await;
        let err = connect_ws(addr, "/ws/host?host_id=bad.id&host_token=tok")
            .await
            .unwrap_err();
        match err {
            tokio_tungstenite::tungstenite::Error::Http(resp) => {
                assert_eq!(resp.status().as_u16(), 401);
            }
            other => panic!("unexpected ws error: {other:?}"),
        }
        assert!(db::list_hosts(&state.db).await.unwrap().is_empty());
        assert_eq!(
            state
                .metrics
                .invalid_identifier_frames
                .load(Ordering::Relaxed),
            1
        );
        handle.abort();
    }

    #[tokio::test]
    async fn invalid_frame_identifier_is_dropped_without_persisting() {
        let (state, token, addr, handle) = spawn_test_server(fast_limits()).await;
        let mut ws = connect_ws(addr, &format!("/ws/app?token={token}"))
            .await
            .unwrap();
        send_json(
            &mut ws,
            serde_json::json!({
                "type": "run.send_input",
                "ts": Utc::now().to_rfc3339(),
                "run_id": "bad.id",
                "data": {"input_id": "inp-1", "text": "x"}
            }),
        )
        .await;
        let mut seen = false;
        for _ in 0..40 {
            if state
                .metrics
                .invalid_identifier_frames
                .load(Ordering::Relaxed)
                >= 1
            {
                seen = true;
                break;
            }
            tokio::time::sleep(StdDuration::from_millis(25)).await;
        }
        assert!(seen, "invalid identifier frame was not rejected");
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(count, 0);
        handle.abort();
    }

    #[tokio::test]
    async fn host_hello_must_be_valid_and_is_persisted() {
        let (state, _token, addr, handle) = spawn_test_server(fast_limits()).await;

        // Invalid protocol_version -> 1008 protocol_error, not online.
        let mut bad = connect_ws(addr, "/ws/host?host_id=host-bad&host_token=tok")
            .await
            .unwrap();
        send_json(
            &mut bad,
            serde_json::json!({
                "type": "host.hello",
                "ts": Utc::now().to_rfc3339(),
                "data": {"protocol_version": 999, "capabilities": []}
            }),
        )
        .await;
        let (code, reason) = read_until_close(&mut bad).await;
        assert_eq!(code, 1008);
        assert_eq!(reason, "protocol_error");
        assert!(!state.hosts_tx.read().await.is_online("host-bad"));

        // Valid hello is stored and host becomes online.
        let mut good = connect_ws(addr, "/ws/host?host_id=host-good&host_token=tok2")
            .await
            .unwrap();
        send_json(
            &mut good,
            serde_json::json!({
                "type": "host.hello",
                "ts": Utc::now().to_rfc3339(),
                "data": {
                    "protocol_version": relay_protocol::PROTOCOL_VERSION,
                    "capabilities": ["rpc.run.start", "rpc.projects.ensure"]
                }
            }),
        )
        .await;
        let mut online = false;
        for _ in 0..40 {
            if state.hosts_tx.read().await.is_online("host-good") {
                online = true;
                break;
            }
            tokio::time::sleep(StdDuration::from_millis(25)).await;
        }
        assert!(online, "valid host hello did not register connection");
        let hosts = db::list_hosts(&state.db).await.unwrap();
        let h = hosts.iter().find(|h| h.id == "host-good").unwrap();
        assert_eq!(h.protocol_version, Some(1));
        assert_eq!(
            h.capabilities_json.as_deref(),
            Some(r#"["rpc.run.start","rpc.projects.ensure"]"#)
        );
        let _ = good.close(None).await;
        handle.abort();
    }

    #[tokio::test]
    async fn host_first_frame_timeout_and_connection_limit_close_with_expected_codes() {
        let limits = fast_limits();
        let (state, _token, addr, handle) = spawn_test_server(limits).await;

        // No hello within deadline -> 4408 first_frame_timeout.
        let mut silent = connect_ws(addr, "/ws/host?host_id=host-silent&host_token=tok")
            .await
            .unwrap();
        let (code, reason) = read_until_close(&mut silent).await;
        assert_eq!(code, 4408);
        assert_eq!(reason, "first_frame_timeout");
        assert_eq!(
            state.metrics.first_frame_timeouts.load(Ordering::Relaxed),
            1
        );

        // Fill all 8 slots for one host_id.
        let mut conns = Vec::new();
        for _ in 0..RELAY_LIMITS.max_connections_per_host {
            let mut ws = connect_ws(addr, "/ws/host?host_id=host-cap&host_token=cap-token")
                .await
                .unwrap();
            send_json(
                &mut ws,
                serde_json::json!({
                    "type": "host.hello",
                    "ts": Utc::now().to_rfc3339(),
                    "data": {
                        "protocol_version": relay_protocol::PROTOCOL_VERSION,
                        "capabilities": ["rpc.run.start"]
                    }
                }),
            )
            .await;
            conns.push(ws);
        }
        let mut full = false;
        for _ in 0..80 {
            if state.hosts_tx.read().await.connection_count("host-cap")
                >= RELAY_LIMITS.max_connections_per_host
            {
                full = true;
                break;
            }
            tokio::time::sleep(StdDuration::from_millis(25)).await;
        }
        assert!(full, "host connection slots did not fill");

        let mut ninth = connect_ws(addr, "/ws/host?host_id=host-cap&host_token=cap-token")
            .await
            .unwrap();
        send_json(
            &mut ninth,
            serde_json::json!({
                "type": "host.hello",
                "ts": Utc::now().to_rfc3339(),
                "data": {
                    "protocol_version": relay_protocol::PROTOCOL_VERSION,
                    "capabilities": ["rpc.run.start"]
                }
            }),
        )
        .await;
        let (code, reason) = read_until_close(&mut ninth).await;
        assert_eq!(code, 4429);
        assert_eq!(reason, "connection_limit");
        assert_eq!(
            state.metrics.host_connection_limits.load(Ordering::Relaxed),
            1
        );
        handle.abort();
    }

    #[tokio::test]
    async fn host_last_disconnect_emits_run_host_offline_to_app() {
        let (state, token, addr, handle) = spawn_test_server(fast_limits()).await;
        let now = Utc::now();
        let project = db::upsert_project_from_resolved(
            &state.db, "host-1", "/work", "work", "folder", None, None, now,
        )
        .await
        .unwrap();
        db::upsert_run_started(
            &state.db,
            "run-1",
            &project.id,
            "host-1",
            "opencode",
            None,
            "/work",
            now,
        )
        .await
        .unwrap();

        let mut app = connect_ws(addr, &format!("/ws/app?token={token}"))
            .await
            .unwrap();
        send_json(
            &mut app,
            serde_json::json!({
                "type": "run.subscribe",
                "ts": Utc::now().to_rfc3339(),
                "run_id": "run-1",
                "data": {}
            }),
        )
        .await;

        let mut host = connect_ws(addr, "/ws/host?host_id=host-1&host_token=host-token")
            .await
            .unwrap();
        send_json(
            &mut host,
            serde_json::json!({
                "type": "host.hello",
                "ts": Utc::now().to_rfc3339(),
                "data": {
                    "protocol_version": relay_protocol::PROTOCOL_VERSION,
                    "capabilities": ["rpc.run.start"]
                }
            }),
        )
        .await;
        for _ in 0..80 {
            if state.hosts_tx.read().await.is_online("host-1") {
                break;
            }
            tokio::time::sleep(StdDuration::from_millis(25)).await;
        }
        let _ = host.close(None).await;

        let found = timeout(StdDuration::from_secs(3), async {
            loop {
                match app.next().await {
                    Some(Ok(TMessage::Text(text))) => {
                        let env: WsEnvelope = serde_json::from_str(&text).unwrap();
                        if env.r#type == "run.host_offline" {
                            return env;
                        }
                    }
                    Some(Ok(_)) => continue,
                    _ => panic!("app socket closed before run.host_offline"),
                }
            }
        })
        .await
        .expect("timed out waiting for run.host_offline");
        assert_eq!(found.run_id.as_deref(), Some("run-1"));
        assert_eq!(found.data["host_id"], "host-1");
        assert_eq!(found.data["close_code"], 4404);
        assert_eq!(found.data["host_close_reason"], "host_offline");
        assert!(!state.hosts_tx.read().await.is_online("host-1"));
        handle.abort();
    }

    #[tokio::test]
    async fn app_idle_timeout_closes_with_4408() {
        let mut limits = fast_limits();
        limits.ping_interval_ms = 10_000;
        limits.idle_timeout_ms = 150;
        let (_state, token, addr, handle) = spawn_test_server(limits).await;
        let mut app = connect_ws(addr, &format!("/ws/app?token={token}"))
            .await
            .unwrap();
        send_json(
            &mut app,
            serde_json::json!({
                "type": "run.subscribe",
                "ts": Utc::now().to_rfc3339(),
                "run_id": "run-1",
                "data": {}
            }),
        )
        .await;
        tokio::time::sleep(StdDuration::from_millis(350)).await;
        let (code, reason) = read_until_close(&mut app).await;
        assert_eq!(code, 4408, "reason={reason:?}");
        assert_eq!(reason, "idle_timeout");
        handle.abort();
    }

    #[tokio::test]
    async fn slow_app_client_is_disconnected_with_4408_and_aggregate_counter() {
        let mut limits = fast_limits();
        limits.max_app_send_queue = 1;
        limits.idle_timeout_ms = 5_000;
        limits.ping_interval_ms = 1_000;
        let (state, token, addr, handle) = spawn_test_server(limits).await;
        let mut app = connect_ws(addr, &format!("/ws/app?token={token}"))
            .await
            .unwrap();
        send_json(
            &mut app,
            serde_json::json!({
                "type": "run.subscribe",
                "ts": Utc::now().to_rfc3339(),
                "run_id": "run-1",
                "data": {}
            }),
        )
        .await;
        tokio::time::sleep(StdDuration::from_millis(50)).await;

        let blob = "x".repeat(60_000);
        for i in 0..220 {
            let mut env = WsEnvelope::new(
                "tool.result",
                serde_json::json!({
                    "request_id": format!("r-{i}"),
                    "tool": "rpc.fs.read",
                    "ok": true,
                    "duration_ms": 1,
                    "result": {"blob": blob}
                }),
            );
            env.host_id = Some("host-1".to_string());
            env.run_id = Some("run-1".to_string());
            let _ = state.app_tx.send(env);
        }
        let mut overflowed = false;
        for _ in 0..200 {
            if state
                .metrics
                .slow_client_disconnects
                .load(Ordering::Relaxed)
                >= 1
            {
                overflowed = true;
                break;
            }
            tokio::time::sleep(StdDuration::from_millis(25)).await;
        }
        assert!(overflowed, "slow client queue never overflowed");
        let (code, reason) = read_until_close(&mut app).await;
        assert_eq!(code, 4408);
        assert_eq!(reason, "slow_client");
        handle.abort();
    }

    #[tokio::test]
    async fn app_receives_immediate_server_ping() {
        let (_state, token, addr, handle) = spawn_test_server(fast_limits()).await;
        let mut app = connect_ws(addr, &format!("/ws/app?token={token}"))
            .await
            .unwrap();
        let next = timeout(StdDuration::from_secs(2), app.next())
            .await
            .expect("timed out waiting for server ping")
            .expect("stream ended")
            .expect("ws error");
        assert!(
            matches!(next, TMessage::Ping(_)),
            "expected immediate Ping, got {next:?}"
        );
        handle.abort();
    }

    #[tokio::test]
    async fn oversized_frame_is_rejected_at_ws_layer() {
        let mut limits = fast_limits();
        limits.max_frame_bytes = 256;
        let (_state, token, addr, handle) = spawn_test_server(limits).await;
        let mut app = connect_ws(addr, &format!("/ws/app?token={token}"))
            .await
            .unwrap();
        let huge = format!(
            "{{\"type\":\"run.send_input\",\"ts\":\"{}\",\"data\":{{\"text\":\"{}\"}}}}",
            Utc::now().to_rfc3339(),
            "x".repeat(1_000)
        );
        let _ = app.send(TMessage::Text(huge.into())).await;
        let code = timeout(StdDuration::from_secs(2), async {
            loop {
                match app.next().await {
                    Some(Ok(TMessage::Close(Some(frame)))) => return Some(u16::from(frame.code)),
                    Some(Ok(TMessage::Close(None))) => return Some(0),
                    Some(Ok(_)) => continue,
                    _ => return None,
                }
            }
        })
        .await
        .expect("timed out waiting for oversized-frame close");
        assert!(
            code.is_none() || code == Some(1009) || code == Some(4408),
            "unexpected close code for oversized frame: {code:?}"
        );
        handle.abort();
    }

    #[tokio::test]
    async fn host_events_are_budgeted_before_persist() {
        let (state, _token, addr, handle) = spawn_test_server(fast_limits()).await;
        let mut host = connect_ws(addr, "/ws/host?host_id=host-budget&host_token=budget-token")
            .await
            .unwrap();
        send_json(
            &mut host,
            serde_json::json!({
                "type": "host.hello",
                "ts": Utc::now().to_rfc3339(),
                "data": {
                    "protocol_version": relay_protocol::PROTOCOL_VERSION,
                    "capabilities": ["rpc.run.start"]
                }
            }),
        )
        .await;
        for _ in 0..80 {
            if state.hosts_tx.read().await.is_online("host-budget") {
                break;
            }
            tokio::time::sleep(StdDuration::from_millis(25)).await;
        }
        send_json(
            &mut host,
            serde_json::json!({
                "type": "run.started",
                "ts": Utc::now().to_rfc3339(),
                "host_id": "host-budget",
                "run_id": "run-budget",
                "seq": 1,
                "data": {
                    "tool": "opencode",
                    "cwd": "/work",
                    "project": {
                        "root_path": "/work",
                        "name": "work",
                        "kind": "folder",
                        "git_remote": null,
                        "default_branch": null
                    }
                }
            }),
        )
        .await;
        send_json(
            &mut host,
            serde_json::json!({
                "type": "run.output",
                "ts": Utc::now().to_rfc3339(),
                "host_id": "host-budget",
                "run_id": "run-budget",
                "seq": 2,
                "data": {"stream": "stdout", "text": "x".repeat(70_000)}
            }),
        )
        .await;
        send_json(
            &mut host,
            serde_json::json!({
                "type": "tool.result",
                "ts": Utc::now().to_rfc3339(),
                "host_id": "host-budget",
                "run_id": "run-budget",
                "seq": 3,
                "data": {
                    "request_id": "req-budget-tool",
                    "tool": "rpc.fs.read",
                    "actor": "hostd",
                    "ok": true,
                    "duration_ms": 3,
                    "result": {"blob": "y".repeat(20_000)}
                }
            }),
        )
        .await;

        let mut output_row: Option<(String, String)> = None;
        for _ in 0..100 {
            if let Ok(Some(row)) = sqlx::query_as::<_, (Option<String>, Option<String>)>(
                "SELECT text, data_json FROM events WHERE run_id='run-budget' AND type='run.output' ORDER BY id DESC LIMIT 1",
            )
            .fetch_optional(&state.db)
            .await
            {
                if let (Some(text), Some(data_json)) = row {
                    output_row = Some((text, data_json));
                    break;
                }
            }
            tokio::time::sleep(StdDuration::from_millis(25)).await;
        }
        let (text, data_json) = output_row.expect("run.output was not persisted");
        assert_eq!(
            text.len(),
            relay_protocol::limits::RELAY_LIMITS.run_output_max_bytes
        );
        let parsed: JsonValue = serde_json::from_str(&data_json).unwrap();
        assert!(parsed["truncated_bytes"].as_u64().unwrap() > 0);

        let mut tool_json: Option<String> = None;
        for _ in 0..100 {
            if let Ok(Some(row)) = sqlx::query_scalar::<_, Option<String>>(
                "SELECT data_json FROM events WHERE run_id='run-budget' AND type='tool.result' ORDER BY id DESC LIMIT 1",
            )
            .fetch_optional(&state.db)
            .await
            {
                if let Some(data_json) = row {
                    tool_json = Some(data_json);
                    break;
                }
            }
            tokio::time::sleep(StdDuration::from_millis(25)).await;
        }
        let tool_json = tool_json.expect("tool.result was not persisted");
        let parsed_tool: JsonValue = serde_json::from_str(&tool_json).unwrap();
        assert!(
            tool_json.len() <= relay_protocol::limits::RELAY_LIMITS.structured_payload_max_bytes,
            "structured data_json length was {}",
            tool_json.len()
        );
        assert!(parsed_tool["truncated_bytes"].as_u64().unwrap() > 0);
        let _ = host.close(None).await;
        handle.abort();
    }
    fn hdr(k: &str, v: impl Into<String>) -> (String, String) {
        (k.to_string(), v.into())
    }

    async fn http_raw(
        addr: SocketAddr,
        method: &str,
        path: &str,
        headers: &[(String, String)],
        body: Option<&str>,
    ) -> (u16, String, String) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        if let Some(b) = body {
            req.push_str(&format!(
                "Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                b.len(),
                b
            ));
        } else {
            req.push_str("\r\n");
        }
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.unwrap();
        let text = String::from_utf8_lossy(&buf).to_string();
        let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
        let status = head
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        (status, head.to_string(), body.to_string())
    }

    fn set_cookie_lines(head: &str) -> Vec<String> {
        head.lines()
            .filter(|l| l.to_ascii_lowercase().starts_with("set-cookie:"))
            .map(|l| l.split_once(':').unwrap().1.trim().to_string())
            .collect()
    }

    fn cookie_pair(set_cookie: &str) -> String {
        set_cookie
            .split(';')
            .next()
            .unwrap()
            .trim()
            .trim_start_matches("set-cookie:")
            .trim()
            .to_string()
    }

    async fn create_test_session(state: &AppState) -> (String, String, String) {
        let id = format!("sess_{}", uuid::Uuid::new_v4().simple());
        let token = push::random_token();
        let now = Utc::now();
        let exp = now + RELAY_LIMITS.app_session_ttl();
        db::create_app_session(
            &state.db,
            &id,
            &sha256_hex(&token),
            &now.to_rfc3339(),
            &exp.to_rfc3339(),
        )
        .await
        .unwrap();
        let cookie = format!("relay_session={token}");
        (id, token, cookie)
    }

    async fn connect_ws_with_headers(
        addr: SocketAddr,
        path: &str,
        headers: &[(String, String)],
    ) -> Result<TestWs, tokio_tungstenite::tungstenite::Error> {
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        let mut req = format!("ws://{addr}{path}").into_client_request().unwrap();
        for (k, v) in headers {
            req.headers_mut().insert(
                tokio_tungstenite::tungstenite::http::HeaderName::from_bytes(k.as_bytes()).unwrap(),
                tokio_tungstenite::tungstenite::http::HeaderValue::from_str(v).unwrap(),
            );
        }
        tokio_tungstenite::connect_async(req)
            .await
            .map(|(ws, _)| ws)
    }

    fn test_password_hash(password: &str) -> String {
        use argon2::PasswordHasher as _;
        let salt = SaltString::generate(&mut OsRng);
        argon2::Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .unwrap()
            .to_string()
    }

    fn push_test_cfg() -> config::Config {
        let mut cfg = test_cfg();
        cfg.public_base_url = Some("https://relay.test".to_string());
        cfg.vapid_private_key = Some("IQ9Ur0ykXoHS9gzfYX0aBjy9lvdrjx_PFUXmie9YRcY".to_string());
        cfg.vapid_subject = "mailto:test@example.com".to_string();
        cfg.push_allow_insecure = true;
        cfg
    }

    async fn wait_for(mut pred: impl FnMut() -> bool) -> bool {
        for _ in 0..250 {
            if pred() {
                return true;
            }
            tokio::time::sleep(StdDuration::from_millis(20)).await;
        }
        false
    }
    async fn wait_for_host_online(state: &AppState, host_id: &str) -> bool {
        for _ in 0..250 {
            if state.hosts_tx.read().await.is_online(host_id) {
                return true;
            }
            tokio::time::sleep(StdDuration::from_millis(20)).await;
        }
        false
    }

    struct MockPush {
        addr: SocketAddr,
        seen: Arc<std::sync::Mutex<Vec<(String, String)>>>,
        handle: tokio::task::JoinHandle<()>,
    }

    async fn spawn_mock_push() -> MockPush {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(std::sync::Mutex::new(Vec::<(String, String)>::new()));
        let seen_loop = seen.clone();
        let handle = tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let seen = seen_loop.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 4096];
                    loop {
                        let n = match timeout(StdDuration::from_secs(2), sock.read(&mut tmp)).await
                        {
                            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => break,
                            Ok(Ok(n)) => n,
                        };
                        buf.extend_from_slice(&tmp[..n]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                            let content_length = head
                                .lines()
                                .find_map(|l| {
                                    let (k, v) = l.split_once(':')?;
                                    if k.eq_ignore_ascii_case("content-length") {
                                        v.trim().parse::<usize>().ok()
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or(0);
                            if buf.len() >= pos + 4 + content_length {
                                break;
                            }
                        }
                    }
                    let text = String::from_utf8_lossy(&buf).to_string();
                    let (head, _) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
                    let path = head
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("")
                        .to_string();
                    seen.lock().unwrap().push((path.clone(), head.to_string()));
                    let status = if path.contains("gone") {
                        "410 Gone"
                    } else if path.contains("missing") {
                        "404 Not Found"
                    } else if path.contains("fail") {
                        "500 Internal Server Error"
                    } else {
                        "201 Created"
                    };
                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.shutdown().await;
                });
            }
        });
        MockPush { addr, seen, handle }
    }

    #[tokio::test]
    async fn pairing_creates_cookie_session_and_logout_revokes_it() {
        let (state, token, addr, handle) = spawn_test_server(fast_limits()).await;
        let (status, _, body) = http_raw(
            addr,
            "POST",
            "/pair/start",
            &[hdr("Authorization", format!("Bearer {token}"))],
            None,
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let start: JsonValue = serde_json::from_str(&body).unwrap();
        let code = start["code"].as_str().unwrap().to_string();
        let url = start["url"].as_str().unwrap();
        assert!(url.contains("/#/pair?code="), "{url}");
        assert!(start["qr_svg"].as_str().unwrap().contains("<svg"));
        let expires_at = start["expires_at"].as_str().unwrap();
        assert!(chrono::DateTime::parse_from_rfc3339(expires_at).is_ok());

        let (status, head, body) = http_raw(
            addr,
            "POST",
            "/pair/complete",
            &[],
            Some(&serde_json::json!({ "code": code }).to_string()),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let cookies = set_cookie_lines(&head);
        let session_cookie = cookies
            .iter()
            .find(|c| c.starts_with("relay_session="))
            .expect("session cookie");
        assert!(session_cookie.contains("HttpOnly"));
        assert!(session_cookie.contains("SameSite=Lax"));
        assert!(session_cookie.contains("Max-Age=2592000"));
        let cookie = cookie_pair(session_cookie);
        let session_token = cookie.split_once('=').unwrap().1.to_string();

        // Replaying the one-time code must fail.
        let (status, _, _) = http_raw(
            addr,
            "POST",
            "/pair/complete",
            &[],
            Some(&serde_json::json!({ "code": start["code"] }).to_string()),
        )
        .await;
        assert_eq!(status, 401);

        // Expired code fails.
        db::create_pairing_code(
            &state.db,
            &sha256_hex("expired-code"),
            &(Utc::now() - Duration::seconds(600)).to_rfc3339(),
            &(Utc::now() - Duration::seconds(1)).to_rfc3339(),
        )
        .await
        .unwrap();
        let (status, _, _) = http_raw(
            addr,
            "POST",
            "/pair/complete",
            &[],
            Some(&serde_json::json!({ "code": "expired-code" }).to_string()),
        )
        .await;
        assert_eq!(status, 401);

        // Cookie and Bearer both authenticate HTTP and WS.
        let (status, _, body) = http_raw(
            addr,
            "GET",
            "/auth/session",
            &[hdr("Cookie", cookie.clone())],
            None,
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let session: JsonValue = serde_json::from_str(&body).unwrap();
        assert_eq!(session["authenticated"], true);
        assert_eq!(session["username"], "admin");
        let (status, _, _) = http_raw(
            addr,
            "GET",
            "/hosts",
            &[hdr("Cookie", cookie.clone())],
            None,
        )
        .await;
        assert_eq!(status, 200);
        let (status, _, _) = http_raw(
            addr,
            "GET",
            "/auth/session",
            &[hdr("Authorization", format!("Bearer {token}"))],
            None,
        )
        .await;
        assert_eq!(status, 200);
        let ws = connect_ws_with_headers(addr, "/ws/app", &[hdr("Cookie", cookie.clone())]).await;
        assert!(ws.is_ok(), "cookie WS auth failed: {ws:?}");
        let _ = ws.unwrap().close(None).await;
        let bad_ws =
            connect_ws_with_headers(addr, "/ws/app", &[hdr("Cookie", "relay_session=bad-token")])
                .await;
        assert!(bad_ws.is_err());

        // Subscription tied to the session is removed on logout.
        let session_row = db::find_valid_app_session_by_token_hash(
            &state.db,
            &sha256_hex(&session_token),
            &Utc::now().to_rfc3339(),
        )
        .await
        .unwrap()
        .unwrap();
        db::upsert_push_subscription(
            &state.db,
            "push-logout",
            &session_row.id,
            "https://push.test/logout",
            &"A".repeat(87),
            &"B".repeat(22),
            &Utc::now().to_rfc3339(),
        )
        .await
        .unwrap();
        let (status, head, _) = http_raw(
            addr,
            "POST",
            "/auth/logout",
            &[hdr("Cookie", cookie.clone())],
            None,
        )
        .await;
        assert_eq!(status, 204);
        assert!(
            set_cookie_lines(&head)
                .iter()
                .any(|c| c.contains("Max-Age=0"))
        );
        let (status, _, _) = http_raw(
            addr,
            "GET",
            "/auth/session",
            &[hdr("Cookie", cookie.clone())],
            None,
        )
        .await;
        assert_eq!(status, 401);
        let active = db::list_active_push_subscriptions(&state.db, &Utc::now().to_rfc3339())
            .await
            .unwrap();
        assert!(active.is_empty());
        let revoked_ws =
            connect_ws_with_headers(addr, "/ws/app", &[hdr("Cookie", cookie.clone())]).await;
        assert!(revoked_ws.is_err());
        handle.abort();
    }

    #[tokio::test]
    async fn login_sets_http_only_cookie_and_keeps_bearer_token() {
        let mut cfg = test_cfg();
        cfg.admin_password_hash = test_password_hash("secret");
        let (_state, _token, addr, handle) = spawn_test_server_with_cfg(fast_limits(), cfg).await;
        let (status, head, body) = http_raw(
            addr,
            "POST",
            "/auth/login",
            &[],
            Some(&serde_json::json!({"username":"admin","password":"secret"}).to_string()),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let login: JsonValue = serde_json::from_str(&body).unwrap();
        assert!(!login["access_token"].as_str().unwrap().is_empty());
        assert!(login["expires_at"].as_str().is_some());
        let cookies = set_cookie_lines(&head);
        let sc = cookies
            .iter()
            .find(|c| c.starts_with("relay_session="))
            .expect("login cookie");
        assert!(sc.contains("HttpOnly") && sc.contains("SameSite=Lax"));
        let cookie = cookie_pair(sc);
        let (status, _, body) =
            http_raw(addr, "GET", "/auth/session", &[hdr("Cookie", cookie)], None).await;
        assert_eq!(status, 200, "{body}");
        let (status, https_head, _) = http_raw(
            addr,
            "POST",
            "/auth/login",
            &[hdr("X-Forwarded-Proto", "https")],
            Some(&serde_json::json!({"username":"admin","password":"secret"}).to_string()),
        )
        .await;
        assert_eq!(status, 200);
        let secure_cookie = set_cookie_lines(&https_head)
            .into_iter()
            .find(|c| c.starts_with("relay_session="))
            .expect("https login cookie");
        assert!(secure_cookie.contains("Secure") && secure_cookie.contains("HttpOnly"));
        let (status, _, _) = http_raw(
            addr,
            "POST",
            "/auth/login",
            &[],
            Some(&serde_json::json!({"username":"admin","password":"wrong"}).to_string()),
        )
        .await;
        assert_eq!(status, 401);
        handle.abort();
    }

    #[tokio::test]
    async fn pair_complete_is_rate_limited() {
        let mut limits = fast_limits();
        limits.pre_auth_attempts_per_source_per_window = 1;
        let (_state, _token, addr, handle) = spawn_test_server(limits).await;
        let (status, _, _) = http_raw(
            addr,
            "POST",
            "/pair/complete",
            &[],
            Some(&serde_json::json!({"code":"invalid-code"}).to_string()),
        )
        .await;
        assert_eq!(status, 401);
        let (status, _, _) = http_raw(
            addr,
            "POST",
            "/pair/complete",
            &[],
            Some(&serde_json::json!({"code":"invalid-code"}).to_string()),
        )
        .await;
        assert_eq!(status, 429);
        handle.abort();
    }

    #[tokio::test]
    async fn push_config_subscribe_and_session_binding() {
        let (state, token, addr, handle) =
            spawn_test_server_with_cfg(fast_limits(), push_test_cfg()).await;
        let (status, _, body) = http_raw(addr, "GET", "/push/config", &[], None).await;
        assert_eq!(status, 200);
        let cfg: JsonValue = serde_json::from_str(&body).unwrap();
        assert_eq!(cfg["enabled"], true);
        assert_eq!(cfg["public_key"].as_str().unwrap().len(), 87);
        assert_eq!(cfg["subject"], "mailto:test@example.com");
        assert!(
            !body.contains("IQ9Ur0ykXoHS9gzfYX0aBjy9lvdrjx_PFUXmie9YRcY"),
            "private key leaked"
        );

        let (session_id, _token, cookie) = create_test_session(&state).await;
        let (other_session_id, _other_token, other_cookie) = create_test_session(&state).await;
        let sub_body = serde_json::json!({
            "endpoint": "https://push.test/sub-1",
            "keys": { "p256dh": "BGa4N1PI79lboMR_YrwCiCsgp35DRvedt7opHcf0yM3iOBTSoQYqQLwWxAfRKE6tsDnReWmhsImkhDF_DBdkNSU", "auth": "EvcWjEgzr4rbvhfi3yds0A" }
        })
        .to_string();

        // Bearer-only cannot bind a subscription; cookie session required.
        let (status, _, _) = http_raw(
            addr,
            "POST",
            "/push/subscribe",
            &[hdr("Authorization", format!("Bearer {token}"))],
            Some(&sub_body),
        )
        .await;
        assert_eq!(status, 401);
        let (status, _, _) = http_raw(
            addr,
            "POST",
            "/push/subscribe",
            &[hdr("Cookie", cookie.clone())],
            Some(&sub_body),
        )
        .await;
        assert_eq!(status, 200);
        let (status, _, _) = http_raw(
            addr,
            "POST",
            "/push/subscribe",
            &[hdr("Cookie", cookie.clone())],
            Some(
                &serde_json::json!({
                    "endpoint": "ftp://push.test/insecure",
                    "keys": { "p256dh": "A".repeat(87), "auth": "B".repeat(22) }
                })
                .to_string(),
            ),
        )
        .await;
        assert_eq!(status, 400);
        let (status, _, _) = http_raw(
            addr,
            "POST",
            "/push/subscribe",
            &[hdr("Cookie", cookie.clone())],
            Some(
                &serde_json::json!({
                    "endpoint": "https://push.test/sub-1",
                    "keys": { "p256dh": "short", "auth": "B".repeat(22) }
                })
                .to_string(),
            ),
        )
        .await;
        assert_eq!(status, 400);

        let active = db::list_active_push_subscriptions(&state.db, &Utc::now().to_rfc3339())
            .await
            .unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].app_session_id, session_id);
        assert_eq!(active[0].endpoint, "https://push.test/sub-1");

        // Another session cannot delete this endpoint.
        let (status, _, body) = http_raw(
            addr,
            "POST",
            "/push/unsubscribe",
            &[hdr("Cookie", other_cookie.clone())],
            Some(&serde_json::json!({"endpoint":"https://push.test/sub-1"}).to_string()),
        )
        .await;
        assert_eq!(status, 200);
        let resp: JsonValue = serde_json::from_str(&body).unwrap();
        assert_eq!(resp["deleted"], false);
        let (status, _, body) = http_raw(
            addr,
            "POST",
            "/push/unsubscribe",
            &[hdr("Cookie", cookie.clone())],
            Some(&serde_json::json!({"endpoint":"https://push.test/sub-1"}).to_string()),
        )
        .await;
        assert_eq!(status, 200);
        let resp: JsonValue = serde_json::from_str(&body).unwrap();
        assert_eq!(resp["deleted"], true);

        // Disabled config reports enabled=false without a public key.
        let (_state2, _token2, addr2, handle2) = spawn_test_server(fast_limits()).await;
        let (status, _, body) = http_raw(addr2, "GET", "/push/config", &[], None).await;
        assert_eq!(status, 200);
        let cfg: JsonValue = serde_json::from_str(&body).unwrap();
        assert_eq!(cfg["enabled"], false);
        assert!(cfg["public_key"].is_null());
        let _ = other_session_id;
        handle.abort();
        handle2.abort();
    }

    #[tokio::test]
    async fn host_triggers_push_coalesces_and_deletes_404_410_subscriptions() {
        let mock = spawn_mock_push().await;
        let mut limits = fast_limits();
        limits.push_coalesce_ms = 20;
        let (state, _token, addr, handle) =
            spawn_test_server_with_cfg(limits, push_test_cfg()).await;
        let (session_id, _session_token, _cookie) = create_test_session(&state).await;
        let keys = (
            "BGa4N1PI79lboMR_YrwCiCsgp35DRvedt7opHcf0yM3iOBTSoQYqQLwWxAfRKE6tsDnReWmhsImkhDF_DBdkNSU".to_string(),
            "EvcWjEgzr4rbvhfi3yds0A".to_string(),
        );
        for (id, ep) in [
            ("push-ok", format!("http://{}/ok", mock.addr)),
            ("push-missing", format!("http://{}/missing", mock.addr)),
            ("push-gone", format!("http://{}/gone", mock.addr)),
            ("push-fail", format!("http://{}/fail", mock.addr)),
        ] {
            db::upsert_push_subscription(
                &state.db,
                id,
                &session_id,
                &ep,
                &keys.0,
                &keys.1,
                &Utc::now().to_rfc3339(),
            )
            .await
            .unwrap();
        }

        let mut host = connect_ws(
            addr,
            &format!("/ws/host?host_id=host-push&host_token=push-tok"),
        )
        .await
        .unwrap();
        send_json(
            &mut host,
            serde_json::json!({
                "type": "host.hello",
                "ts": Utc::now().to_rfc3339(),
                "host_id": "host-push",
                "data": { "protocol_version": 1, "capabilities": ["rpc.run.start"] }
            }),
        )
        .await;
        assert!(wait_for_host_online(&state, "host-push").await);
        send_json(
            &mut host,
            serde_json::json!({
                "type": "run.started",
                "ts": Utc::now().to_rfc3339(),
                "host_id": "host-push",
                "run_id": "run-push",
                "seq": 1,
                "data": {
                    "tool": "opencode",
                    "cwd": "/work",
                    "project": {
                        "root_path": "/work",
                        "name": "work",
                        "kind": "folder",
                        "git_remote": null,
                        "default_branch": null
                    }
                }
            }),
        )
        .await;
        let now_ts = Utc::now().to_rfc3339();
        send_json(
            &mut host,
            serde_json::json!({
                "type": "run.permission_requested",
                "ts": now_ts,
                "host_id": "host-push",
                "run_id": "run-push",
                "seq": 2,
                "data": {
                    "request_id": "req-push",
                    "reason": "permission",
                    "prompt": "secret prompt should never be pushed",
                    "op_tool": "fs.write",
                    "op_args_summary": "/etc/secret"
                }
            }),
        )
        .await;
        send_json(
            &mut host,
            serde_json::json!({
                "type": "run.awaiting_input",
                "ts": now_ts,
                "host_id": "host-push",
                "run_id": "run-push",
                "seq": 3,
                "data": { "reason": "permission", "request_id": "req-push", "prompt": "secret" }
            }),
        )
        .await;
        assert!(
            wait_for(|| mock.seen.lock().unwrap().len() >= 4).await,
            "expected push requests, metrics={:?}",
            state.push.metrics()
        );
        let seen = mock.seen.lock().unwrap().clone();
        assert_eq!(
            seen.len(),
            4,
            "one flush per active subscription; got {seen:?}"
        );
        for (path, head) in &seen {
            assert!(
                matches!(path.as_str(), "/ok" | "/missing" | "/gone" | "/fail"),
                "unexpected path {path}"
            );
            let lower = head.to_ascii_lowercase();
            assert!(lower.contains("content-encoding: aes128gcm"), "{head}");
            assert!(lower.contains("authorization: vapid "), "{head}");
            assert!(
                !head.contains("secret prompt") && !head.contains("/etc/secret"),
                "secret leaked in push headers"
            );
        }
        let m = state.push.metrics();
        assert!(
            m.coalesced >= 1,
            "expected coalesced trigger counter, got {m:?}"
        );
        assert!(
            m.sent >= 1 && m.deleted >= 2 && m.failed >= 1,
            "metrics={m:?}"
        );

        let active = db::list_active_push_subscriptions(&state.db, &Utc::now().to_rfc3339())
            .await
            .unwrap();
        assert_eq!(active.len(), 2);
        let ok_sub = active
            .iter()
            .find(|s| s.endpoint.ends_with("/ok"))
            .expect("ok sub kept");
        let fail_sub = active
            .iter()
            .find(|s| s.endpoint.ends_with("/fail"))
            .expect("failed sub kept");
        assert!(ok_sub.last_success_at.is_some());
        assert!(fail_sub.last_success_at.is_none());

        // Stale/resolved approval is dropped on flush (run no longer awaiting).
        let before = mock.seen.lock().unwrap().len();
        let stale_m = state.push.metrics();
        send_json(
            &mut host,
            serde_json::json!({
                "type": "run.permission_requested",
                "ts": (Utc::now() - Duration::seconds(1000)).to_rfc3339(),
                "host_id": "host-push",
                "run_id": "run-push",
                "seq": 4,
                "data": { "request_id": "req-stale", "op_tool": "fs.write", "prompt": "stale" }
            }),
        )
        .await;
        // Stale approval trigger (older than 15 min TTL) is dropped on flush.
        assert!(wait_for(|| state.push.metrics().skipped_stale > stale_m.skipped_stale).await);
        assert_eq!(mock.seen.lock().unwrap().len(), before);

        // exit 0 never pushes; non-zero exit does.
        send_json(
            &mut host,
            serde_json::json!({
                "type": "run.exited",
                "ts": Utc::now().to_rfc3339(),
                "host_id": "host-push",
                "run_id": "run-push",
                "seq": 5,
                "data": { "exit_code": 0 }
            }),
        )
        .await;
        tokio::time::sleep(StdDuration::from_millis(80)).await;
        assert_eq!(mock.seen.lock().unwrap().len(), before);
        let sent_before_exit = state.push.metrics().sent;
        send_json(
            &mut host,
            serde_json::json!({
                "type": "run.exited",
                "ts": Utc::now().to_rfc3339(),
                "host_id": "host-push",
                "run_id": "run-push",
                "seq": 6,
                "data": { "exit_code": 2 }
            }),
        )
        .await;
        assert!(wait_for(|| mock.seen.lock().unwrap().len() == before + 2).await);
        assert_eq!(state.push.metrics().sent, sent_before_exit + 1);
        let _ = host.close(None).await;
        mock.handle.abort();
        handle.abort();
    }
}
