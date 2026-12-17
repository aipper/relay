//! WebSocket close code vocabulary and stable `host_close_reason` tokens.
//!
//! Codes are the only custom codes the relay uses on its own sockets;
//! `host_close_reason` is carried independently in the WS close frame reason
//! field so clients can distinguish causes without parsing localized text.

pub const WS_CLOSE_AUTH_REQUIRED: u16 = 4401;
pub const WS_CLOSE_HOST_OFFLINE: u16 = 4404;
pub const WS_CLOSE_SLOW_CLIENT: u16 = 4408;
pub const WS_CLOSE_RATE_LIMITED: u16 = 4429;
pub const WS_CLOSE_POLICY_VIOLATION: u16 = 1008;
pub const WS_CLOSE_MESSAGE_TOO_BIG: u16 = 1009;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostCloseReason {
    AuthFailed,
    AuthExpired,
    HostOffline,
    SlowClient,
    FirstFrameTimeout,
    IdleTimeout,
    FrameTooLarge,
    ConnectionLimit,
    RateLimited,
    ProtocolError,
    InvalidIdentifier,
}

impl HostCloseReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AuthFailed => "auth_failed",
            Self::AuthExpired => "auth_expired",
            Self::HostOffline => "host_offline",
            Self::SlowClient => "slow_client",
            Self::FirstFrameTimeout => "first_frame_timeout",
            Self::IdleTimeout => "idle_timeout",
            Self::FrameTooLarge => "frame_too_large",
            Self::ConnectionLimit => "connection_limit",
            Self::RateLimited => "rate_limited",
            Self::ProtocolError => "protocol_error",
            Self::InvalidIdentifier => "invalid_identifier",
        }
    }

    pub const fn code(self) -> u16 {
        match self {
            Self::AuthFailed | Self::AuthExpired => WS_CLOSE_AUTH_REQUIRED,
            Self::HostOffline => WS_CLOSE_HOST_OFFLINE,
            Self::SlowClient | Self::FirstFrameTimeout | Self::IdleTimeout => WS_CLOSE_SLOW_CLIENT,
            Self::ConnectionLimit | Self::RateLimited => WS_CLOSE_RATE_LIMITED,
            Self::FrameTooLarge => WS_CLOSE_MESSAGE_TOO_BIG,
            Self::ProtocolError | Self::InvalidIdentifier => WS_CLOSE_POLICY_VIOLATION,
        }
    }
}

impl std::fmt::Display for HostCloseReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

pub fn code_for_host_close_reason(reason: &str) -> Option<u16> {
    Some(match reason {
        "auth_failed" | "auth_expired" => WS_CLOSE_AUTH_REQUIRED,
        "host_offline" => WS_CLOSE_HOST_OFFLINE,
        "slow_client" | "first_frame_timeout" | "idle_timeout" => WS_CLOSE_SLOW_CLIENT,
        "connection_limit" | "rate_limited" => WS_CLOSE_RATE_LIMITED,
        "frame_too_large" => WS_CLOSE_MESSAGE_TOO_BIG,
        "protocol_error" | "invalid_identifier" => WS_CLOSE_POLICY_VIOLATION,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_codes_and_reasons_are_stable() {
        assert_eq!(WS_CLOSE_AUTH_REQUIRED, 4401);
        assert_eq!(WS_CLOSE_HOST_OFFLINE, 4404);
        assert_eq!(WS_CLOSE_SLOW_CLIENT, 4408);
        assert_eq!(WS_CLOSE_RATE_LIMITED, 4429);

        for (reason, expected_code, expected_str) in [
            (HostCloseReason::AuthFailed, 4401, "auth_failed"),
            (HostCloseReason::AuthExpired, 4401, "auth_expired"),
            (HostCloseReason::HostOffline, 4404, "host_offline"),
            (HostCloseReason::SlowClient, 4408, "slow_client"),
            (
                HostCloseReason::FirstFrameTimeout,
                4408,
                "first_frame_timeout",
            ),
            (HostCloseReason::IdleTimeout, 4408, "idle_timeout"),
            (HostCloseReason::FrameTooLarge, 1009, "frame_too_large"),
            (HostCloseReason::ConnectionLimit, 4429, "connection_limit"),
            (HostCloseReason::RateLimited, 4429, "rate_limited"),
            (HostCloseReason::ProtocolError, 1008, "protocol_error"),
            (
                HostCloseReason::InvalidIdentifier,
                1008,
                "invalid_identifier",
            ),
        ] {
            assert_eq!(reason.code(), expected_code);
            assert_eq!(reason.as_str(), expected_str);
            assert_eq!(reason.to_string(), expected_str);
            assert_eq!(
                code_for_host_close_reason(expected_str),
                Some(expected_code)
            );
        }
        assert_eq!(code_for_host_close_reason("unknown"), None);
    }
}
