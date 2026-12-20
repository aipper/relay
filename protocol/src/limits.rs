//! Single source of truth for relay wire/transport numeric limits (P2).
//!
//! Server, hostd and tests must read values from here instead of scattering
//! magic numbers. Pre-launch these values may change together with
//! `docs/protocol.md`; at launch they freeze.

use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelayLimits {
    /// `/ws/host` must send `host.hello` within this deadline; `/ws/app`
    /// must complete an inbound frame (server sends an immediate Ping).
    pub first_frame_deadline_ms: u64,
    /// Server-initiated RFC6455 Ping interval for app and host sockets.
    pub ping_interval_ms: u64,
    /// No inbound frame for this long closes the socket with `idle_timeout`.
    pub idle_timeout_ms: u64,
    /// Max WebSocket frame / message size (1 MiB, deliberately not Orca's 8 MiB).
    pub max_frame_bytes: usize,
    /// Max concurrent `/ws/host` connections per `host_id`.
    pub max_connections_per_host: usize,
    /// Pre-auth per-source attempts allowed per window across `/ws/app` + `/ws/host`.
    pub pre_auth_attempts_per_source_per_window: u32,
    /// Sliding pre-auth rate-limit window.
    pub pre_auth_window_ms: u64,
    /// Bounded per-app outbound `mpsc` queue capacity.
    pub max_app_send_queue: usize,
    /// Spool and server event retention TTL.
    pub spool_ttl_secs: u64,
    /// Previous host token grace window after `rpc.host.rotate_token`.
    pub token_grace_secs: u64,
    /// `run.output.data.text` byte budget.
    pub run_output_max_bytes: usize,
    /// Serialized structured `data` JSON byte budget.
    pub structured_payload_max_bytes: usize,
    /// Strings with original UTF-8 byte length at or below this are never shortened.
    pub protected_string_max_bytes: usize,
    /// Max `host.hello.capabilities` entries.
    pub max_host_capabilities: usize,
    /// Max byte length of one capability token.
    pub max_capability_token_bytes: usize,
    /// One-time mobile pairing code TTL (P4).
    pub pairing_code_ttl_secs: u64,
    /// Browser app-session (HttpOnly cookie) TTL (P4).
    pub app_session_ttl_secs: u64,
    /// Push notification payload byte budget (wire JSON, P4).
    pub push_payload_max_bytes: usize,
    /// Per-run coalescing window for push triggers (P4).
    pub push_coalesce_ms: u64,
    /// Bounded in-memory trigger queue capacity for PushService (P4).
    pub push_queue_capacity: usize,
    /// Stale waiting-trigger TTL: approval/input pushes older than this are skipped (P4).
    pub push_stale_ttl_secs: u64,
    /// Outbound push HTTP request timeout (P4).
    pub push_send_timeout_secs: u64,
    /// Handoff Snapshot content byte budget (UTF-8, thread-model).
    pub handoff_snapshot_max_bytes: usize,
    /// Bounded wait for the active Run to reach a terminal status on Thread clear.
    pub thread_clear_stop_timeout_ms: u64,
    /// Max UTF-8 bytes of `run.context.model` (context-events, ADR 0012–0013).
    pub context_model_max_bytes: usize,
    /// Max entries in `run.context.categories`.
    pub context_categories_max: usize,
    /// Max UTF-8 bytes of one `run.context.categories[].name`.
    pub context_category_name_max_bytes: usize,
}

pub const RELAY_LIMITS: RelayLimits = RelayLimits {
    first_frame_deadline_ms: 2_000,
    ping_interval_ms: 15_000,
    idle_timeout_ms: 60_000,
    max_frame_bytes: 1_048_576,
    max_connections_per_host: 8,
    pre_auth_attempts_per_source_per_window: 30,
    pre_auth_window_ms: 60_000,
    max_app_send_queue: 256,
    spool_ttl_secs: 3 * 24 * 60 * 60,
    token_grace_secs: 24 * 60 * 60,
    run_output_max_bytes: 64 * 1024,
    structured_payload_max_bytes: 8 * 1024,
    protected_string_max_bytes: 1024,
    max_host_capabilities: 32,
    max_capability_token_bytes: 64,
    pairing_code_ttl_secs: 300,
    app_session_ttl_secs: 30 * 24 * 60 * 60,
    push_payload_max_bytes: 4096,
    push_coalesce_ms: 1_000,
    push_queue_capacity: 256,
    push_stale_ttl_secs: 15 * 60,
    push_send_timeout_secs: 10,
    handoff_snapshot_max_bytes: 65_536,
    thread_clear_stop_timeout_ms: 15_000,
    context_model_max_bytes: 256,
    context_categories_max: 64,
    context_category_name_max_bytes: 80,
};

impl RelayLimits {
    pub fn first_frame_deadline(&self) -> Duration {
        Duration::from_millis(self.first_frame_deadline_ms)
    }
    pub fn ping_interval(&self) -> Duration {
        Duration::from_millis(self.ping_interval_ms)
    }
    pub fn idle_timeout(&self) -> Duration {
        Duration::from_millis(self.idle_timeout_ms)
    }
    pub fn pre_auth_window(&self) -> Duration {
        Duration::from_millis(self.pre_auth_window_ms)
    }
    pub fn token_grace(&self) -> chrono::Duration {
        chrono::Duration::seconds(self.token_grace_secs as i64)
    }
    pub fn spool_ttl(&self) -> chrono::Duration {
        chrono::Duration::seconds(self.spool_ttl_secs as i64)
    }
    pub fn pairing_code_ttl(&self) -> chrono::Duration {
        chrono::Duration::seconds(self.pairing_code_ttl_secs as i64)
    }
    pub fn app_session_ttl(&self) -> chrono::Duration {
        chrono::Duration::seconds(self.app_session_ttl_secs as i64)
    }
    pub fn push_coalesce(&self) -> Duration {
        Duration::from_millis(self.push_coalesce_ms)
    }
    pub fn push_stale_ttl(&self) -> chrono::Duration {
        chrono::Duration::seconds(self.push_stale_ttl_secs as i64)
    }
    pub fn push_send_timeout(&self) -> Duration {
        Duration::from_secs(self.push_send_timeout_secs)
    }
    pub fn thread_clear_stop_timeout(&self) -> Duration {
        Duration::from_millis(self.thread_clear_stop_timeout_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_limits_pin_documented_values() {
        let l = RELAY_LIMITS;
        assert_eq!(l.first_frame_deadline_ms, 2_000);
        assert_eq!(l.ping_interval_ms, 15_000);
        assert_eq!(l.idle_timeout_ms, 60_000);
        assert_eq!(l.max_frame_bytes, 1_048_576);
        assert_eq!(l.max_connections_per_host, 8);
        assert_eq!(l.pre_auth_attempts_per_source_per_window, 30);
        assert_eq!(l.pre_auth_window_ms, 60_000);
        assert_eq!(l.max_app_send_queue, 256);
        assert_eq!(l.spool_ttl_secs, 259_200);
        assert_eq!(l.token_grace_secs, 86_400);
        assert_eq!(l.run_output_max_bytes, 65_536);
        assert_eq!(l.structured_payload_max_bytes, 8_192);
        assert_eq!(l.protected_string_max_bytes, 1_024);
        assert_eq!(l.max_host_capabilities, 32);
        assert_eq!(l.max_capability_token_bytes, 64);
        assert_eq!(l.pairing_code_ttl_secs, 300);
        assert_eq!(l.app_session_ttl_secs, 2_592_000);
        assert_eq!(l.push_payload_max_bytes, 4_096);
        assert_eq!(l.push_coalesce_ms, 1_000);
        assert_eq!(l.push_stale_ttl_secs, 900);
        assert_eq!(l.push_queue_capacity, 256);
        assert_eq!(l.push_send_timeout_secs, 10);
        assert_eq!(l.handoff_snapshot_max_bytes, 65_536);
        assert_eq!(l.thread_clear_stop_timeout_ms, 15_000);
        assert_eq!(l.thread_clear_stop_timeout(), Duration::from_millis(15_000));
        assert_eq!(l.context_model_max_bytes, 256);
        assert_eq!(l.context_categories_max, 64);
        assert_eq!(l.context_category_name_max_bytes, 80);
    }
}
