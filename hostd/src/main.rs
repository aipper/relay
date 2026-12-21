mod config;
mod context_report;
mod fs_git;
mod local_api;
mod opencode_serve;
mod pi_rpc;
mod provider_sessions;
mod run_manager;
mod runners;
mod spool;
mod tool_mode_cache;

use futures_util::{SinkExt, StreamExt};
use relay_protocol::{PermissionApproveData, PermissionDecision, WsEnvelope};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::{Mutex, broadcast, mpsc, oneshot};

use crate::config::Config;
use crate::run_manager::RunManager;
use crate::spool::Spool;
use serde_json::json;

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

fn rpc_requires_permission(rpc_type: &str) -> bool {
    matches!(rpc_type, "rpc.fs.write" | "rpc.bash")
}

const SUPPORTED_RPC: [&str; 20] = [
    "rpc.run.start",
    "rpc.projects.ensure",
    "rpc.fs.read",
    "rpc.fs.search",
    "rpc.fs.list",
    "rpc.fs.write",
    "rpc.git.status",
    "rpc.git.diff",
    "rpc.bash",
    "rpc.run.stop",
    "rpc.runs.list",
    "rpc.host.info",
    "rpc.host.doctor",
    "rpc.host.capabilities",
    "rpc.host.logs.tail",
    "rpc.host.set_default_model",
    "rpc.provider_sessions.list",
    "rpc.provider_sessions.search",
    "rpc.provider_sessions.resume",
    "rpc.handoff.write",
];

fn supported_rpc_list() -> Vec<String> {
    SUPPORTED_RPC.iter().map(|s| s.to_string()).collect()
}

fn build_host_hello() -> anyhow::Result<relay_protocol::HostHello> {
    let hello = relay_protocol::HostHello {
        protocol_version: relay_protocol::PROTOCOL_VERSION,
        capabilities: supported_rpc_list(),
    };
    hello.validate().map_err(anyhow::Error::msg)?;
    Ok(hello)
}

fn bound_outbound_message(
    msg: tokio_tungstenite::tungstenite::Message,
) -> tokio_tungstenite::tungstenite::Message {
    use tokio_tungstenite::tungstenite::Message;
    match msg {
        Message::Text(text) => {
            let Ok(mut env) = serde_json::from_str::<WsEnvelope>(&text) else {
                return Message::Text(text);
            };
            let _ = relay_protocol::payload::bound_envelope_payload(&mut env.data, &env.r#type);
            match serde_json::to_string(&env) {
                Ok(serialized) => Message::Text(serialized.into()),
                Err(_) => Message::Text(text),
            }
        }
        other => other,
    }
}

fn spool_prune_cutoff(now: chrono::DateTime<chrono::Utc>) -> String {
    (now - relay_protocol::limits::RELAY_LIMITS.spool_ttl()).to_rfc3339()
}

async fn handle_provider_sessions_resume(
    rm: &run_manager::RunManager,
    request_id: &str,
    data: &serde_json::Value,
) -> serde_json::Value {
    let fail = |err: String| {
        json!({
            "request_id": request_id,
            "ok": false,
            "rpc_type": "rpc.provider_sessions.resume",
            "error": err
        })
    };
    let get_str = |key: &str| {
        data.get(key)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    };
    let Some(thread_id) =
        get_str("thread_id").filter(|s| relay_protocol::scalars::is_valid_identifier(s))
    else {
        return fail("invalid_thread_id".to_string());
    };
    let Some(provider_session_id) =
        get_str("provider_session_id").filter(|s| relay_protocol::scalars::is_valid_identifier(s))
    else {
        return fail("invalid_provider_session_id".to_string());
    };
    let Some(project_id) =
        get_str("project_id").filter(|s| relay_protocol::scalars::is_valid_identifier(s))
    else {
        return fail("invalid_project_id".to_string());
    };
    let provider =
        match relay_protocol::normalize_provider(data.get("provider").and_then(|v| v.as_str())) {
            Ok(p) => p,
            Err(_) => return fail("invalid_provider".to_string()),
        };
    let Some(native_session_id) =
        get_str("native_session_id").filter(|s| relay_protocol::scalars::is_valid_identifier(s))
    else {
        return fail("invalid_native_session_id".to_string());
    };
    let locator_kind: relay_protocol::ProviderSessionLocatorKind = match data
        .get("locator_kind")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
    {
        Some(k) => k,
        None => return fail("invalid_locator_kind".to_string()),
    };
    let Some(locator) = get_str("locator") else {
        return fail("invalid_locator".to_string());
    };
    let Some(project_root) = get_str("project_root") else {
        return fail("invalid_project_root".to_string());
    };
    let model = get_str("model").filter(|s| !s.trim().is_empty());
    let initial_input = match data.get("initial_input") {
        None | Some(serde_json::Value::Null) => None,
        Some(v) => match serde_json::from_value::<relay_protocol::ThreadInitialInput>(v.clone()) {
            Ok(input) => {
                let as_req = relay_protocol::ThreadInputRequestData {
                    input_id: input.input_id.clone(),
                    actor: input.actor.clone(),
                    text: input.text.clone(),
                };
                if relay_protocol::validate_thread_input(&as_req).is_err() {
                    return fail("invalid_initial_input".to_string());
                }
                Some(input)
            }
            Err(_) => return fail("invalid_initial_input".to_string()),
        },
    };
    let desc = relay_protocol::ProviderSessionDescriptor {
        provider: provider.clone(),
        native_session_id,
        locator_kind,
        locator,
        title: None,
        cwd: None,
    };
    if let Err(field) = relay_protocol::validate_provider_session_descriptor(&desc) {
        return fail(format!("invalid_provider_session: {field}"));
    }
    let tool = provider.clone();
    let outcome = rm
        .start_run_with_options(run_manager::StartRunOptions {
            tool: tool.clone(),
            cmd: tool,
            cwd: Some(project_root),
            model,
            project_id: Some(project_id),
            thread_id: Some(thread_id),
            provider_session_id: Some(provider_session_id),
            provider_session: Some(desc),
            context_cleared: None,
            handoff_snapshot_path: None,
            initial_input,
        })
        .await;
    match outcome {
        Ok(info) => {
            tracing::info!(run_id = %info.run_id, "provider session resumed");
            json!({
                "request_id": request_id,
                "ok": true,
                "rpc_type": "rpc.provider_sessions.resume",
                "result": {
                    "run_id": info.run_id,
                    "thread_id": info.thread_id,
                    "provider_session_id": info.provider_session_id,
                    "provider_session": info.provider_session,
                }
            })
        }
        Err(err) => fail(err.to_string()),
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    // rustls 0.23 requires a process-level CryptoProvider for TLS.
    // tokio-tungstenite disables rustls default features, so we explicitly
    // install a provider to support `wss://` connections.
    let _ = rustls::crypto::ring::default_provider().install_default();

    let (cfg, cfg_path) = Config::from_env_and_file()?;
    if let Some(p) = cfg_path.as_ref() {
        tracing::info!(config_path=%p.display(), "loaded hostd config");
    }
    if cfg.host_token == "dev-token"
        && !cfg.server_base_url.contains("127.0.0.1")
        && !cfg.server_base_url.contains("localhost")
    {
        tracing::warn!(
            "HOST_TOKEN is using the default 'dev-token'; set it in ~/.config/abrelay/hostd.json or HOST_TOKEN for production use"
        );
    }
    tracing::info!(host_id=%cfg.host_id, server_base=%cfg.server_base_url, sock=%cfg.local_unix_socket, "hostd starting");

    let spool = Spool::new(cfg.spool_db_path.clone());
    tokio::task::spawn_blocking({
        let spool = spool.clone();
        move || spool.init()
    })
    .await??;

    // Periodic spool pruning (3 days).
    {
        let spool = spool.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
            loop {
                interval.tick().await;
                let cutoff = spool_prune_cutoff(chrono::Utc::now());
                let spool = spool.clone();
                let _ =
                    tokio::task::spawn_blocking(move || spool.prune_older_than_rfc3339(&cutoff))
                        .await;
            }
        });
    }

    let redactor = Arc::new(relay_protocol::redaction::Redactor::new(
        &cfg.redaction_extra_regex,
    )?);
    let (events_tx, _) = broadcast::channel::<WsEnvelope>(2048);
    let rm = RunManager::new(
        cfg.host_id.clone(),
        cfg.local_unix_socket.clone(),
        redactor,
        events_tx.clone(),
    );

    // Persist outgoing events to spool for offline replay.
    {
        let spool = spool.clone();
        let mut rx = events_tx.subscribe();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(mut env) => {
                        let _ = relay_protocol::payload::bound_envelope_payload(
                            &mut env.data,
                            &env.r#type,
                        );
                        if env.run_id.is_some() && env.seq.is_some() {
                            let spool = spool.clone();
                            let _ =
                                tokio::task::spawn_blocking(move || spool.insert_event(&env)).await;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
        });
    }

    let pending_tool_permissions: Arc<Mutex<HashMap<String, oneshot::Sender<bool>>>> =
        Arc::new(Mutex::new(HashMap::new()));

    // Local unix API server.
    let local = Arc::new(local_api::LocalState {
        rm: rm.clone(),
        pending_tool_permissions: pending_tool_permissions.clone(),
    });
    let local_app = local_api::router(local);
    let sock_path = cfg.local_unix_socket.clone();
    tokio::spawn(async move {
        let _ = std::fs::remove_file(&sock_path);
        if let Err(err) = serve_unix(sock_path, local_app).await {
            tracing::error!(error=%err, "local unix api stopped");
        }
    });

    // Outbound WS to central server.
    let mut ws_url = url::Url::parse(&format!(
        "{}/ws/host",
        cfg.server_base_url.trim_end_matches('/')
    ))?;
    ws_url
        .query_pairs_mut()
        .append_pair("host_id", &cfg.host_id)
        .append_pair("host_token", &cfg.host_token);

    loop {
        match connect_and_run(
            ws_url.clone(),
            cfg.clone(),
            rm.clone(),
            events_tx.subscribe(),
            spool.clone(),
            pending_tool_permissions.clone(),
        )
        .await
        {
            Ok(()) => tracing::warn!("server ws closed; retrying"),
            Err(err) => tracing::warn!(error=%err, "server ws disconnected; retrying"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }
}

async fn serve_unix(sock_path: String, app: axum::Router) -> anyhow::Result<()> {
    use hyper::server::conn::http1;
    use hyper_util::{rt::TokioIo, service::TowerToHyperService};

    // Ensure the parent directory exists; otherwise the bind will fail and the dev scripts
    // will keep waiting for a socket that never appears.
    let sock_path = std::path::PathBuf::from(sock_path);
    if let Some(parent) = sock_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let _ = std::fs::remove_file(&sock_path);
    let listener = tokio::net::UnixListener::bind(&sock_path)?;
    loop {
        let (stream, _) = listener.accept().await?;
        let service = TowerToHyperService::new(app.clone());
        tokio::spawn(async move {
            let io = TokioIo::new(stream);
            let _ = http1::Builder::new().serve_connection(io, service).await;
        });
    }
}

async fn connect_and_run(
    ws_url: url::Url,
    cfg: Config,
    rm: RunManager,
    mut events_rx: broadcast::Receiver<WsEnvelope>,
    spool: Spool,
    pending_tool_permissions: Arc<Mutex<HashMap<String, oneshot::Sender<bool>>>>,
) -> anyhow::Result<()> {
    let (ws, _) = tokio_tungstenite::connect_async(ws_url.to_string()).await?;
    tracing::info!("connected to server ws");

    let (ws_sender, mut ws_receiver) = ws.split();
    let (out_tx, mut out_rx) = mpsc::channel::<tokio_tungstenite::tungstenite::Message>(2048);
    let _send_task = tokio::spawn(async move {
        let mut ws_sender = ws_sender;
        while let Some(msg) = out_rx.recv().await {
            let msg = bound_outbound_message(msg);
            if ws_sender.send(msg).await.is_err() {
                break;
            }
        }
    });
    let mut heartbeat = tokio::time::interval(std::time::Duration::from_secs(10));

    async fn flush_spool(
        out_tx: &mpsc::Sender<tokio_tungstenite::tungstenite::Message>,
        spool: &Spool,
        limit: usize,
    ) -> anyhow::Result<()> {
        let pending = tokio::task::spawn_blocking({
            let spool = spool.clone();
            move || spool.pending_events(limit)
        })
        .await??;
        for env in pending {
            let text = serde_json::to_string(&env)?;
            out_tx
                .send(tokio_tungstenite::tungstenite::Message::Text(text.into()))
                .await
                .map_err(|_| anyhow::anyhow!("ws sender closed"))?;
        }
        Ok(())
    }

    // P2: host.hello MUST be the first frame on /ws/host, before spool replay,
    // heartbeats or events. Validate locally before sending.
    let hello = build_host_hello()?;
    let mut hello_env = WsEnvelope::new("host.hello", serde_json::to_value(&hello)?);
    hello_env.host_id = Some(cfg.host_id.clone());
    out_tx
        .send(tokio_tungstenite::tungstenite::Message::Text(
            serde_json::to_string(&hello_env)?.into(),
        ))
        .await
        .map_err(|_| anyhow::anyhow!("ws sender closed"))?;

    // Replay pending events first (best-effort).
    let _ = flush_spool(&out_tx, &spool, 10_000).await;

    let mut task_set = tokio::task::JoinSet::<()>::new();

    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                let msg = serde_json::to_string(&WsEnvelope::new("host.heartbeat", serde_json::json!({})))?;
                out_tx
                    .send(tokio_tungstenite::tungstenite::Message::Text(msg.into()))
                    .await
                    .map_err(|_| anyhow::anyhow!("ws sender closed"))?;
                // Periodically try to drain any remaining spool backlog.
                let _ = flush_spool(&out_tx, &spool, 500).await;
            }
            ev = events_rx.recv() => {
                match ev {
                    Ok(env) => {
                        let text = serde_json::to_string(&env)?;
                        out_tx
                            .send(tokio_tungstenite::tungstenite::Message::Text(text.into()))
                            .await
                            .map_err(|_| anyhow::anyhow!("ws sender closed"))?;
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
            res = task_set.join_next(), if task_set.len() > 0 => {
                if let Some(Err(err)) = res {
                    tracing::warn!(error=%err, "rpc task join error");
                }
            }
            incoming = ws_receiver.next() => {
                let Some(incoming) = incoming else { break; };
                let msg = incoming?;
                match msg {
                    tokio_tungstenite::tungstenite::Message::Text(text) => {
                        let Ok(env) = serde_json::from_str::<WsEnvelope>(&text) else { continue; };
                        if env.r#type == "rpc.projects.ensure" {
                            let request_id = env.data.get("request_id").and_then(|v| v.as_str()).unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }
                            let path = env.data.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let rpc_type = env.r#type.clone();
                            let request_id_task = request_id.to_string();
                            let out_tx_task = out_tx.clone();
                            task_set.spawn(async move {
                                let outcome = tokio::task::spawn_blocking(move || {
                                    crate::fs_git::resolve_project(&path)
                                })
                                .await;
                                let data = match outcome {
                                    Ok(Ok(project)) => json!({
                                        "request_id": request_id_task,
                                        "ok": true,
                                        "rpc_type": rpc_type,
                                        "result": project,
                                    }),
                                    Ok(Err((_, msg))) => json!({
                                        "request_id": request_id_task,
                                        "ok": false,
                                        "rpc_type": rpc_type,
                                        "error": msg,
                                    }),
                                    Err(e) => json!({
                                        "request_id": request_id_task,
                                        "ok": false,
                                        "rpc_type": rpc_type,
                                        "error": format!("project resolve task failed: {e}"),
                                    }),
                                };
                                let resp = WsEnvelope::new("rpc.response", data);
                                if let Ok(text) = serde_json::to_string(&resp) {
                                    let _ = out_tx_task
                                        .send(tokio_tungstenite::tungstenite::Message::Text(text.into()))
                                        .await;
                                }
                            });
                        } else if env.r#type == "rpc.host.info" || env.r#type == "rpc.host.doctor" {
                            let request_id = env
                                .data
                                .get("request_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }

                            let tool_status = |tool: &str| -> serde_json::Value {
                                let (env_var, default_bin) = match tool {
                                    "opencode" => ("RELAY_OPENCODE_BIN", "opencode"),
                                    "pi" => ("RELAY_PI_BIN", "pi"),
                                    _ => ("", tool),
                                };
                                let resolved = if env_var.is_empty() {
                                    default_bin.to_string()
                                } else {
                                    crate::runners::resolve_tool_bin(tool, env_var, default_bin)
                                };
                                let err = crate::runners::validate_bin_exists(&resolved, tool)
                                    .err()
                                    .map(|e| e.to_string());
                                if tool == "opencode" {
                                    let (models, default_model, models_error, models_note) = match crate::run_manager::opencode_structured_model_choices() {
                                        Ok((models, default_model, models_note)) => {
                                            (models, default_model, None::<String>, models_note)
                                        }
                                        Err(e) => (Vec::new(), None, Some(e.to_string()), None::<String>),
                                    };
                                    json!({
                                        "tool": tool,
                                        "bin": resolved,
                                        "ok": err.is_none(),
                                        "error": err,
                                        "models": models,
                                        "default_model": default_model,
                                        "models_error": models_error,
                                        "models_note": models_note,
                                    })
                                } else if tool == "pi" {
                                    let (models, default_model, models_error, models_note) = match crate::pi_rpc::pi_model_choices() {
                                        Ok((models, default_model)) => {
                                            (models, default_model, None::<String>, None::<String>)
                                        }
                                        Err(e) => (Vec::new(), None, Some(e.to_string()), None::<String>),
                                    };
                                    json!({
                                        "tool": tool,
                                        "bin": resolved,
                                        "ok": err.is_none(),
                                        "error": err,
                                        "models": models,
                                        "default_model": default_model,
                                        "models_error": models_error,
                                        "models_note": models_note,
                                    })
                                } else {
                                    json!({ "tool": tool, "bin": resolved, "ok": err.is_none(), "error": err })
                                }
                            };

                            let tools = ["opencode", "pi"]
                                .into_iter()
                                .map(tool_status)
                                .collect::<Vec<_>>();

                            let base = json!({
                                "host_id": rm.host_id_value(),
                                "pid": std::process::id(),
                                "os": std::env::consts::OS,
                                "arch": std::env::consts::ARCH,
                                "version": env!("CARGO_PKG_VERSION"),
                                "tools": tools
                            });

                            let result = if env.r#type == "rpc.host.info" {
                                base
                            } else {
                                let mut obj = base.as_object().cloned().unwrap_or_default();
                                obj.insert(
                                    "deps".to_string(),
                                    json!([
                                        { "name": "rg", "ok": crate::fs_git::has_cmd("rg") },
                                        { "name": "git", "ok": crate::fs_git::has_cmd("git") }
                                    ]),
                                );

                                let bin_map = std::env::var("HOME")
                                    .ok()
                                    .filter(|s| !s.trim().is_empty())
                                    .map(|home| format!("{}/.relay/bin-map.json", home.trim_end_matches('/')));
                                let bin_map_meta = bin_map.as_deref().and_then(|p| std::fs::metadata(p).ok());
                                let mut bm = serde_json::Map::new();
                                bm.insert("path".to_string(), json!(bin_map));
                                bm.insert("exists".to_string(), json!(bin_map_meta.is_some()));
                                #[cfg(unix)]
                                {
                                    use std::os::unix::fs::PermissionsExt;
                                    if let Some(meta) = bin_map_meta {
                                        let mode = meta.permissions().mode() & 0o777;
                                        bm.insert("mode".to_string(), json!(format!("{mode:o}")));
                                        bm.insert("ok".to_string(), json!((mode & 0o077) == 0));
                                    }
                                }
                                obj.insert("bin_map".to_string(), serde_json::Value::Object(bm));
                                serde_json::Value::Object(obj)
                            };

                            let resp = WsEnvelope::new(
                                "rpc.response",
                                json!({
                                    "request_id": request_id,
                                    "ok": true,
                                    "rpc_type": env.r#type,
                                    "result": result
                                }),
                            );
                            let _ = out_tx
                                .send(tokio_tungstenite::tungstenite::Message::Text(
                                    serde_json::to_string(&resp)?.into(),
                                ))
                                .await;
                        } else if env.r#type == "rpc.host.capabilities" {
                            let request_id = env
                                .data
                                .get("request_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }

                            let tools = ["opencode", "pi"]
                                .into_iter()
                                .map(|tool| {
                                    let (env_var, default_bin) = match tool {
                                        "opencode" => ("RELAY_OPENCODE_BIN", "opencode"),
                                        "pi" => ("RELAY_PI_BIN", "pi"),
                                        _ => ("", tool),
                                    };
                                    let resolved = crate::runners::resolve_tool_bin(tool, env_var, default_bin);
                                    let err = crate::runners::validate_bin_exists(&resolved, tool)
                                        .err()
                                        .map(|e| e.to_string());
                                    json!({ "tool": tool, "bin": resolved, "ok": err.is_none(), "error": err })
                                })
                                .collect::<Vec<_>>();

                            let result = json!({
                                "host_id": rm.host_id_value(),
                                "pid": std::process::id(),
                                "os": std::env::consts::OS,
                                "arch": std::env::consts::ARCH,
                                "version": env!("CARGO_PKG_VERSION"),
                                "server_base_url": cfg.server_base_url,
                                "local_unix_socket": cfg.local_unix_socket,
                                "spool_db_path": cfg.spool_db_path,
                                "log_path": cfg.log_path,
                                "supported_rpc": supported_rpc_list(),
                                "tools": tools,
                                "deps": [
                                    { "name": "rg", "ok": crate::fs_git::has_cmd("rg") },
                                    { "name": "git", "ok": crate::fs_git::has_cmd("git") }
                                ]
                            });

                            let resp = WsEnvelope::new(
                                "rpc.response",
                                json!({
                                    "request_id": request_id,
                                    "ok": true,
                                    "rpc_type": env.r#type,
                                    "result": result
                                }),
                            );
                            let _ = out_tx
                                .send(tokio_tungstenite::tungstenite::Message::Text(
                                    serde_json::to_string(&resp)?.into(),
                                ))
                                .await;
                        } else if env.r#type == "rpc.host.logs.tail" {
                            let request_id = env
                                .data
                                .get("request_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }
                            let lines = env
                                .data
                                .get("lines")
                                .and_then(|v| v.as_i64())
                                .unwrap_or(200)
                                .clamp(1, 2000) as usize;
                            let max_bytes = env
                                .data
                                .get("max_bytes")
                                .and_then(|v| v.as_i64())
                                .unwrap_or(200_000)
                                .clamp(1, 2_000_000) as usize;

                            let Some(path) = cfg.log_path.clone() else {
                                let resp = WsEnvelope::new(
                                    "rpc.response",
                                    json!({
                                        "request_id": request_id,
                                        "ok": false,
                                        "rpc_type": env.r#type,
                                        "error": "HOSTD_LOG_PATH is not set on this host"
                                    }),
                                );
                                let _ = out_tx
                                    .send(tokio_tungstenite::tungstenite::Message::Text(
                                        serde_json::to_string(&resp)?.into(),
                                    ))
                                    .await;
                                continue;
                            };

                            let read = std::fs::read(&path).map_err(|e| e.to_string());
                            let Ok(mut bytes) = read else {
                                let resp = WsEnvelope::new(
                                    "rpc.response",
                                    json!({
                                        "request_id": request_id,
                                        "ok": false,
                                        "rpc_type": env.r#type,
                                        "error": format!("failed to read log file: {path}")
                                    }),
                                );
                                let _ = out_tx
                                    .send(tokio_tungstenite::tungstenite::Message::Text(
                                        serde_json::to_string(&resp)?.into(),
                                    ))
                                    .await;
                                continue;
                            };
                            let truncated = bytes.len() > max_bytes;
                            if truncated {
                                bytes = bytes[bytes.len() - max_bytes..].to_vec();
                            }
                            let text = String::from_utf8_lossy(&bytes).to_string();
                            let mut parts = text.lines().collect::<Vec<_>>();
                            if parts.len() > lines {
                                parts = parts[parts.len() - lines..].to_vec();
                            }
                            let out_text = parts.join("\n");

                            let resp = WsEnvelope::new(
                                "rpc.response",
                                json!({
                                    "request_id": request_id,
                                    "ok": true,
                                    "rpc_type": env.r#type,
                                    "result": { "path": path, "text": out_text, "truncated": truncated }
                                }),
                            );
                            let _ = out_tx
                                .send(tokio_tungstenite::tungstenite::Message::Text(
                                    serde_json::to_string(&resp)?.into(),
                                ))
                                .await;
                        } else if env.r#type == "rpc.host.set_default_model" {
                            let request_id = env
                                .data
                                .get("request_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }
                            // Host-wide default model switch (WEB-078). No run_id:
                            // this is a host-level operation like rpc.host.info.
                            let new_model = env
                                .data
                                .get("new_default_model")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let tool = env
                                .data
                                .get("tool")
                                .and_then(|v| v.as_str())
                                .unwrap_or("opencode")
                                .to_string();
                            let rpc_type = env.r#type.clone();
                            let request_id_task = request_id.to_string();
                            let out_tx_task = out_tx.clone();
                            task_set.spawn(async move {
                                let outcome = tokio::task::spawn_blocking(move || {
                                    if tool == "pi" {
                                        let o = crate::pi_rpc::set_pi_default_model(&new_model)?;
                                        Ok::<_, anyhow::Error>((o.previous_model, o.new_model, o.backup_path, false))
                                    } else {
                                        let o = crate::run_manager::set_opencode_default_model(&new_model)?;
                                        Ok((o.previous_model, o.new_model, o.backup_path, true))
                                    }
                                })
                                .await;
                                let (ok, payload) = match outcome {
                                    Ok(Ok((previous_model, new_model, backup_path, is_opencode))) => {
                                        let backup_file = backup_path
                                            .file_name()
                                            .and_then(|n| n.to_str())
                                            .unwrap_or("")
                                            .to_string();
                                        // OpenCode config changed: restart serve so the new
                                        // default takes effect (serve never hot-reloads
                                        // opencode.json). Pi reads settings per process.
                                        let (restarted, restart_error) = if is_opencode {
                                            match crate::opencode_serve::global().restart().await {
                                                Ok(r) => (r, None),
                                                Err(e) => (false, Some(format!("{e:#}"))),
                                            }
                                        } else {
                                            (false, None)
                                        };
                                        tracing::info!(
                                            request_id = %request_id_task,
                                            backup_file = %backup_file,
                                            serve_restarted = restarted,
                                            "host default model updated"
                                        );
                                        (
                                            true,
                                            json!({
                                                "result": json!({
                                                    "previous_default_model": previous_model,
                                                    "new_default_model": new_model,
                                                    "backup_file": backup_file,
                                                    "serve_restarted": restarted,
                                                    "serve_restart_error": restart_error,
                                                }),
                                            }),
                                        )
                                    }
                                    Ok(Err(e)) => {
                                        tracing::warn!(
                                            request_id = %request_id_task,
                                            error = %format!("{e:#}"),
                                            "host default model update rejected"
                                        );
                                        (false, json!({ "error": format!("{e:#}") }))
                                    }
                                    Err(e) => {
                                        tracing::warn!(
                                            request_id = %request_id_task,
                                            error = %e,
                                            "host default model update task failed"
                                        );
                                        (false, json!({ "error": "internal error" }))
                                    }
                                };

                                let mut resp_data = json!({
                                    "request_id": request_id_task,
                                    "ok": ok,
                                    "rpc_type": rpc_type,
                                });
                                if let Some(map) = resp_data.as_object_mut()
                                    && let Some(obj) = payload.as_object()
                                {
                                    for (k, v) in obj {
                                        map.insert(k.clone(), v.clone());
                                    }
                                }
                                let resp = WsEnvelope::new("rpc.response", resp_data);
                                if let Ok(text) = serde_json::to_string(&resp) {
                                    let _ = out_tx_task
                                        .send(tokio_tungstenite::tungstenite::Message::Text(
                                            text.into(),
                                        ))
                                        .await;
                                }
                            });
                        } else if env.r#type == "run.ack" {
                            let run_id = env
                                .data
                                .get("run_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let last_seq = env.data.get("last_seq").and_then(|v| v.as_i64()).unwrap_or(0);
                            if !run_id.is_empty() && last_seq > 0 {
                                let spool = spool.clone();
                                let _ = tokio::task::spawn_blocking(move || spool.apply_ack(&run_id, last_seq)).await;
                            }
                            // After ack, attempt to flush more pending data.
                            let _ = flush_spool(&out_tx, &spool, 500).await;
                        } else if env.r#type == "run.send_input" {
                            let Some(run_id) = env.run_id.as_deref() else { continue; };
                            let actor = env.data.get("actor").and_then(|v| v.as_str()).unwrap_or("web");
                            let input_id = env.data.get("input_id").and_then(|v| v.as_str()).unwrap_or("unknown");
                            let text = env.data.get("text").and_then(|v| v.as_str()).unwrap_or("");
                            let _ = rm.send_input(run_id, actor, input_id, text).await;
                        } else if env.r#type == "run.send_stdin" {
                            let Some(run_id) = env.run_id.as_deref() else { continue; };
                            let actor = env.data.get("actor").and_then(|v| v.as_str()).unwrap_or("web");
                            let text = env.data.get("text").and_then(|v| v.as_str()).unwrap_or("");
                            if !text.is_empty() {
                                let _ = rm.write_stdin_bytes(run_id, actor, text.as_bytes()).await;
                            }
                        } else if env.r#type == "run.resize" {
                            let Some(run_id) = env.run_id.as_deref() else { continue; };
                            let cols = env.data.get("cols").and_then(|v| v.as_u64()).unwrap_or(80) as u16;
                            let rows = env.data.get("rows").and_then(|v| v.as_u64()).unwrap_or(24) as u16;
                            let _ = rm.resize_run(run_id, cols, rows).await;
                        } else if env.r#type == "run.permission.approve" || env.r#type == "run.permission.deny" {
                            let Some(run_id) = env.run_id.as_deref() else { continue; };
                            let parsed = serde_json::from_value::<PermissionApproveData>(env.data.clone()).ok();
                            let actor = parsed
                                .as_ref()
                                .and_then(|p| p.actor.as_deref())
                                .or_else(|| env.data.get("actor").and_then(|v| v.as_str()))
                                .unwrap_or("web");
                            let request_id = parsed
                                .as_ref()
                                .map(|p| p.request_id.as_str())
                                .or_else(|| env.data.get("request_id").and_then(|v| v.as_str()))
                                .unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }
                            let selected_action_id = parsed
                                .as_ref()
                                .and_then(|p| p.selected_action_id.as_deref())
                                .or_else(|| {
                                    env.data
                                        .get("selected_action_id")
                                        .and_then(|v| v.as_str())
                                })
                                .map(|s| s.to_string());

                            let decision = parsed.as_ref().and_then(|p| p.decision);
                            let allow_tools = parsed
                                .as_ref()
                                .and_then(|p| p.allow_tools.clone())
                                .or_else(|| {
                                    env.data
                                        .get("allow_tools")
                                        .and_then(|v| v.as_array())
                                        .map(|arr| {
                                            arr.iter()
                                                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                                .collect::<Vec<_>>()
                                        })
                                })
                                .unwrap_or_default();
                            let approved = match decision {
                                Some(PermissionDecision::Approve | PermissionDecision::ApproveForSession) => true,
                                Some(PermissionDecision::Deny | PermissionDecision::Abort) => false,
                                None => env.r#type == "run.permission.approve",
                            };

                            if matches!(decision, Some(PermissionDecision::ApproveForSession)) && !allow_tools.is_empty() {
                                let _ = rm.add_session_allow_tools(run_id, &allow_tools).await;
                            }
                            let key = format!("{run_id}:{request_id}");
                            let tx = {
                                let mut map = pending_tool_permissions.lock().await;
                                map.remove(&key)
                            };
                            if let Some(tx) = tx {
                                let _ = tx.send(approved);
                            } else {
                                let decision_str = match decision {
                                    Some(PermissionDecision::Approve | PermissionDecision::ApproveForSession) => "approve",
                                    Some(PermissionDecision::Deny) => "deny",
                                    Some(PermissionDecision::Abort) => "deny",
                                    None => {
                                        if approved { "approve" } else { "deny" }
                                    }
                                };
                                let _ = rm
                                    .decide_permission_with_action(
                                        run_id,
                                        actor,
                                        request_id,
                                        decision_str,
                                        selected_action_id.as_deref(),
                                    )
                                    .await;
                            }
                        } else if env.r#type == "run.stop" {
                            let Some(run_id) = env.run_id.as_deref() else { continue; };
                            let signal = env.data.get("signal").and_then(|v| v.as_str()).unwrap_or("term");
                            let _ = rm.stop_run(run_id, signal).await;
                        } else if env.r#type == "rpc.run.start" {
                            let request_id = env.data.get("request_id").and_then(|v| v.as_str()).unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }
                            let tool = env.data.get("tool").and_then(|v| v.as_str()).unwrap_or("opencode").to_string();
                            let cmd = env
                                .data
                                .get("cmd")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string())
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or_else(|| tool.clone());

                            let cwd = env.data.get("cwd").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let model = env
                                .data
                                .get("model")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string())
                                .filter(|s| !s.trim().is_empty());
                            let project_id = env
                                .data
                                .get("project_id")
                                .and_then(|v| v.as_str())
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty());
                            let ext = match run_manager::parse_run_start_extensions(&env.data) {
                                Ok(ext) => ext,
                                Err(err) => {
                                    let resp = WsEnvelope::new(
                                        "rpc.response",
                                        json!({
                                            "request_id": request_id,
                                            "ok": false,
                                            "rpc_type": "rpc.run.start",
                                            "error": err.to_string()
                                        }),
                                    );
                                    let _ = out_tx
                                        .send(tokio_tungstenite::tungstenite::Message::Text(
                                            serde_json::to_string(&resp)?.into(),
                                        ))
                                        .await;
                                    continue;
                                }
                            };
                            let started = match rm
                                .start_run_with_options(run_manager::StartRunOptions {
                                    tool,
                                    cmd,
                                    cwd,
                                    model,
                                    project_id,
                                    thread_id: ext.thread_id,
                                    provider_session_id: ext.provider_session_id,
                                    provider_session: ext.provider_session,
                                    context_cleared: ext.context_cleared,
                                    handoff_snapshot_path: ext.handoff_snapshot_path,
                                    initial_input: ext.initial_input,
                                })
                                .await
                            {
                                Ok(info) => info,
                                Err(err) => {
                                    let resp = WsEnvelope::new(
                                        "rpc.response",
                                        json!({
                                            "request_id": request_id,
                                            "ok": false,
                                            "rpc_type": "rpc.run.start",
                                            "error": err.to_string()
                                        }),
                                    );
                                    let _ = out_tx
                                        .send(tokio_tungstenite::tungstenite::Message::Text(
                                            serde_json::to_string(&resp)?.into(),
                                        ))
                                        .await;
                                    continue;
                                }
                            };

                            let mut result = json!({ "run_id": started.run_id });
                            if let Some(obj) = result.as_object_mut() {
                                if let Some(ts) = started.thread_id.as_deref() {
                                    obj.insert("thread_id".to_string(), json!(ts));
                                }
                                if let Some(psid) = started.provider_session_id.as_deref() {
                                    obj.insert("provider_session_id".to_string(), json!(psid));
                                }
                                if let Some(ps) = started.provider_session.clone() {
                                    obj.insert("provider_session".to_string(), ps);
                                }
                            }
                            let mut resp = WsEnvelope::new(
                                "rpc.response",
                                json!({
                                    "request_id": request_id,
                                    "ok": true,
                                    "rpc_type": "rpc.run.start",
                                    "result": result
                                }),
                            );
                            resp.run_id = Some(started.run_id.clone());
                            let _ = out_tx
                                .send(tokio_tungstenite::tungstenite::Message::Text(
                                    serde_json::to_string(&resp)?.into(),
                                ))
                                .await;
                        } else if env.r#type == "rpc.provider_sessions.list"
                            || env.r#type == "rpc.provider_sessions.search"
                        {
                            let request_id = env
                                .data
                                .get("request_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }
                            let rpc_type = env.r#type.clone();
                            let is_search = rpc_type == "rpc.provider_sessions.search";
                            let provider = match relay_protocol::normalize_provider(
                                env.data.get("provider").and_then(|v| v.as_str()),
                            ) {
                                Ok(p) => p,
                                Err(_) => {
                                    let resp = WsEnvelope::new(
                                        "rpc.response",
                                        json!({
                                            "request_id": request_id,
                                            "ok": false,
                                            "rpc_type": rpc_type,
                                            "error": "invalid_provider"
                                        }),
                                    );
                                    let _ = out_tx
                                        .send(tokio_tungstenite::tungstenite::Message::Text(
                                            serde_json::to_string(&resp)?.into(),
                                        ))
                                        .await;
                                    continue;
                                }
                            };
                            let query: Option<String> = if is_search {
                                match env.data.get("query").and_then(|v| v.as_str()) {
                                    Some(q)
                                        if relay_protocol::validate_provider_query(q, true, "query")
                                            .is_ok() =>
                                    {
                                        Some(q.to_string())
                                    }
                                    _ => {
                                        let resp = WsEnvelope::new("rpc.response", json!({
                                            "request_id": request_id,
                                            "ok": false,
                                            "rpc_type": rpc_type,
                                            "error": "invalid_query"
                                        }));
                                        let _ = out_tx.send(tokio_tungstenite::tungstenite::Message::Text(serde_json::to_string(&resp)?.into())).await;
                                        continue;
                                    }
                                }
                            } else {
                                match env.data.get("q") {
                                    None | Some(serde_json::Value::Null) => None,
                                    Some(serde_json::Value::String(q))
                                        if relay_protocol::validate_provider_query(&q, false, "q").is_ok() =>
                                    {
                                        Some(q.clone())
                                    }
                                    _ => {
                                        let resp = WsEnvelope::new("rpc.response", json!({
                                            "request_id": request_id,
                                            "ok": false,
                                            "rpc_type": rpc_type,
                                            "error": "invalid_query"
                                        }));
                                        let _ = out_tx.send(tokio_tungstenite::tungstenite::Message::Text(serde_json::to_string(&resp)?.into())).await;
                                        continue;
                                    }
                                }
                            };
                            let limit = relay_protocol::clamp_provider_sessions_limit(
                                env.data
                                    .get("limit")
                                    .and_then(|v| v.as_u64())
                                    .map(|v| v as u32),
                            ) as usize;
                            let outcome = provider_sessions::scan_provider_sessions(
                                &provider,
                                query.as_deref(),
                                limit,
                            )
                            .await;
                            let (ok, data) = match outcome {
                                Ok((candidates, truncated)) => {
                                    tracing::info!(
                                        rpc_type = %rpc_type,
                                        provider = %provider,
                                        returned = candidates.len(),
                                        "provider session scan"
                                    );
                                    (
                                        true,
                                        json!({
                                            "provider_sessions": candidates,
                                            "truncated": truncated
                                        }),
                                    )
                                }
                                Err(err) => {
                                    tracing::warn!(
                                        rpc_type = %rpc_type,
                                        provider = %provider,
                                        error = %err,
                                        "provider session scan failed"
                                    );
                                    (false, json!({ "error": err }))
                                }
                            };
                            let mut resp_data = json!({
                                "request_id": request_id,
                                "ok": ok,
                                "rpc_type": rpc_type,
                            });
                            if let (Some(map), Some(obj)) = (resp_data.as_object_mut(), data.as_object()) {
                                for (k, v) in obj {
                                    map.insert(k.clone(), v.clone());
                                }
                            }
                            let resp = WsEnvelope::new("rpc.response", resp_data);
                            let _ = out_tx
                                .send(tokio_tungstenite::tungstenite::Message::Text(
                                    serde_json::to_string(&resp)?.into(),
                                ))
                                .await;
                        } else if env.r#type == "rpc.handoff.write" {
                            let request_id = env
                                .data
                                .get("request_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }
                            let snapshot_id = env
                                .data
                                .get("snapshot_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let content = env
                                .data
                                .get("content")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let outcome = tokio::task::spawn_blocking(move || {
                                provider_sessions::write_handoff_snapshot(&snapshot_id, &content)
                            })
                            .await
                            .map_err(|_| "handoff_write_failed")
                            .and_then(|r| r);
                            let resp_data = match outcome {
                                Ok(out) => {
                                    tracing::info!(bytes = out.bytes, "handoff snapshot written");
                                    json!({
                                        "request_id": request_id,
                                        "ok": true,
                                        "rpc_type": "rpc.handoff.write",
                                        "result": {
                                            "snapshot_id": out.snapshot_id,
                                            "absolute_path": out.absolute_path,
                                            "bytes": out.bytes,
                                        }
                                    })
                                }
                                Err(err) => json!({
                                    "request_id": request_id,
                                    "ok": false,
                                    "rpc_type": "rpc.handoff.write",
                                    "error": err,
                                }),
                            };
                            let resp = WsEnvelope::new("rpc.response", resp_data);
                            let _ = out_tx
                                .send(tokio_tungstenite::tungstenite::Message::Text(
                                    serde_json::to_string(&resp)?.into(),
                                ))
                                .await;
                        } else if env.r#type == "rpc.provider_sessions.resume" {
                            let request_id = env
                                .data
                                .get("request_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }
                            let resp_data = handle_provider_sessions_resume(&rm, request_id, &env.data).await;
                            let resp = WsEnvelope::new("rpc.response", resp_data);
                            let _ = out_tx
                                .send(tokio_tungstenite::tungstenite::Message::Text(
                                    serde_json::to_string(&resp)?.into(),
                                ))
                                .await;
                        } else if env.r#type.starts_with("rpc.") {
                            let Some(run_id) = env.run_id.as_deref() else { continue; };
                            let request_id = env.data.get("request_id").and_then(|v| v.as_str()).unwrap_or("");
                            if request_id.is_empty() {
                                continue;
                            }

                            let cwd = match rm.get_run_cwd(run_id).await {
                                Ok(c) => c,
                                Err(err) => {
                                    let mut resp = WsEnvelope::new(
                                        "rpc.response",
                                        json!({
                                            "request_id": request_id,
                                            "ok": false,
                                            "rpc_type": env.r#type,
                                            "error": err.to_string()
                                        }),
                                    );
                                    resp.run_id = Some(run_id.to_string());
                                    let _ = out_tx
                                        .send(tokio_tungstenite::tungstenite::Message::Text(
                                            serde_json::to_string(&resp)?.into(),
                                        ))
                                        .await;
                                    continue;
                                }
                            };

                            let actor = env
                                .data
                                .get("actor")
                                .and_then(|v| v.as_str())
                                .unwrap_or("web");
                            let rpc_type = env.r#type.clone();
                            let rpc_type_for_exec = rpc_type.clone();
                            let data = env.data.clone();
                            let started = std::time::Instant::now();

                            let args_for_event = match rpc_type_for_exec.as_str() {
                                "rpc.fs.write" => {
                                    let path = data.get("path").and_then(|v| v.as_str()).unwrap_or("");
                                    let content = data.get("content").and_then(|v| v.as_str()).unwrap_or("");
                                    let bytes = content.as_bytes().len() as i64;
                                    let preview_limit = 2000;
                                    let preview_raw = truncate_chars(content, preview_limit);
                                    let preview_redacted = rm.redact_string(&preview_raw);
                                    let content_truncated = content.chars().count() > preview_limit;
                                    json!({
                                        "path": path,
                                        "bytes": bytes,
                                        "content_preview": preview_redacted,
                                        "content_truncated": content_truncated
                                    })
                                }
                                "rpc.bash" => {
                                    let cmd = data.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
                                    json!({ "cmd": rm.redact_string(cmd) })
                                }
                                _ => rm.redact_json_value(&data),
                            };

                            let _ = rm
                                .emit_run_event(
                                    run_id,
                                    "tool.call",
                                    json!({
                                        "request_id": request_id,
                                        "tool": rpc_type.clone(),
                                        "actor": actor,
                                        "args": args_for_event.clone()
                                    }),
                                )
                                .await;

                            if rpc_requires_permission(rpc_type_for_exec.as_str()) {
                                let (op_tool, op_args, op_args_summary) = match rpc_type_for_exec.as_str() {
                                    "rpc.fs.write" => {
                                        let path = data.get("path").and_then(|v| v.as_str()).unwrap_or("");
                                        let content = data.get("content").and_then(|v| v.as_str()).unwrap_or("");
                                        let bytes = content.as_bytes().len() as i64;
                                        let summary = truncate_chars(&format!("path={path} bytes={bytes}"), 80);
                                        (rpc_type_for_exec.as_str(), args_for_event.clone(), summary)
                                    }
                                    "rpc.bash" => {
                                        let cmd = data.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
                                        let cmd = rm.redact_string(cmd);
                                        let summary = truncate_chars(&format!("cmd={cmd}"), 80);
                                        ("bash", json!({ "cmd": cmd }), summary)
                                    }
                                    _ => {
                                        let summary = truncate_chars(&serde_json::to_string(&args_for_event).unwrap_or_default(), 80);
                                        (rpc_type_for_exec.as_str(), args_for_event.clone(), summary)
                                    }
                                };

                                let auto_approved = rm.is_tool_allowlisted(run_id, op_tool).await;
                                let permission_rx = if auto_approved {
                                    None
                                } else {
                                    let (tx, rx) = oneshot::channel::<bool>();
                                    let key = format!("{run_id}:{request_id}");
                                    {
                                        let mut map = pending_tool_permissions.lock().await;
                                        map.insert(key.clone(), tx);
                                    }

                                    let prompt = if op_args_summary.trim().is_empty() {
                                        format!("需要审批：{op_tool}")
                                    } else {
                                        format!("需要审批：{op_tool} {op_args_summary}")
                                    };
                                    let _ = rm
                                        .emit_run_event(
                                            run_id,
                                            "run.permission_requested",
                                            json!({
                                                "request_id": request_id,
                                                "reason": "permission",
                                                "prompt": prompt,
                                                "op_tool": op_tool,
                                                "op_args": op_args,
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

                                    Some(rx)
                                };

                                let rm_task = rm.clone();
                                let out_tx_task = out_tx.clone();
                                let run_id_task = run_id.to_string();
                                let request_id_task = request_id.to_string();
                                let actor_task = actor.to_string();
                                let rpc_type_task = rpc_type.clone();
                                let rpc_type_for_exec_task = rpc_type_for_exec.clone();
                                let data_task = data.clone();
                                let cwd_task = cwd.clone();

                                task_set.spawn(async move {
                                    let approved = match permission_rx {
                                        Some(rx) => rx.await.unwrap_or(false),
                                        None => true,
                                    };

                                    let (ok, payload) = if !approved {
                                        (false, json!({ "error": "denied" }))
                                    } else {
                                        let exec_started = std::time::Instant::now();
                                        let result = tokio::task::spawn_blocking(move || {
                                            match rpc_type_for_exec_task.as_str() {
                                                "rpc.fs.write" => {
                                                    let path = data_task.get("path").and_then(|v| v.as_str()).unwrap_or("");
                                                    let content = data_task.get("content").and_then(|v| v.as_str()).unwrap_or("");
                                                    let (bytes_written, truncated) = crate::fs_git::write_utf8_file(&cwd_task, path, content, 1024 * 1024)?;
                                                    Ok(json!({ "path": path, "bytes_written": bytes_written, "truncated": truncated }))
                                                }
                                                "rpc.bash" => {
                                                    let cmd = data_task.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
                                                    let (stdout, stderr, exit_code, truncated) =
                                                        crate::fs_git::bash_exec(&cwd_task, cmd, 200_000, 200_000)?;
                                                    Ok(json!({ "stdout": stdout, "stderr": stderr, "exit_code": exit_code, "truncated": truncated }))
                                                }
                                                _ => Err((axum::http::StatusCode::NOT_IMPLEMENTED, "unknown rpc type".into())),
                                            }
                                        })
                                        .await
                                        .map_err(|e| (axum::http::StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));

                                        match result {
                                            Ok(Ok(v)) => (true, json!({ "result": v, "duration_ms": exec_started.elapsed().as_millis() as i64 })),
                                            Ok(Err((_, msg))) => (false, json!({ "error": msg, "duration_ms": exec_started.elapsed().as_millis() as i64 })),
                                            Err((_, msg)) => (false, json!({ "error": msg, "duration_ms": exec_started.elapsed().as_millis() as i64 })),
                                        }
                                    };

                                    let duration_ms = payload.get("duration_ms").and_then(|v| v.as_i64()).unwrap_or(0);
                                    let result_value = payload.get("result").cloned().unwrap_or(serde_json::Value::Null);
                                    let error_value = payload.get("error").cloned().unwrap_or(serde_json::Value::Null);
                                    let request_id_for_event = request_id_task.clone();
                                    let rpc_type_for_event = rpc_type_task.clone();
                                    let actor_for_event = actor_task.clone();
                                    let result_for_event = result_value.clone();
                                    let error_for_event = error_value.clone();
                                    let _ = rm_task
                                        .emit_run_event(
                                            &run_id_task,
                                            "tool.result",
                                            json!({
                                                "request_id": request_id_for_event,
                                                "tool": rpc_type_for_event,
                                                "actor": actor_for_event,
                                                "ok": ok,
                                                "duration_ms": duration_ms,
                                                "result": result_for_event,
                                                "error": error_for_event
                                            }),
                                        )
                                        .await;

                                    let mut resp_data = json!({
                                        "request_id": request_id_task,
                                        "ok": ok,
                                        "rpc_type": rpc_type_task,
                                    });
                                    if ok {
                                        resp_data["result"] = result_value;
                                    } else {
                                        resp_data["error"] = error_value;
                                    }
                                    let mut resp = WsEnvelope::new("rpc.response", resp_data);
                                    resp.run_id = Some(run_id_task);
                                    if let Ok(text) = serde_json::to_string(&resp) {
                                        let _ = out_tx_task
                                            .send(tokio_tungstenite::tungstenite::Message::Text(text.into()))
                                            .await;
                                    }
                                });

                                continue;
                            }

                            let result = if rpc_type_for_exec == "rpc.run.stop" {
                                let signal = data.get("signal").and_then(|v| v.as_str()).unwrap_or("term");
                                match rm.stop_run(run_id, signal).await {
                                    Ok(()) => Ok(Ok(json!({ "signal": signal }))),
                                    Err(err) => Ok(Err((axum::http::StatusCode::BAD_REQUEST, err.to_string()))),
                                }
                            } else if rpc_type_for_exec == "rpc.runs.list" {
                                let runs = rm.list_runs().await;
                                Ok(Ok(json!({ "runs": runs })))
                            } else {
                                tokio::task::spawn_blocking(move || match rpc_type_for_exec.as_str() {
                                    "rpc.fs.read" => {
                                        let path = data.get("path").and_then(|v| v.as_str()).unwrap_or("");
                                        let (content, truncated) =
                                            crate::fs_git::read_utf8_file(&cwd, path, 1024 * 1024)?;
                                        Ok(json!({ "path": path, "content": content, "truncated": truncated }))
                                    }
                                    "rpc.fs.search" => {
                                        let q = data.get("q").and_then(|v| v.as_str()).unwrap_or("");
                                        let (rows, truncated) = crate::fs_git::rg_search(&cwd, q, 200)?;
                                        let matches = rows
                                            .into_iter()
                                            .map(|(path, line, column, text)| {
                                                json!({ "path": path, "line": line, "column": column, "text": text })
                                            })
                                            .collect::<Vec<_>>();
                                        Ok(json!({ "matches": matches, "truncated": truncated }))
                                    }
                                    "rpc.fs.list" => {
                                        let path = data.get("path").and_then(|v| v.as_str()).unwrap_or(".");
                                        let (rows, truncated) = crate::fs_git::list_dir(&cwd, path, 500)?;
                                        let entries = rows
                                            .into_iter()
                                            .map(|(name, is_dir, size_bytes)| {
                                                json!({ "name": name, "is_dir": is_dir, "size_bytes": size_bytes })
                                            })
                                            .collect::<Vec<_>>();
                                        Ok(json!({ "path": path, "entries": entries, "truncated": truncated }))
                                    }
                                    "rpc.git.status" => {
                                        let (stdout, truncated) = crate::fs_git::git_status(&cwd, 200_000)?;
                                        Ok(json!({ "stdout": stdout, "truncated": truncated }))
                                    }
                                    "rpc.git.diff" => {
                                        let path = data.get("path").and_then(|v| v.as_str());
                                        let (stdout, truncated) =
                                            crate::fs_git::git_diff(&cwd, path, 400_000)?;
                                        Ok(json!({ "stdout": stdout, "truncated": truncated }))
                                    }
                                    _ => Err((
                                        axum::http::StatusCode::NOT_IMPLEMENTED,
                                        "unknown rpc type".into(),
                                    )),
                                })
                                .await
                                .map_err(|e| {
                                    (axum::http::StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
                                })
                            };

                            let (ok, payload) = match result {
                                Ok(Ok(v)) => (true, json!({ "result": v })),
                                Ok(Err((_, msg))) => (false, json!({ "error": msg })),
                                Err((_, msg)) => (false, json!({ "error": msg })),
                            };
                            let result_value = payload.get("result").cloned().unwrap_or(serde_json::Value::Null);
                            let error_value = payload.get("error").cloned().unwrap_or(serde_json::Value::Null);
                            let duration_ms = started.elapsed().as_millis() as i64;
                            let _ = rm
                                .emit_run_event(
                                    run_id,
                                    "tool.result",
                                    json!({
                                        "request_id": request_id,
                                        "tool": rpc_type,
                                        "actor": actor,
                                        "ok": ok,
                                        "duration_ms": duration_ms,
                                        "result": result_value,
                                        "error": error_value
                                    }),
                                )
                                .await;

                            let mut resp_data = json!({
                                "request_id": request_id,
                                "ok": ok,
                                "rpc_type": rpc_type,
                            });
                            if let Some(map) = resp_data.as_object_mut() {
                                if let Some(obj) = payload.as_object() {
                                    for (k, v) in obj {
                                        map.insert(k.clone(), v.clone());
                                    }
                                }
                            }

                            let mut resp = WsEnvelope::new("rpc.response", resp_data);
                            resp.run_id = Some(run_id.to_string());
                            let _ = out_tx
                                .send(tokio_tungstenite::tungstenite::Message::Text(
                                    serde_json::to_string(&resp)?.into(),
                                ))
                                .await;
                        }
                    }
                    tokio_tungstenite::tungstenite::Message::Ping(p) => {
                        let _ = out_tx.send(tokio_tungstenite::tungstenite::Message::Pong(p)).await;
                    }
                    tokio_tungstenite::tungstenite::Message::Close(frame) => {
                        let reason = frame
                            .as_ref()
                            .map(|f| format!("code={} reason={}", u16::from(f.code), f.reason))
                            .unwrap_or_else(|| "no-frame".to_string());
                        return Err(anyhow::anyhow!("server closed ws ({reason})"));
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    use tokio_tungstenite::tungstenite::Message;

    #[test]
    fn host_hello_capabilities_match_limits() {
        let hello = build_host_hello().unwrap();
        assert_eq!(hello.protocol_version, relay_protocol::PROTOCOL_VERSION);
        assert_eq!(hello.capabilities.len(), sub_supported_rpc());
        assert!(
            hello.capabilities.len() <= relay_protocol::limits::RELAY_LIMITS.max_host_capabilities
        );
        assert!(hello
            .capabilities
            .iter()
            .all(|c| c.len() <= relay_protocol::limits::RELAY_LIMITS.max_capability_token_bytes));
        assert!(hello.validate().is_ok());
    }

    fn sub_supported_rpc() -> usize {
        SUPPORTED_RPC.len()
    }

    #[test]
    fn outbound_budget_bounds_run_output_and_structured() {
        let env = WsEnvelope::new(
            "run.output",
            json!({"stream": "stdout", "text": "x".repeat(70_000)}),
        );
        let text = serde_json::to_string(&env).unwrap();
        let msg = bound_outbound_message(Message::Text(text.into()));
        let Message::Text(out) = msg else {
            panic!("expected text message");
        };
        let parsed: WsEnvelope = serde_json::from_str(&out).unwrap();
        assert_eq!(
            parsed.data["text"].as_str().unwrap().len(),
            relay_protocol::limits::RELAY_LIMITS.run_output_max_bytes
        );
        assert!(parsed.data["truncated_bytes"].as_u64().unwrap() > 0);

        let large_result = json!({"ok": true, "result": {"text": "y".repeat(20_000)}});
        let resp = WsEnvelope::new("rpc.response", large_result);
        let msg =
            bound_outbound_message(Message::Text(serde_json::to_string(&resp).unwrap().into()));
        let Message::Text(out) = msg else {
            panic!("expected text message");
        };
        assert!(
            out.len() <= relay_protocol::limits::RELAY_LIMITS.structured_payload_max_bytes + 512
        );
        let parsed: WsEnvelope = serde_json::from_str(&out).unwrap();
        assert!(parsed.data["truncated_bytes"].as_u64().unwrap() > 0);
    }

    #[test]
    fn spool_ttl_uses_shared_limit() {
        let now = chrono::Utc::now();
        let cutoff = spool_prune_cutoff(now);
        let cutoff_dt = chrono::DateTime::parse_from_rfc3339(&cutoff)
            .unwrap()
            .with_timezone(&chrono::Utc);
        let delta = now.signed_duration_since(cutoff_dt);
        assert_eq!(
            delta.num_seconds(),
            relay_protocol::limits::RELAY_LIMITS.spool_ttl_secs as i64
        );
    }
}
