//! P4 Web Push: VAPID config, declarative payload builder, per-run
//! coalescing worker and 404/410 subscription cleanup.
//!
//! Secrets (VAPID private key, push endpoint, p256dh/auth, tokens) are never
//! logged; only aggregate counters are emitted.

use crate::config::Config;
use crate::db::{self, Db};
use chrono::Utc;
use relay_protocol::WsEnvelope;
use relay_protocol::limits::{RELAY_LIMITS, RelayLimits};
use sad_web_push::{
    ContentEncoding, HyperWebPushClient, Notification, SubscriptionInfo, Urgency,
    VapidSignatureBuilder, WebPushClient, WebPushError, WebPushMessageBuilder,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration as StdDuration, Instant};
use tokio::sync::Notify;

/// AES128GCM plaintext ceiling accepted by sad-web-push (encrypted body = 4096 B).
const AES128GCM_MAX_PLAINTEXT_BYTES: usize = 3_993;
const MAX_BODY_CHARS: usize = 200;

#[derive(Default)]
pub struct PushMetrics {
    sent: AtomicU64,
    failed: AtomicU64,
    deleted: AtomicU64,
    coalesced: AtomicU64,
    skipped_stale: AtomicU64,
    queue_dropped: AtomicU64,
}

impl PushMetrics {
    fn inc(counter: &AtomicU64) -> u64 {
        counter.fetch_add(1, Ordering::Relaxed) + 1
    }
    fn inc_sent(&self) -> u64 {
        Self::inc(&self.sent)
    }
    fn inc_failed(&self) -> u64 {
        Self::inc(&self.failed)
    }
    fn inc_deleted(&self) -> u64 {
        Self::inc(&self.deleted)
    }
    fn inc_coalesced(&self) -> u64 {
        Self::inc(&self.coalesced)
    }
    fn inc_skipped_stale(&self) -> u64 {
        Self::inc(&self.skipped_stale)
    }
    fn inc_queue_dropped(&self) -> u64 {
        Self::inc(&self.queue_dropped)
    }
    pub fn snapshot(&self) -> PushMetricsSnapshot {
        PushMetricsSnapshot {
            sent: self.sent.load(Ordering::Relaxed),
            failed: self.failed.load(Ordering::Relaxed),
            deleted: self.deleted.load(Ordering::Relaxed),
            coalesced: self.coalesced.load(Ordering::Relaxed),
            skipped_stale: self.skipped_stale.load(Ordering::Relaxed),
            queue_dropped: self.queue_dropped.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
pub struct PushMetricsSnapshot {
    pub sent: u64,
    pub failed: u64,
    pub deleted: u64,
    pub coalesced: u64,
    pub skipped_stale: u64,
    pub queue_dropped: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TriggerKind {
    Permission,
    AwaitingInput,
    ExitNonZero,
}

impl TriggerKind {
    fn as_str(self) -> &'static str {
        match self {
            TriggerKind::Permission => "run.permission_requested",
            TriggerKind::AwaitingInput => "run.awaiting_input",
            TriggerKind::ExitNonZero => "run.exited",
        }
    }
}

#[derive(Debug, Clone)]
struct PushTrigger {
    run_id: String,
    kind: TriggerKind,
    seq: Option<i64>,
    request_id: Option<String>,
    exit_code: Option<i64>,
    event_ts: chrono::DateTime<Utc>,
}

#[derive(Debug, Clone)]
struct PendingTrigger {
    trigger: PushTrigger,
    due_at: Instant,
}

#[derive(Clone)]
pub struct PushService {
    enabled: bool,
    public_key: Option<String>,
    subject: String,
    public_base_url: Option<String>,
    private_key: Option<String>,
    allow_insecure: bool,
    queue: Arc<Mutex<VecDeque<PushTrigger>>>,
    notify: Arc<Notify>,
    metrics: Arc<PushMetrics>,
}

impl PushService {
    pub fn from_config(cfg: &Config) -> Self {
        let mut enabled = false;
        let mut public_key = None;
        let mut private_key = None;
        match (
            cfg.vapid_private_key.as_deref(),
            cfg.public_base_url.as_deref(),
        ) {
            (Some(key), Some(_)) => match VapidSignatureBuilder::from_base64_no_sub(key) {
                Ok(partial) => {
                    public_key = Some(base64url_encode(&partial.get_public_key()));
                    private_key = Some(key.to_string());
                    enabled = true;
                }
                Err(_) => {
                    tracing::warn!("web push disabled: VAPID_PRIVATE_KEY is invalid");
                }
            },
            (None, _) => {
                tracing::info!("web push disabled: VAPID_PRIVATE_KEY not configured");
            }
            (_, None) => {
                tracing::info!("web push disabled: PUBLIC_BASE_URL not configured");
            }
        }
        Self {
            enabled,
            public_key,
            subject: cfg.vapid_subject.clone(),
            public_base_url: cfg.public_base_url.clone(),
            private_key,
            allow_insecure: cfg.push_allow_insecure,
            queue: Arc::new(Mutex::new(VecDeque::new())),
            notify: Arc::new(Notify::new()),
            metrics: Arc::new(PushMetrics::default()),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn public_key(&self) -> Option<&str> {
        self.public_key.as_deref()
    }

    pub fn config_json(&self) -> Value {
        json!({
            "enabled": self.enabled,
            "public_key": self.public_key,
            "subject": self.subject,
        })
    }

    pub fn metrics(&self) -> PushMetricsSnapshot {
        self.metrics.snapshot()
    }

    pub fn start_worker(&self, db: Db, limits: RelayLimits) {
        if !self.enabled {
            return;
        }
        let (Some(private_key), Some(base_url)) =
            (self.private_key.clone(), self.public_base_url.clone())
        else {
            return;
        };
        let timeout = limits.push_send_timeout();
        let connect_timeout = StdDuration::from_secs(10).min(timeout);
        let client = match HyperWebPushClient::builder()
            .timeout(timeout)
            .connect_timeout(connect_timeout)
            .allow_insecure_endpoints(self.allow_insecure)
            .build()
        {
            Ok(c) => c,
            Err(_) => {
                tracing::warn!("web push disabled: push HTTP client init failed");
                return;
            }
        };
        let subject = self.subject.clone();
        let allow_insecure = self.allow_insecure;
        let queue = self.queue.clone();
        let notify = self.notify.clone();
        let metrics = self.metrics.clone();
        tokio::spawn(async move {
            worker_loop(
                db,
                limits,
                private_key,
                subject,
                base_url,
                allow_insecure,
                client,
                queue,
                notify,
                metrics,
            )
            .await;
        });
    }

    pub fn trigger_from_envelope(&self, env: &WsEnvelope) {
        if !self.enabled {
            return;
        }
        let Some(run_id) = env.run_id.as_deref().filter(|s| !s.is_empty()) else {
            return;
        };
        let trigger = match env.r#type.as_str() {
            "run.permission_requested" => PushTrigger {
                run_id: run_id.to_string(),
                kind: TriggerKind::Permission,
                seq: env.seq,
                request_id: non_empty_str(env.data.get("request_id")),
                exit_code: None,
                event_ts: env.ts,
            },
            "run.awaiting_input" => {
                let request_id = non_empty_str(env.data.get("request_id"));
                PushTrigger {
                    run_id: run_id.to_string(),
                    kind: if request_id.is_some() {
                        TriggerKind::Permission
                    } else {
                        TriggerKind::AwaitingInput
                    },
                    seq: env.seq,
                    request_id,
                    exit_code: None,
                    event_ts: env.ts,
                }
            }
            "run.exited" => {
                let exit_code = env.data.get("exit_code").and_then(|v| v.as_i64());
                if exit_code.unwrap_or(0) == 0 {
                    return;
                }
                PushTrigger {
                    run_id: run_id.to_string(),
                    kind: TriggerKind::ExitNonZero,
                    seq: env.seq,
                    request_id: None,
                    exit_code,
                    event_ts: env.ts,
                }
            }
            _ => return,
        };
        let mut queue = match self.queue.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        while queue.len() >= RELAY_LIMITS.push_queue_capacity {
            queue.pop_front();
            self.metrics.inc_queue_dropped();
        }
        queue.push_back(trigger);
        drop(queue);
        self.notify.notify_one();
    }
}

fn non_empty_str(value: Option<&Value>) -> Option<String> {
    value
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn drain_queue(
    queue: &Arc<Mutex<VecDeque<PushTrigger>>>,
    pending: &mut HashMap<String, PendingTrigger>,
    coalesce: StdDuration,
    metrics: &PushMetrics,
) {
    let incoming: Vec<PushTrigger> = {
        let mut q = match queue.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        q.drain(..).collect()
    };
    for trigger in incoming {
        if pending.contains_key(&trigger.run_id) {
            metrics.inc_coalesced();
        }
        let due_at = Instant::now() + coalesce;
        pending.insert(trigger.run_id.clone(), PendingTrigger { trigger, due_at });
    }
}

#[allow(clippy::too_many_arguments)]
async fn worker_loop(
    db: Db,
    limits: RelayLimits,
    private_key: String,
    subject: String,
    base_url: String,
    allow_insecure: bool,
    client: HyperWebPushClient,
    queue: Arc<Mutex<VecDeque<PushTrigger>>>,
    notify: Arc<Notify>,
    metrics: Arc<PushMetrics>,
) {
    let mut pending: HashMap<String, PendingTrigger> = HashMap::new();
    let mut recent_sent: HashMap<(String, String, Option<i64>), Instant> = HashMap::new();
    let coalesce = limits.push_coalesce();
    let recent_ttl = StdDuration::from_secs(limits.push_stale_ttl_secs);
    loop {
        drain_queue(&queue, &mut pending, coalesce, &metrics);
        recent_sent.retain(|_, at| at.elapsed() < recent_ttl);

        let next_due = pending.values().map(|p| p.due_at).min();
        if let Some(due_at) = next_due {
            let now = Instant::now();
            let wait = due_at.saturating_duration_since(now);
            let sleep = tokio::time::sleep_until(tokio::time::Instant::from_std(due_at));
            tokio::pin!(sleep);
            tokio::select! {
                _ = &mut sleep => {}
                _ = notify.notified() => {}
            }
            drain_queue(&queue, &mut pending, coalesce, &metrics);
            let now = Instant::now();
            let due_keys: Vec<String> = pending
                .iter()
                .filter(|(_, p)| p.due_at <= now)
                .map(|(k, _)| k.clone())
                .collect();
            for key in due_keys {
                if let Some(entry) = pending.remove(&key) {
                    send_trigger(
                        &db,
                        &limits,
                        &base_url,
                        &private_key,
                        &subject,
                        allow_insecure,
                        &client,
                        &entry.trigger,
                        &metrics,
                        &mut recent_sent,
                    )
                    .await;
                }
            }
            if wait.is_zero() && pending.is_empty() {
                tokio::task::yield_now().await;
            }
        } else {
            notify.notified().await;
        }
    }
}

#[derive(Serialize)]
struct PushData<'a> {
    run_id: &'a str,
    kind: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    seq: Option<i64>,
}

/// Build the canonical Declarative Web Push JSON for a notification.
///
/// `title` and `navigate` are never truncated; only `body` is shortened to
/// satisfy both the relay payload budget and the AES128GCM plaintext ceiling.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_push_payload(
    title: &str,
    body: &str,
    navigate: &str,
    app_badge: i64,
    run_id: &str,
    kind: &str,
    seq: Option<i64>,
    limits: &RelayLimits,
) -> anyhow::Result<Vec<u8>> {
    anyhow::ensure!(!title.trim().is_empty(), "push title must not be empty");
    anyhow::ensure!(
        navigate.starts_with("https://") || navigate.starts_with("http://"),
        "push navigate must be an absolute http(s) URL"
    );
    anyhow::ensure!(!run_id.is_empty(), "push run_id must not be empty");
    anyhow::ensure!(!kind.is_empty(), "push kind must not be empty");
    let limit = limits
        .push_payload_max_bytes
        .min(AES128GCM_MAX_PLAINTEXT_BYTES);
    let mut body_chars: Vec<char> = body.chars().take(MAX_BODY_CHARS).collect();
    loop {
        let body_str: String = body_chars.iter().collect();
        let mut notification =
            Notification::<PushData>::new(title.to_string(), navigate.to_string());
        notification.body = if body_str.is_empty() {
            None
        } else {
            Some(body_str)
        };
        notification.tag = Some(format!("relay-run-{run_id}"));
        notification.data = Some(PushData { run_id, kind, seq });
        let mut notif_value = serde_json::to_value(&notification)?;
        if let Some(obj) = notif_value.as_object_mut() {
            obj.insert("app_badge".to_string(), json!(app_badge.max(0)));
        }
        let payload = json!({
            "web_push": 8030,
            "notification": notif_value,
        });
        let bytes = serde_json::to_vec(&payload)?;
        if bytes.len() <= limit {
            return Ok(bytes);
        }
        if body_chars.pop().is_none() {
            anyhow::bail!("push payload exceeds budget without body");
        }
    }
}

async fn send_trigger(
    db: &Db,
    limits: &RelayLimits,
    base_url: &str,
    private_key: &str,
    subject: &str,
    allow_insecure: bool,
    client: &HyperWebPushClient,
    trigger: &PushTrigger,
    metrics: &PushMetrics,
    recent_sent: &mut HashMap<(String, String, Option<i64>), Instant>,
) {
    let dedupe_key = (
        trigger.run_id.clone(),
        trigger.kind.as_str().to_string(),
        trigger.seq,
    );
    let recent_ttl = StdDuration::from_secs(limits.push_stale_ttl_secs);
    if recent_sent
        .get(&dedupe_key)
        .is_some_and(|at| at.elapsed() < recent_ttl)
    {
        metrics.inc_skipped_stale();
        return;
    }

    let now = Utc::now();
    let age = now.signed_duration_since(trigger.event_ts);
    if age.num_seconds() > limits.push_stale_ttl_secs as i64 {
        metrics.inc_skipped_stale();
        return;
    }

    let base = base_url.trim_end_matches('/');
    let (title, body, navigate, kind_label): (String, String, String, &str) = match trigger.kind {
        TriggerKind::Permission => {
            let Ok(Some(run)) = db::get_run(db, &trigger.run_id).await else {
                metrics.inc_skipped_stale();
                return;
            };
            if run.status != "awaiting_approval" {
                metrics.inc_skipped_stale();
                return;
            }
            let Some(request_id) = trigger.request_id.as_deref() else {
                metrics.inc_skipped_stale();
                return;
            };
            if run.pending_request_id.as_deref() != Some(request_id) {
                metrics.inc_skipped_stale();
                return;
            }
            let tool = run
                .pending_op_tool
                .as_deref()
                .map(sanitize_tool_name)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "工具".to_string());
            (
                "需要审批".to_string(),
                format!("{tool} 请求审批"),
                format!(
                    "{base}/#/r/{}?focus=approval&req={}",
                    trigger.run_id, request_id
                ),
                "run.permission_requested",
            )
        }
        TriggerKind::AwaitingInput => {
            let Ok(Some(run)) = db::get_run(db, &trigger.run_id).await else {
                metrics.inc_skipped_stale();
                return;
            };
            if run.status != "awaiting_input" {
                metrics.inc_skipped_stale();
                return;
            }
            let seq = trigger.seq.unwrap_or(0);
            (
                "等待输入".to_string(),
                "会话等待你的输入".to_string(),
                format!("{base}/#/r/{}?focus=input&seq={seq}", trigger.run_id),
                "run.awaiting_input",
            )
        }
        TriggerKind::ExitNonZero => {
            let code = trigger.exit_code.unwrap_or(-1);
            if code == 0 {
                metrics.inc_skipped_stale();
                return;
            }
            let seq = trigger.seq.unwrap_or(0);
            (
                "会话异常结束".to_string(),
                format!("会话异常退出（exit {code}）"),
                format!("{base}/#/r/{}?focus=exit&seq={seq}", trigger.run_id),
                "run.exited",
            )
        }
    };

    recent_sent.insert(dedupe_key, Instant::now());
    let badge = db::count_awaiting_approval(db).await.unwrap_or(0).max(0);
    let payload = match build_push_payload(
        &title,
        &body,
        &navigate,
        badge,
        &trigger.run_id,
        kind_label,
        trigger.seq,
        limits,
    ) {
        Ok(p) => p,
        Err(_) => {
            metrics.inc_failed();
            return;
        }
    };

    let now_rfc = now.to_rfc3339();
    let subscriptions = match db::list_active_push_subscriptions(db, &now_rfc).await {
        Ok(list) => list,
        Err(_) => {
            metrics.inc_failed();
            return;
        }
    };
    for sub in subscriptions {
        match send_to_subscription(
            client,
            private_key,
            subject,
            allow_insecure,
            limits,
            &sub,
            &payload,
        )
        .await
        {
            Ok(()) => {
                metrics.inc_sent();
                let _ = db::mark_push_success(db, &sub.endpoint, &Utc::now().to_rfc3339()).await;
            }
            Err(WebPushError::EndpointNotFound(_) | WebPushError::EndpointNotValid(_)) => {
                metrics.inc_deleted();
                let _ = db::delete_push_subscription_by_endpoint(db, &sub.endpoint).await;
            }
            Err(_) => {
                metrics.inc_failed();
            }
        }
    }
    log_metrics(metrics);
}

fn log_metrics(metrics: &PushMetrics) {
    tracing::info!(
        push_sent_total = metrics.sent.load(Ordering::Relaxed),
        push_failed_total = metrics.failed.load(Ordering::Relaxed),
        push_deleted_total = metrics.deleted.load(Ordering::Relaxed),
        push_coalesced_total = metrics.coalesced.load(Ordering::Relaxed),
        push_skipped_stale_total = metrics.skipped_stale.load(Ordering::Relaxed),
        push_queue_dropped_total = metrics.queue_dropped.load(Ordering::Relaxed),
        "web push aggregate"
    );
}

async fn send_to_subscription(
    client: &HyperWebPushClient,
    private_key: &str,
    subject: &str,
    allow_insecure: bool,
    limits: &RelayLimits,
    sub: &db::PushSubscriptionRow,
    payload: &[u8],
) -> Result<(), WebPushError> {
    let info = SubscriptionInfo::new(sub.endpoint.clone(), sub.p256dh.clone(), sub.auth.clone());
    let mut vapid = VapidSignatureBuilder::from_base64(private_key, &info)?;
    vapid.add_claim("sub", subject.to_string());
    if allow_insecure {
        vapid.allow_insecure_endpoint(true);
    }
    let signature = vapid.build()?;
    let mut builder = WebPushMessageBuilder::new(&info);
    if allow_insecure {
        builder.allow_insecure_endpoint(true);
    }
    builder.set_payload(ContentEncoding::Aes128Gcm, payload);
    builder.set_vapid_signature(signature);
    builder.set_ttl(limits.push_stale_ttl_secs.min(u32::MAX as u64) as u32);
    builder.set_urgency(Urgency::High);
    let message = builder.build()?;
    client.send(message).await
}

fn sanitize_tool_name(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Standard unpadded base64url encoding (no external dependency).
pub fn base64url_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = input.get(i + 1).copied();
        let b2 = input.get(i + 2).copied();
        out.push(ALPHABET[(b0 >> 2) as usize] as char);
        let second = ((b0 & 0b0000_0011) << 4) | (b1.unwrap_or(0) >> 4);
        out.push(ALPHABET[second as usize] as char);
        if let Some(b1) = b1 {
            let third = ((b1 & 0b0000_1111) << 2) | (b2.unwrap_or(0) >> 6);
            out.push(ALPHABET[third as usize] as char);
            if let Some(b2) = b2 {
                out.push(ALPHABET[(b2 & 0b0011_1111) as usize] as char);
            }
        }
        i += 3;
    }
    out
}

/// Generate a 32-byte random token encoded as base64url (43 chars).
pub fn random_token() -> String {
    use rand_core::{OsRng, RngCore};
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    base64url_encode(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_VAPID_PRIVATE_KEY: &str = "IQ9Ur0ykXoHS9gzfYX0aBjy9lvdrjx_PFUXmie9YRcY";
    const TEST_VAPID_PUBLIC_KEY: &str =
        "BMjQIp55pdbU8pfCBKyXcZjlmER_mXt5LqNrN1hrXbdBS5EnhIbMu3Au-RV53iIpztzNXkGI56BFB1udQ8Bq_H4";

    fn test_config(vapid: Option<&str>, base: Option<&str>) -> Config {
        Config {
            bind_addr: "127.0.0.1:0".to_string(),
            database_url: "sqlite::memory:".to_string(),
            jwt_secret: "test-secret".to_string(),
            admin_username: "admin".to_string(),
            admin_password_hash: "hash".to_string(),
            store_raw_input: false,
            redaction_extra_regex: Vec::new(),
            host_offline_stale_secs: 60,
            public_base_url: base.map(str::to_string),
            vapid_private_key: vapid.map(str::to_string),
            vapid_subject: "mailto:test@example.com".to_string(),
            push_allow_insecure: false,
        }
    }

    #[test]
    fn vapid_public_key_derived_from_private_key() {
        let svc = PushService::from_config(&test_config(
            Some(TEST_VAPID_PRIVATE_KEY),
            Some("https://relay.example.com"),
        ));
        assert!(svc.is_enabled());
        assert_eq!(svc.public_key(), Some(TEST_VAPID_PUBLIC_KEY));
    }

    #[test]
    fn trigger_queue_drops_oldest_when_full() {
        let svc = PushService::from_config(&test_config(
            Some(TEST_VAPID_PRIVATE_KEY),
            Some("https://relay.example.com"),
        ));
        let mut env = WsEnvelope::new("run.exited", serde_json::json!({ "exit_code": 2 }));
        env.run_id = Some("run-q".to_string());
        env.seq = Some(1);
        for _ in 0..(RELAY_LIMITS.push_queue_capacity + 5) {
            svc.trigger_from_envelope(&env);
        }
        let m = svc.metrics();
        assert_eq!(m.queue_dropped, 5);
        assert_eq!(
            svc.queue.lock().unwrap().len(),
            RELAY_LIMITS.push_queue_capacity
        );
    }

    #[test]
    fn push_disabled_when_key_or_base_missing_or_invalid() {
        let missing_key = PushService::from_config(&test_config(None, Some("https://x.test")));
        assert!(!missing_key.is_enabled());
        assert!(missing_key.config_json()["public_key"].is_null());
        let missing_base =
            PushService::from_config(&test_config(Some(TEST_VAPID_PRIVATE_KEY), None));
        assert!(!missing_base.is_enabled());
        let invalid_key = PushService::from_config(&test_config(
            Some("not-a-valid-key"),
            Some("https://x.test"),
        ));
        assert!(!invalid_key.is_enabled());
    }

    #[test]
    fn payload_keeps_navigate_and_caps_body_and_size() {
        let limits = RELAY_LIMITS;
        let huge_body = "敏感内容".repeat(500);
        let navigate = "https://relay.example.com/#/r/run-1?focus=approval&req=req-1";
        let bytes = build_push_payload(
            "需要审批",
            &huge_body,
            navigate,
            3,
            "run-1",
            "run.permission_requested",
            Some(7),
            &limits,
        )
        .unwrap();
        assert!(bytes.len() <= limits.push_payload_max_bytes);
        assert!(bytes.len() <= AES128GCM_MAX_PLAINTEXT_BYTES);
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["web_push"], 8030);
        assert_eq!(v["notification"]["title"], "需要审批");
        assert_eq!(v["notification"]["navigate"], navigate);
        assert_eq!(v["notification"]["app_badge"], 3);
        assert_eq!(v["notification"]["tag"], "relay-run-run-1");
        assert_eq!(v["notification"]["data"]["run_id"], "run-1");
        assert_eq!(
            v["notification"]["data"]["kind"],
            "run.permission_requested"
        );
        assert_eq!(v["notification"]["data"]["seq"], 7);
        let body = v["notification"]["body"].as_str().unwrap_or("");
        assert!(body.chars().count() <= MAX_BODY_CHARS);
        assert!(body.len() < huge_body.len());
        assert!(
            body.chars()
                .all(|c| c == '敏' || c == '感' || c == '内' || c == '容')
        );
    }

    #[test]
    fn payload_requires_absolute_navigate_and_title() {
        let limits = RELAY_LIMITS;
        assert!(
            build_push_payload("", "b", "https://x/#/r/run", 0, "run", "k", None, &limits).is_err()
        );
        assert!(build_push_payload("t", "b", "/#/r/run", 0, "run", "k", None, &limits).is_err());
    }

    #[test]
    fn token_and_base64url_lengths() {
        let token = random_token();
        assert_eq!(token.len(), 43);
        assert!(!token.contains('='));
        assert_eq!(base64url_encode(&[0u8; 32]).len(), 43);
        assert_eq!(base64url_encode(&[0xfb, 0xff, 0xbf]), "-_-_");
    }
}
