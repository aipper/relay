use anyhow::{Context, anyhow};
use argon2::PasswordHash;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: String,
    pub database_url: String,
    pub jwt_secret: String,
    pub admin_username: String,
    pub admin_password_hash: String,
    pub store_raw_input: bool,
    pub redaction_extra_regex: Vec<String>,
    pub host_offline_stale_secs: u64,
    pub public_base_url: Option<String>,
    pub vapid_private_key: Option<String>,
    pub vapid_subject: String,
    pub push_allow_insecure: bool,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8787".into());
        let database_url =
            std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:data/server.db".into());

        let jwt_secret =
            std::env::var("JWT_SECRET").context("missing JWT_SECRET (set a random long string)")?;

        let admin_username = std::env::var("ADMIN_USERNAME").context("missing ADMIN_USERNAME")?;
        let admin_password_hash =
            std::env::var("ADMIN_PASSWORD_HASH").context("missing ADMIN_PASSWORD_HASH")?;
        PasswordHash::new(&admin_password_hash).map_err(|e| {
            anyhow!(
                "invalid ADMIN_PASSWORD_HASH (expected an argon2 PHC string like $argon2id$...); run `relay-server --hash-password` or set ADMIN_PASSWORD for docker entrypoint; error={e}"
            )
        })?;

        let store_raw_input = std::env::var("STORE_RAW_INPUT")
            .ok()
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        if store_raw_input {
            return Err(anyhow!(
                "STORE_RAW_INPUT=true is not supported in MVP; keep it false for safety"
            ));
        }

        let redaction_extra_regex = std::env::var("REDACTION_EXTRA_REGEX")
            .ok()
            .map(|v| {
                v.split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let public_base_url = match std::env::var("PUBLIC_BASE_URL") {
            Ok(v) => {
                let t = v.trim().trim_end_matches('/').to_string();
                if t.is_empty() {
                    None
                } else if !(t.starts_with("http://") || t.starts_with("https://"))
                    || t.chars().any(|c| c.is_whitespace() || c.is_control())
                {
                    return Err(anyhow!(
                        "invalid PUBLIC_BASE_URL (expected http(s)://host[:port])"
                    ));
                } else {
                    Some(t)
                }
            }
            Err(_) => None,
        };
        let vapid_private_key = std::env::var("VAPID_PRIVATE_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let vapid_subject = std::env::var("VAPID_SUBJECT")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "mailto:admin@localhost".to_string());
        let push_allow_insecure = std::env::var("RELAY_PUSH_ALLOW_INSECURE")
            .ok()
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        Ok(Self {
            bind_addr,
            database_url,
            jwt_secret,
            admin_username,
            admin_password_hash,
            store_raw_input,
            redaction_extra_regex,
            host_offline_stale_secs: host_offline_stale_secs(),
            public_base_url,
            vapid_private_key,
            vapid_subject,
            push_allow_insecure,
        })
    }
}

pub fn host_offline_stale_secs() -> u64 {
    std::env::var("RELAY_HOST_OFFLINE_STALE_SECS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(60)
}
