//! Server-side WebSocket transport guards (P2).
//!
//! Keeps rate limiting, connection registry, bounded writer queues and
//! aggregate counters outside the protocol loop so they can be unit tested
//! without opening sockets.

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use futures_util::SinkExt;
use futures_util::stream::SplitSink;
use relay_protocol::close_codes::HostCloseReason;
use relay_protocol::limits::RelayLimits;
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::IpAddr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

/// Sliding-window pre-auth attempt limiter keyed by source IP.
pub struct PreAuthLimiter {
    limits: RelayLimits,
    attempts: Mutex<HashMap<IpAddr, VecDeque<Instant>>>,
}

impl PreAuthLimiter {
    pub fn new(limits: RelayLimits) -> Self {
        Self {
            limits,
            attempts: Mutex::new(HashMap::new()),
        }
    }

    /// Returns `true` when this attempt is allowed and records it.
    pub fn check_and_record(&self, source: IpAddr, now: Instant) -> bool {
        let window = self.limits.pre_auth_window();
        let max = self.limits.pre_auth_attempts_per_source_per_window as usize;
        let mut map = match self.attempts.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let entry = map.entry(source).or_default();
        while let Some(front) = entry.front().copied() {
            if now.saturating_duration_since(front) >= window {
                entry.pop_front();
            } else {
                break;
            }
        }
        if entry.len() >= max {
            if entry.is_empty() {
                map.remove(&source);
            }
            return false;
        }
        entry.push_back(now);
        true
    }
}

/// Aggregate counters only: never log tokens, identifiers or payload content.
#[derive(Default)]
pub struct RelayMetrics {
    pub slow_client_disconnects: AtomicU64,
    pub pre_auth_rate_limited: AtomicU64,
    pub invalid_identifier_frames: AtomicU64,
    pub first_frame_timeouts: AtomicU64,
    pub idle_timeouts: AtomicU64,
    pub host_offline_events: AtomicU64,
    pub host_connection_limits: AtomicU64,
    pub frame_too_large: AtomicU64,
    /// Invalid `run.context` / `run.compaction` payloads dropped before persistence.
    pub context_events_dropped: AtomicU64,
    /// Duplicate fact-identical `run.context` snapshots dropped before persistence.
    pub context_events_duplicate: AtomicU64,
}

impl RelayMetrics {
    pub fn inc_slow_client(&self) -> u64 {
        let total = self.slow_client_disconnects.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::warn!(
            slow_client_disconnects_total = total,
            "slow client disconnected"
        );
        total
    }

    pub fn inc_pre_auth_rate_limited(&self) -> u64 {
        let total = self.pre_auth_rate_limited.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::warn!(pre_auth_rate_limited_total = total, "pre-auth rate limited");
        total
    }

    pub fn inc_invalid_identifier_frame(&self) -> u64 {
        self.invalid_identifier_frames
            .fetch_add(1, Ordering::Relaxed)
            + 1
    }

    pub fn inc_first_frame_timeout(&self) -> u64 {
        let total = self.first_frame_timeouts.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::warn!(first_frame_timeouts_total = total, "first frame timeout");
        total
    }

    pub fn inc_idle_timeout(&self) -> u64 {
        let total = self.idle_timeouts.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::warn!(idle_timeouts_total = total, "ws idle timeout");
        total
    }

    pub fn inc_host_offline_event(&self) -> u64 {
        self.host_offline_events.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn inc_host_connection_limit(&self) -> u64 {
        let total = self.host_connection_limits.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::warn!(
            host_connection_limits_total = total,
            "host connection limit reached"
        );
        total
    }

    pub fn inc_frame_too_large(&self) -> u64 {
        self.frame_too_large.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Aggregate only: never logs payload values or provider usage data.
    pub fn inc_context_event_dropped(&self) -> u64 {
        let total = self.context_events_dropped.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::warn!(
            context_events_dropped_total = total,
            "invalid context event dropped"
        );
        total
    }

    /// Aggregate only: duplicate context snapshot consumed/acked without persistence.
    pub fn inc_context_event_duplicate(&self) -> u64 {
        let total = self
            .context_events_duplicate
            .fetch_add(1, Ordering::Relaxed)
            + 1;
        tracing::debug!(
            context_events_duplicate_total = total,
            "duplicate context event skipped"
        );
        total
    }
}

#[derive(Debug, Clone)]
pub struct CloseCommand {
    pub code: u16,
    pub reason: &'static str,
}

impl CloseCommand {
    pub fn from_reason(reason: HostCloseReason) -> Self {
        Self {
            code: reason.code(),
            reason: reason.as_str(),
        }
    }
}

/// One-shot handle used by a reader loop to ask the writer task to send a
/// close frame. Dropping the handle without `send` just stops the writer.
pub struct CloseSignal(Option<oneshot::Sender<CloseCommand>>);

impl CloseSignal {
    pub fn new() -> (Self, oneshot::Receiver<CloseCommand>) {
        let (tx, rx) = oneshot::channel();
        (Self(Some(tx)), rx)
    }

    pub fn send_reason(&mut self, reason: HostCloseReason) {
        self.send_command(CloseCommand::from_reason(reason));
    }

    pub fn send_command(&mut self, cmd: CloseCommand) {
        if let Some(tx) = self.0.take() {
            let _ = tx.send(cmd);
        }
    }
}

pub struct HostConnection {
    pub id: u64,
    pub tx: mpsc::Sender<Message>,
}

/// Active `/ws/host` connections per `host_id`, supporting up to
/// `max_connections_per_host` slots and id-based removal.
#[derive(Default)]
pub struct HostRegistry {
    next_id: u64,
    hosts: HashMap<String, Vec<HostConnection>>,
}

impl HostRegistry {
    pub fn register(
        &mut self,
        host_id: &str,
        tx: mpsc::Sender<Message>,
        max_connections: usize,
    ) -> Result<u64, ()> {
        let slots = self.hosts.entry(host_id.to_string()).or_default();
        if slots.len() >= max_connections {
            return Err(());
        }
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let id = self.next_id;
        slots.push(HostConnection { id, tx });
        Ok(id)
    }

    /// Remove a specific connection. Returns `true` if this was the last
    /// connection for that host (the host just became offline).
    pub fn remove(&mut self, host_id: &str, conn_id: u64) -> bool {
        let Some(slots) = self.hosts.get_mut(host_id) else {
            return false;
        };
        slots.retain(|conn| conn.id != conn_id);
        if slots.is_empty() {
            self.hosts.remove(host_id);
            true
        } else {
            false
        }
    }

    pub fn primary_tx(&self, host_id: &str) -> Option<mpsc::Sender<Message>> {
        self.hosts
            .get(host_id)
            .and_then(|slots| slots.last())
            .map(|conn| conn.tx.clone())
    }

    pub fn is_online(&self, host_id: &str) -> bool {
        self.hosts
            .get(host_id)
            .map(|slots| !slots.is_empty())
            .unwrap_or(false)
    }

    #[cfg(test)]
    pub fn connection_count(&self, host_id: &str) -> usize {
        self.hosts.get(host_id).map(Vec::len).unwrap_or(0)
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.hosts.is_empty()
    }

    pub fn online_ids(&self) -> HashSet<String> {
        self.hosts
            .iter()
            .filter(|(_, slots)| !slots.is_empty())
            .map(|(host_id, _)| host_id.clone())
            .collect()
    }

    pub fn only_online_host(&self) -> Option<String> {
        if self.hosts.len() == 1 {
            self.hosts.keys().next().cloned()
        } else {
            None
        }
    }
}

enum WriterEvent {
    Data(Message),
    Close(CloseCommand),
    Stop,
}

enum SendOutcome {
    Sent(Result<(), axum::Error>),
    Close(Option<CloseCommand>),
}

/// Owns the websocket sink and drains a bounded outbound queue. The close
/// channel is biased so a slow client can be cancelled while a send future is
/// pending without waiting for the socket to drain.
pub async fn send_close_direct(
    sender: &mut SplitSink<WebSocket, Message>,
    reason: HostCloseReason,
) {
    let frame = Message::Close(Some(CloseFrame {
        code: reason.code(),
        reason: reason.as_str().into(),
    }));
    let _ = timeout(Duration::from_millis(500), sender.send(frame)).await;
}

pub async fn run_ws_writer(
    mut sender: SplitSink<WebSocket, Message>,
    mut data_rx: mpsc::Receiver<Message>,
    mut close_rx: oneshot::Receiver<CloseCommand>,
) {
    const CLOSE_SEND_TIMEOUT: Duration = Duration::from_millis(500);
    loop {
        let event = tokio::select! {
            biased;
            cmd = &mut close_rx => match cmd {
                Ok(cmd) => WriterEvent::Close(cmd),
                Err(_) => WriterEvent::Stop,
            },
            msg = data_rx.recv() => match msg {
                Some(msg) => WriterEvent::Data(msg),
                None => WriterEvent::Stop,
            },
        };
        match event {
            WriterEvent::Stop => break,
            WriterEvent::Close(cmd) => {
                let frame = Message::Close(Some(CloseFrame {
                    code: cmd.code,
                    reason: cmd.reason.into(),
                }));
                let _ = timeout(CLOSE_SEND_TIMEOUT, sender.send(frame)).await;
                break;
            }
            WriterEvent::Data(msg) => {
                let is_close = matches!(msg, Message::Close(_));
                let outcome = {
                    let fut = sender.send(msg);
                    tokio::pin!(fut);
                    tokio::select! {
                        biased;
                        cmd = &mut close_rx => SendOutcome::Close(cmd.ok()),
                        res = &mut fut => SendOutcome::Sent(res),
                    }
                };
                match outcome {
                    SendOutcome::Sent(Ok(())) => {
                        if is_close {
                            break;
                        }
                    }
                    SendOutcome::Sent(Err(_)) => break,
                    SendOutcome::Close(Some(cmd)) => {
                        let frame = Message::Close(Some(CloseFrame {
                            code: cmd.code,
                            reason: cmd.reason.into(),
                        }));
                        let _ = timeout(CLOSE_SEND_TIMEOUT, sender.send(frame)).await;
                        break;
                    }
                    SendOutcome::Close(None) => break,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relay_protocol::limits::RELAY_LIMITS;
    use std::net::Ipv4Addr;

    fn test_limits() -> RelayLimits {
        let mut l = RELAY_LIMITS;
        l.pre_auth_attempts_per_source_per_window = 3;
        l.pre_auth_window_ms = 1_000;
        l.max_connections_per_host = 2;
        l
    }

    #[test]
    fn pre_auth_limiter_enforces_per_source_window() {
        let limiter = PreAuthLimiter::new(test_limits());
        let base = Instant::now();
        let a: IpAddr = Ipv4Addr::new(10, 0, 0, 1).into();
        let b: IpAddr = Ipv4Addr::new(10, 0, 0, 2).into();

        assert!(limiter.check_and_record(a, base));
        assert!(limiter.check_and_record(a, base + Duration::from_millis(100)));
        assert!(limiter.check_and_record(a, base + Duration::from_millis(200)));
        assert!(!limiter.check_and_record(a, base + Duration::from_millis(300)));
        // Another source has its own window.
        assert!(limiter.check_and_record(b, base + Duration::from_millis(300)));
        // Window slides: the first attempt expires after 1 s.
        assert!(limiter.check_and_record(a, base + Duration::from_millis(1_000)));
    }

    #[test]
    fn host_registry_limits_connections_and_tracks_primary_slot() {
        let mut registry = HostRegistry::default();
        let (tx1, _rx1) = mpsc::channel(1);
        let (tx2, _rx2) = mpsc::channel(1);
        let (tx3, _rx3) = mpsc::channel(1);
        let id1 = registry.register("host-1", tx1, 2).unwrap();
        let id2 = registry.register("host-1", tx2, 2).unwrap();
        assert!(registry.register("host-1", tx3, 2).is_err());
        assert!(registry.is_online("host-1"));
        assert_eq!(registry.connection_count("host-1"), 2);
        assert!(registry.primary_tx("host-1").is_some());
        assert_eq!(registry.only_online_host().as_deref(), Some("host-1"));

        // Removing an older connection keeps the host online.
        assert!(!registry.remove("host-1", id1));
        assert_eq!(registry.connection_count("host-1"), 1);
        assert!(registry.is_online("host-1"));

        // Removing the last connection marks the host offline exactly once.
        assert!(registry.remove("host-1", id2));
        assert!(!registry.is_online("host-1"));
        assert!(!registry.remove("host-1", id2));
        assert!(registry.is_empty());
    }

    #[test]
    fn registry_online_ids_and_primary_route_to_newest() {
        let mut registry = HostRegistry::default();
        let (a_tx, _a_rx) = mpsc::channel(1);
        let (b_tx, _b_rx) = mpsc::channel(1);
        let (c_tx, _c_rx) = mpsc::channel(1);
        registry.register("host-a", a_tx, 4).unwrap();
        let b1 = registry.register("host-b", b_tx, 4).unwrap();
        let b2 = registry.register("host-b", c_tx.clone(), 4).unwrap();
        let ids = registry.online_ids();
        assert!(ids.contains("host-a") && ids.contains("host-b"));
        assert_eq!(ids.len(), 2);
        assert!(registry.primary_tx("host-b").is_some());
        // Removing newest keeps host online; removing last marks offline.
        assert!(!registry.remove("host-b", b2));
        assert!(registry.is_online("host-b"));
        assert!(registry.remove("host-b", b1));
        assert!(!registry.is_online("host-b"));
    }
}
