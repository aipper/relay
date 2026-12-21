use chrono::{DateTime, Utc};
use sqlx::{
    Pool, Sqlite,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::path::Path;
use std::str::FromStr;

pub type Db = Pool<Sqlite>;

pub async fn connect(database_url: &str) -> anyhow::Result<Db> {
    if let Some(path) = sqlite_file_path(database_url) {
        if let Some(parent) = Path::new(&path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
    }
    let opts = SqliteConnectOptions::from_str(database_url)?.create_if_missing(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(10)
        .connect_with(opts)
        .await?;
    Ok(pool)
}

fn sqlite_file_path(database_url: &str) -> Option<String> {
    if database_url.starts_with("sqlite::memory:") {
        return None;
    }

    // Accept:
    // - sqlite:data.db
    // - sqlite://data.db
    // - sqlite:///abs/path.db
    let rest = database_url.strip_prefix("sqlite:")?;
    let (path, _) = rest.split_once('?').unwrap_or((rest, ""));

    let path = if let Some(stripped) = path.strip_prefix("//") {
        // `sqlite://data.db` => "data.db"
        // `sqlite:///abs.db` => "/abs.db"
        stripped
    } else {
        path
    };

    if path.is_empty() || path == ":memory:" {
        return None;
    }

    Some(path.to_string())
}

pub async fn init(pool: &Db) -> anyhow::Result<()> {
    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS hosts (
  id TEXT PRIMARY KEY NOT NULL,
  name TEXT,
  token_hash TEXT NOT NULL,
  last_seen_at TEXT,
  token_hash_prev TEXT,
  grace_until TEXT,
  protocol_version INTEGER,
  capabilities_json TEXT
);
"#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS projects (
  id TEXT PRIMARY KEY NOT NULL,
  host_id TEXT NOT NULL,
  root_path TEXT NOT NULL,
  name TEXT NOT NULL,
  kind TEXT NOT NULL,
  git_remote TEXT,
  default_branch TEXT,
  created_at TEXT NOT NULL,
  last_active_at TEXT,
  archived_at TEXT,
  UNIQUE(host_id, root_path)
);
"#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS runs (
  id TEXT PRIMARY KEY NOT NULL,
  host_id TEXT NOT NULL,
  project_id TEXT NOT NULL,
  thread_id TEXT NOT NULL,
  provider_session_id TEXT,
  tool TEXT NOT NULL,
  opencode_session_id TEXT,
  cwd TEXT NOT NULL,
  status TEXT NOT NULL,
  started_at TEXT NOT NULL,
  last_active_at TEXT,
  pending_request_id TEXT,
  pending_reason TEXT,
  pending_prompt TEXT,
  pending_op_tool TEXT,
  pending_op_args_summary TEXT,
  ended_at TEXT,
  exit_code INTEGER,
  last_stderr TEXT,
  has_tool_error INTEGER NOT NULL DEFAULT 0,
  session_todos TEXT
);
"#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  run_id TEXT NOT NULL,
  seq INTEGER,
  ts TEXT NOT NULL,
  type TEXT NOT NULL,
  stream TEXT,
  actor TEXT,
  input_id TEXT,
  text TEXT,
  text_redacted TEXT,
  text_sha256 TEXT,
  data_json TEXT
);
"#,
    )
    .execute(pool)
    .await?;
    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS app_sessions (
  id TEXT PRIMARY KEY NOT NULL,
  token_hash TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  last_seen_at TEXT,
  revoked_at TEXT
);
"#,
    )
    .execute(pool)
    .await?;
    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS pairing_codes (
  code_hash TEXT PRIMARY KEY NOT NULL,
  created_at TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  used_at TEXT
);
"#,
    )
    .execute(pool)
    .await?;
    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS push_subscriptions (
  id TEXT PRIMARY KEY NOT NULL,
  app_session_id TEXT NOT NULL,
  endpoint TEXT NOT NULL UNIQUE,
  p256dh TEXT NOT NULL,
  auth TEXT NOT NULL,
  created_at TEXT NOT NULL,
  last_success_at TEXT
);
"#,
    )
    .execute(pool)
    .await?;
    let _ =
        sqlx::query("CREATE INDEX IF NOT EXISTS app_sessions_token ON app_sessions(token_hash);")
            .execute(pool)
            .await;
    let _ = sqlx::query(
        "CREATE INDEX IF NOT EXISTS push_subscriptions_session ON push_subscriptions(app_session_id);",
    )
    .execute(pool)
    .await;
    let _ = sqlx::query(
        "CREATE INDEX IF NOT EXISTS pairing_codes_expiry ON pairing_codes(expires_at);",
    )
    .execute(pool)
    .await;

    // Best-effort schema upgrades for dev (ignore if already exists).
    let _ = sqlx::query("ALTER TABLE events ADD COLUMN input_id TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE events ADD COLUMN data_json TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN last_active_at TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN opencode_session_id TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN pending_request_id TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN pending_reason TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN pending_prompt TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN pending_op_tool TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN pending_op_args_summary TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN last_stderr TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN has_tool_error INTEGER NOT NULL DEFAULT 0;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE runs ADD COLUMN session_todos TEXT;")
        .execute(pool)
        .await;
    // Host transport/credential hardening columns (P2, additive for legacy DBs).
    let _ = sqlx::query("ALTER TABLE hosts ADD COLUMN token_hash_prev TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE hosts ADD COLUMN grace_until TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE hosts ADD COLUMN protocol_version INTEGER;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE hosts ADD COLUMN capabilities_json TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query(
        "CREATE UNIQUE INDEX IF NOT EXISTS events_run_seq_uq ON events(run_id, seq) WHERE seq IS NOT NULL;",
    )
    .execute(pool)
    .await;
    // Speed up `/sessions/:id/messages` (events lookup by run_id + pagination by id).
    // Without this index, large `events` tables can make message listing appear to "hang".
    let _ = sqlx::query("CREATE INDEX IF NOT EXISTS events_run_id_id ON events(run_id, id);")
        .execute(pool)
        .await;
    let _ = sqlx::query("CREATE INDEX IF NOT EXISTS events_ts ON events(ts);")
        .execute(pool)
        .await;
    let _ =
        sqlx::query("UPDATE runs SET last_active_at = started_at WHERE last_active_at IS NULL;")
            .execute(pool)
            .await;
    ensure_host_guards(pool).await?;
    ensure_project_schema(pool).await?;
    ensure_thread_schema(pool).await?;

    Ok(())
}

async fn ensure_host_guards(pool: &Db) -> anyhow::Result<()> {
    sqlx::query(
        r#"
CREATE TRIGGER IF NOT EXISTS hosts_token_grace_pair_insert
BEFORE INSERT ON hosts
WHEN (NEW.token_hash_prev IS NULL) != (NEW.grace_until IS NULL)
BEGIN
  SELECT RAISE(ABORT, 'hosts token grace fields must be both present or both absent');
END;
"#,
    )
    .execute(pool)
    .await?;
    sqlx::query(
        r#"
CREATE TRIGGER IF NOT EXISTS hosts_token_grace_pair_update
BEFORE UPDATE OF token_hash_prev, grace_until ON hosts
WHEN (NEW.token_hash_prev IS NULL) != (NEW.grace_until IS NULL)
BEGIN
  SELECT RAISE(ABORT, 'hosts token grace fields must be both present or both absent');
END;
"#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

const IMMUTABLE_TRIGGER_SQL: &str = "CREATE TRIGGER IF NOT EXISTS runs_project_id_immutable BEFORE UPDATE OF project_id ON runs WHEN OLD.project_id != NEW.project_id BEGIN SELECT RAISE(ABORT, 'runs.project_id is immutable'); END;";

#[derive(sqlx::FromRow)]
struct HostCwdRow {
    host_id: String,
    cwd: String,
}

fn new_project_id() -> String {
    format!("proj_{}", uuid::Uuid::new_v4().simple())
}

fn default_project_name(root_path: &str) -> String {
    let path = Path::new(root_path);
    path.file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| root_path.to_string())
}

async fn find_or_create_folder_project_tx(
    conn: &mut sqlx::SqliteConnection,
    host_id: &str,
    cwd: &str,
    now: &str,
) -> anyhow::Result<String> {
    if let Some(id) =
        sqlx::query_scalar::<_, String>("SELECT id FROM projects WHERE host_id=?1 AND root_path=?2")
            .bind(host_id)
            .bind(cwd)
            .fetch_optional(&mut *conn)
            .await?
    {
        return Ok(id);
    }
    let id = new_project_id();
    let name = default_project_name(cwd);
    sqlx::query(
        "INSERT INTO projects (id, host_id, root_path, name, kind, git_remote, default_branch, created_at, last_active_at, archived_at) VALUES (?1,?2,?3,?4,'folder',NULL,NULL,?5,NULL,NULL)",
    )
    .bind(&id)
    .bind(host_id)
    .bind(cwd)
    .bind(&name)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

async fn ensure_project_schema(pool: &Db) -> anyhow::Result<()> {
    let has_project_id: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM pragma_table_info('runs') WHERE name = 'project_id'",
    )
    .fetch_one(pool)
    .await?;
    if has_project_id == 0 {
        sqlx::query("DROP TRIGGER IF EXISTS runs_project_id_immutable")
            .execute(pool)
            .await?;
        sqlx::query("ALTER TABLE runs ADD COLUMN project_id TEXT NOT NULL DEFAULT ''")
            .execute(pool)
            .await?;
    }

    let now = Utc::now().to_rfc3339();
    let mut tx = pool.begin().await?;
    sqlx::query("DROP TRIGGER IF EXISTS runs_project_id_immutable")
        .execute(&mut *tx)
        .await?;
    let missing = sqlx::query_as::<_, HostCwdRow>(
        "SELECT DISTINCT host_id, cwd FROM runs WHERE project_id IS NULL OR project_id = ''",
    )
    .fetch_all(&mut *tx)
    .await?;
    for row in missing {
        let project_id =
            find_or_create_folder_project_tx(&mut tx, &row.host_id, &row.cwd, &now).await?;
        sqlx::query(
            "UPDATE runs SET project_id=?1 WHERE host_id=?2 AND cwd=?3 AND (project_id IS NULL OR project_id = '')",
        )
        .bind(&project_id)
        .bind(&row.host_id)
        .bind(&row.cwd)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE projects SET last_active_at = (SELECT MAX(COALESCE(r.last_active_at, r.started_at)) FROM runs r WHERE r.project_id = projects.id) WHERE last_active_at IS NULL AND EXISTS (SELECT 1 FROM runs r WHERE r.project_id = projects.id)",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    sqlx::query(IMMUTABLE_TRIGGER_SQL).execute(pool).await?;
    Ok(())
}

const IMMUTABLE_THREAD_TRIGGER_SQL: &str = "CREATE TRIGGER IF NOT EXISTS runs_thread_id_immutable BEFORE UPDATE OF thread_id ON runs WHEN OLD.thread_id != NEW.thread_id BEGIN SELECT RAISE(ABORT, 'runs.thread_id is immutable'); END;";
const THREAD_REQUIRED_INSERT_TRIGGER_SQL: &str = "CREATE TRIGGER IF NOT EXISTS runs_thread_id_required_insert BEFORE INSERT ON runs WHEN NEW.thread_id IS NULL OR TRIM(NEW.thread_id) = '' BEGIN SELECT RAISE(ABORT, 'runs.thread_id is required'); END;";
const SINGLE_ACTIVE_RUN_INDEX_SQL: &str = "CREATE UNIQUE INDEX IF NOT EXISTS runs_thread_single_active ON runs(thread_id) WHERE status IN ('running','awaiting_input','awaiting_approval');";

fn new_thread_id() -> String {
    format!("thr_{}", uuid::Uuid::new_v4().simple())
}

fn new_provider_session_id() -> String {
    format!("ps_{}", uuid::Uuid::new_v4().simple())
}

async fn ensure_thread_schema(pool: &Db) -> anyhow::Result<()> {
    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS threads (
  id TEXT PRIMARY KEY NOT NULL,
  project_id TEXT NOT NULL,
  title TEXT,
  created_at TEXT NOT NULL,
  last_active_at TEXT
);
"#,
    )
    .execute(pool)
    .await?;
    sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS provider_sessions (
  id TEXT PRIMARY KEY NOT NULL,
  thread_id TEXT NOT NULL,
  host_id TEXT NOT NULL,
  provider TEXT NOT NULL,
  native_session_id TEXT NOT NULL,
  locator_kind TEXT NOT NULL CHECK(locator_kind IN ('provider_api','transcript_file')),
  locator TEXT NOT NULL,
  title TEXT,
  cwd TEXT,
  created_at TEXT NOT NULL,
  last_seen_at TEXT,
  UNIQUE(host_id, provider, native_session_id)
);
"#,
    )
    .execute(pool)
    .await?;
    let _ = sqlx::query("CREATE INDEX IF NOT EXISTS threads_project_id ON threads(project_id);")
        .execute(pool)
        .await;
    let _ = sqlx::query(
        "CREATE INDEX IF NOT EXISTS provider_sessions_thread_id ON provider_sessions(thread_id);",
    )
    .execute(pool)
    .await;
    let _ = sqlx::query(
        r#"
CREATE TABLE IF NOT EXISTS thread_inputs (
  thread_id TEXT NOT NULL,
  input_id TEXT NOT NULL,
  run_id TEXT NOT NULL,
  result_json TEXT NOT NULL,
  created_at TEXT NOT NULL,
  PRIMARY KEY (thread_id, input_id)
);
"#,
    )
    .execute(pool)
    .await;

    let has_ps_col: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM pragma_table_info('runs') WHERE name = 'provider_session_id'",
    )
    .fetch_one(pool)
    .await?;
    if has_ps_col == 0 {
        sqlx::query("ALTER TABLE runs ADD COLUMN provider_session_id TEXT;")
            .execute(pool)
            .await?;
    }
    let has_thread_col: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM pragma_table_info('runs') WHERE name = 'thread_id'",
    )
    .fetch_one(pool)
    .await?;
    if has_thread_col == 0 {
        sqlx::query("ALTER TABLE runs ADD COLUMN thread_id TEXT NOT NULL DEFAULT ''")
            .execute(pool)
            .await?;
    }

    let now = Utc::now().to_rfc3339();
    let mut tx = pool.begin().await?;
    sqlx::query("DROP TRIGGER IF EXISTS runs_thread_id_immutable")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DROP TRIGGER IF EXISTS runs_thread_id_required_insert")
        .execute(&mut *tx)
        .await?;

    // One-time (idempotent) migration: every legacy Run gets its own Thread.
    let unthreaded = sqlx::query_as::<_, (String, String, String, String, Option<String>)>(
        "SELECT id, project_id, started_at, COALESCE(project_id, ''), last_active_at FROM runs WHERE thread_id IS NULL OR TRIM(thread_id) = '' ORDER BY started_at ASC, id ASC",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (run_id, project_id, started_at, _project2, last_active_at) in unthreaded {
        let thread_id = new_thread_id();
        let created_at = if started_at.trim().is_empty() {
            now.clone()
        } else {
            started_at.clone()
        };
        let thread_active = last_active_at
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| created_at.clone());
        sqlx::query(
            "INSERT INTO threads (id, project_id, title, created_at, last_active_at) VALUES (?1, ?2, NULL, ?3, ?4)",
        )
        .bind(&thread_id)
        .bind(&project_id)
        .bind(&created_at)
        .bind(&thread_active)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE runs SET thread_id=?2 WHERE id=?1")
            .bind(&run_id)
            .bind(&thread_id)
            .execute(&mut *tx)
            .await?;
    }

    // Backfill Provider Session bindings from legacy opencode_session_id values
    // where no binding conflict exists.
    let legacy_sessions = sqlx::query_as::<_, (String, String, String, String, String, Option<String>)>(
        "SELECT id, thread_id, host_id, opencode_session_id, started_at, last_active_at FROM runs WHERE opencode_session_id IS NOT NULL AND TRIM(opencode_session_id) != '' AND (provider_session_id IS NULL OR TRIM(provider_session_id) = '') ORDER BY started_at ASC, id ASC",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (run_id, thread_id, host_id, native_session_id, started_at, last_active_at) in
        legacy_sessions
    {
        let existing = sqlx::query_as::<_, (String, String)>(
            "SELECT id, thread_id FROM provider_sessions WHERE host_id=?1 AND provider='opencode' AND native_session_id=?2",
        )
        .bind(&host_id)
        .bind(&native_session_id)
        .fetch_optional(&mut *tx)
        .await?;
        let ps_id = match existing {
            Some((id, bound_thread)) => {
                if bound_thread != thread_id {
                    continue;
                }
                id
            }
            None => {
                let ps_id = new_provider_session_id();
                let created = if started_at.trim().is_empty() {
                    now.clone()
                } else {
                    started_at.clone()
                };
                let last_seen = last_active_at
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| created.clone());
                sqlx::query(
                    "INSERT INTO provider_sessions (id, thread_id, host_id, provider, native_session_id, locator_kind, locator, title, cwd, created_at, last_seen_at) VALUES (?1, ?2, ?3, 'opencode', ?4, 'provider_api', ?4, NULL, NULL, ?5, ?6)",
                )
                .bind(&ps_id)
                .bind(&thread_id)
                .bind(&host_id)
                .bind(&native_session_id)
                .bind(&created)
                .bind(&last_seen)
                .execute(&mut *tx)
                .await?;
                ps_id
            }
        };
        sqlx::query("UPDATE runs SET provider_session_id=?2 WHERE id=?1")
            .bind(&run_id)
            .bind(&ps_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    sqlx::query(IMMUTABLE_THREAD_TRIGGER_SQL)
        .execute(pool)
        .await?;
    sqlx::query(THREAD_REQUIRED_INSERT_TRIGGER_SQL)
        .execute(pool)
        .await?;
    sqlx::query(SINGLE_ACTIVE_RUN_INDEX_SQL)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow, serde::Serialize, Clone, Debug)]
pub struct ThreadRow {
    pub id: String,
    pub project_id: String,
    pub title: Option<String>,
    pub created_at: String,
    pub last_active_at: Option<String>,
}

#[derive(sqlx::FromRow, serde::Serialize, Clone, Debug)]
pub struct ProviderSessionRow {
    pub id: String,
    pub thread_id: String,
    pub host_id: String,
    pub provider: String,
    pub native_session_id: String,
    pub locator_kind: String,
    pub locator: String,
    pub title: Option<String>,
    pub cwd: Option<String>,
    pub created_at: String,
    pub last_seen_at: Option<String>,
}

#[derive(sqlx::FromRow, Debug, Clone)]
pub struct ProviderSessionBindingRow {
    pub id: String,
    pub thread_id: String,
    pub host_id: String,
    pub provider: String,
    pub native_session_id: String,
    pub locator_kind: String,
    pub locator: String,
    pub title: Option<String>,
    pub cwd: Option<String>,
    pub thread_title: Option<String>,
    pub project_id: String,
    pub archived_at: Option<String>,
}

pub async fn find_provider_session_binding(
    pool: &Db,
    host_id: &str,
    provider: &str,
    native_session_id: &str,
) -> anyhow::Result<Option<ProviderSessionBindingRow>> {
    let row = sqlx::query_as::<_, ProviderSessionBindingRow>(
        r#"
SELECT ps.id, ps.thread_id, ps.host_id, ps.provider, ps.native_session_id,
       ps.locator_kind, ps.locator, ps.title, ps.cwd,
       t.title AS thread_title, t.project_id AS project_id, p.archived_at AS archived_at
FROM provider_sessions ps
JOIN threads t ON t.id = ps.thread_id
JOIN projects p ON p.id = t.project_id
WHERE ps.host_id=?1 AND ps.provider=?2 AND ps.native_session_id=?3
LIMIT 1
"#,
    )
    .bind(host_id)
    .bind(provider)
    .bind(native_session_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn get_thread(pool: &Db, thread_id: &str) -> anyhow::Result<Option<ThreadRow>> {
    let row = sqlx::query_as::<_, ThreadRow>(
        "SELECT id, project_id, title, created_at, last_active_at FROM threads WHERE id=?1 LIMIT 1",
    )
    .bind(thread_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn create_thread(
    pool: &Db,
    project_id: &str,
    title: Option<&str>,
    created_at: DateTime<Utc>,
) -> anyhow::Result<ThreadRow> {
    let id = new_thread_id();
    let ts = created_at.to_rfc3339();
    sqlx::query(
        "INSERT INTO threads (id, project_id, title, created_at, last_active_at) VALUES (?1, ?2, ?3, ?4, ?4)",
    )
    .bind(&id)
    .bind(project_id)
    .bind(title)
    .bind(&ts)
    .execute(pool)
    .await?;
    Ok(ThreadRow {
        id,
        project_id: project_id.to_string(),
        title: title.map(|s| s.to_string()),
        created_at: ts.clone(),
        last_active_at: Some(ts),
    })
}

pub const ACTIVE_RUN_STATUSES: [&str; 3] = ["running", "awaiting_input", "awaiting_approval"];

pub fn is_active_run_status(status: &str) -> bool {
    ACTIVE_RUN_STATUSES.contains(&status)
}

pub async fn list_runs_for_thread(pool: &Db, thread_id: &str) -> anyhow::Result<Vec<RunRow>> {
    let rows = sqlx::query_as::<_, RunRow>(
        r#"
SELECT
  id,
  host_id,
  project_id,
  thread_id,
  provider_session_id,
  tool,
  opencode_session_id,
  cwd,
  status,
  started_at,
  last_active_at,
  pending_request_id,
  pending_reason,
  pending_prompt,
  pending_op_tool,
  pending_op_args_summary,
  ended_at,
  exit_code,
  last_stderr,
  has_tool_error,
  session_todos
FROM runs
WHERE thread_id = ?1
ORDER BY started_at ASC, id ASC
"#,
    )
    .bind(thread_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct ThreadSummary {
    pub id: String,
    pub project_id: String,
    pub host_id: Option<String>,
    pub title: Option<String>,
    pub created_at: String,
    pub last_active_at: Option<String>,
    pub active_run_id: Option<String>,
    pub latest_run_id: Option<String>,
    pub run_count: i64,
    pub current_run: Option<RunRow>,
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct ThreadDetail {
    #[serde(flatten)]
    pub summary: ThreadSummary,
    pub runs: Vec<RunRow>,
}

fn summarize_thread(
    id: String,
    project_id: String,
    host_id: Option<String>,
    title: Option<String>,
    created_at: String,
    last_active_at: Option<String>,
    runs: Vec<RunRow>,
) -> (ThreadSummary, Vec<RunRow>) {
    let active_run_id = runs
        .iter()
        .find(|r| is_active_run_status(&r.status))
        .map(|r| r.id.clone());
    let latest_run_id = runs.last().map(|r| r.id.clone());
    let current_run = active_run_id
        .as_ref()
        .and_then(|id| runs.iter().find(|r| &r.id == id))
        .or_else(|| runs.last())
        .cloned();
    let run_count = runs.len() as i64;
    let summary = ThreadSummary {
        id,
        project_id,
        host_id,
        title,
        created_at,
        last_active_at,
        active_run_id,
        latest_run_id,
        run_count,
        current_run,
    };
    (summary, runs)
}

#[derive(sqlx::FromRow)]
struct ThreadBaseRow {
    id: String,
    project_id: String,
    host_id: Option<String>,
    title: Option<String>,
    created_at: String,
    last_active_at: Option<String>,
}

pub async fn list_thread_summaries(
    pool: &Db,
    project_id: Option<&str>,
    include_archived: bool,
    q: Option<&str>,
    limit: i64,
) -> anyhow::Result<Vec<ThreadSummary>> {
    let limit = limit.clamp(1, 500);
    let q_pattern = q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let rows = sqlx::query_as::<_, ThreadBaseRow>(
        r#"
SELECT t.id, t.project_id, p.host_id, t.title, t.created_at, t.last_active_at
FROM threads t
JOIN projects p ON p.id = t.project_id
WHERE (?1 IS NULL OR t.project_id = ?1)
  AND (?2 OR p.archived_at IS NULL)
  AND (?3 IS NULL OR LOWER(COALESCE(t.title, '')) LIKE ?3)
ORDER BY COALESCE(t.last_active_at, t.created_at) DESC, t.id ASC
LIMIT ?4
"#,
    )
    .bind(project_id)
    .bind(include_archived)
    .bind(q_pattern.as_deref())
    .bind(limit)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let runs = list_runs_for_thread(pool, &row.id).await?;
        let (summary, _) = summarize_thread(
            row.id,
            row.project_id,
            row.host_id,
            row.title,
            row.created_at,
            row.last_active_at,
            runs,
        );
        out.push(summary);
    }
    Ok(out)
}

pub async fn get_thread_detail(pool: &Db, thread_id: &str) -> anyhow::Result<Option<ThreadDetail>> {
    let row = sqlx::query_as::<_, ThreadBaseRow>(
        r#"
SELECT t.id, t.project_id, p.host_id, t.title, t.created_at, t.last_active_at
FROM threads t
JOIN projects p ON p.id = t.project_id
WHERE t.id = ?1
LIMIT 1
"#,
    )
    .bind(thread_id)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let runs = list_runs_for_thread(pool, thread_id).await?;
    let (summary, runs) = summarize_thread(
        row.id,
        row.project_id,
        row.host_id,
        row.title,
        row.created_at,
        row.last_active_at,
        runs,
    );
    Ok(Some(ThreadDetail { summary, runs }))
}

#[derive(sqlx::FromRow)]
pub struct ThreadMessageEventRow {
    pub id: i64,
    pub run_id: String,
    pub seq: Option<i64>,
    pub ts: String,
    pub r#type: String,
    pub actor: Option<String>,
    pub input_id: Option<String>,
    pub text: Option<String>,
    pub text_redacted: Option<String>,
    pub data_json: Option<String>,
}

/// Cross-Run Thread message projection ordered by global `events.id` ascending.
/// Uses `before_id`/`after_id` as stable global cursors.
pub async fn list_thread_message_events(
    pool: &Db,
    thread_id: &str,
    include_output: bool,
    before_id: Option<i64>,
    after_id: Option<i64>,
    limit: i64,
) -> anyhow::Result<Vec<ThreadMessageEventRow>> {
    let limit = limit.clamp(1, 500);
    let rows = sqlx::query_as::<_, ThreadMessageEventRow>(
        r#"
SELECT e.id AS id,
       e.run_id AS run_id,
       e.seq AS seq,
       e.ts AS ts,
       e.type AS type,
       e.actor AS actor,
       e.input_id AS input_id,
       e.text AS text,
       e.text_redacted AS text_redacted,
       e.data_json AS data_json
FROM events e
JOIN runs r ON r.id = e.run_id
WHERE r.thread_id = ?1
  AND (?2 OR e.type != 'run.output')
  AND e.type IN (
    'run.started',
    'run.output',
    'run.permission_requested',
    'run.permission_decided',
    'run.input',
    'run.exited',
    'run.context_cleared',
    'run.context',
    'run.compaction',
    'tool.call',
    'tool.result'
  )
  AND (?4 IS NULL OR e.id < ?4)
  AND (?5 IS NULL OR e.id > ?5)
ORDER BY e.id DESC
LIMIT ?3
"#,
    )
    .bind(thread_id)
    .bind(include_output)
    .bind(limit)
    .bind(before_id)
    .bind(after_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[derive(Debug, Clone)]
pub struct RunStartedRecord {
    pub thread_id: String,
    pub provider_session_id: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub async fn record_run_started(
    pool: &Db,
    run_id: &str,
    project_id: &str,
    host_id: &str,
    tool: &str,
    opencode_session_id: Option<&str>,
    cwd: &str,
    started_at: DateTime<Utc>,
    requested_thread_id: Option<&str>,
    requested_provider_session_id: Option<&str>,
    provider_session: Option<&relay_protocol::ProviderSessionDescriptor>,
) -> anyhow::Result<RunStartedRecord> {
    let started_str = started_at.to_rfc3339();
    let mut tx = pool.begin().await?;

    // Existing run: keep its immutable project/thread binding (idempotent retries).
    let existing_run = sqlx::query_as::<_, (String, String, Option<String>)>(
        "SELECT project_id, thread_id, provider_session_id FROM runs WHERE id=?1",
    )
    .bind(run_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (bound_project_id, thread_id) = match existing_run.as_ref() {
        Some((existing_project, existing_thread, _)) if !existing_project.is_empty() => {
            if existing_thread.trim().is_empty() {
                return Err(anyhow::anyhow!("existing run has no thread_id"));
            }
            (existing_project.clone(), existing_thread.clone())
        }
        _ => {
            let thread_id = if let Some(requested) =
                requested_thread_id.map(str::trim).filter(|s| !s.is_empty())
            {
                let row = sqlx::query_as::<_, (String, String)>(
                    "SELECT id, project_id FROM threads WHERE id=?1",
                )
                .bind(requested)
                .fetch_optional(&mut *tx)
                .await?;
                match row {
                    Some((id, thread_project_id)) => {
                        if thread_project_id != project_id {
                            anyhow::bail!("thread {id} belongs to another project");
                        }
                        id
                    }
                    None => {
                        // Server-preallocated Thread (unbound Provider Session resume):
                        // commit the Thread only when the host actually reports run.started.
                        if !relay_protocol::scalars::is_valid_identifier(requested) {
                            anyhow::bail!("invalid thread_id: {requested}");
                        }
                        sqlx::query(
                            "INSERT INTO threads (id, project_id, title, created_at, last_active_at) VALUES (?1, ?2, NULL, ?3, ?3)",
                        )
                        .bind(requested)
                        .bind(project_id)
                        .bind(&started_str)
                        .execute(&mut *tx)
                        .await?;
                        requested.to_string()
                    }
                }
            } else {
                let new_id = new_thread_id();
                sqlx::query(
                    "INSERT INTO threads (id, project_id, title, created_at, last_active_at) VALUES (?1, ?2, NULL, ?3, ?3)",
                )
                .bind(&new_id)
                .bind(project_id)
                .bind(&started_str)
                .execute(&mut *tx)
                .await?;
                new_id
            };
            (project_id.to_string(), thread_id)
        }
    };

    // Resolve/attach Provider Session when a descriptor is known (or legacy opencode id).
    let descriptor: Option<relay_protocol::ProviderSessionDescriptor> = match provider_session {
        Some(desc) => {
            relay_protocol::validate_provider_session_descriptor(desc)
                .map_err(|field| anyhow::anyhow!("invalid provider_session: {field}"))?;
            Some(desc.clone())
        }
        None => opencode_session_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|native| relay_protocol::ProviderSessionDescriptor {
                provider: relay_protocol::DEFAULT_PROVIDER.to_string(),
                native_session_id: native.to_string(),
                locator_kind: relay_protocol::ProviderSessionLocatorKind::ProviderApi,
                locator: native.to_string(),
                title: None,
                cwd: Some(cwd.to_string()),
            }),
    };

    let mut provider_session_id: Option<String> = match existing_run.as_ref() {
        Some((_, _, existing_ps)) => existing_ps.clone(),
        None => None,
    };
    if let Some(desc) = descriptor.as_ref() {
        let locator_kind = desc.locator_kind.as_str();
        let existing = sqlx::query_as::<_, (String, String)>(
            "SELECT id, thread_id FROM provider_sessions WHERE host_id=?1 AND provider=?2 AND native_session_id=?3",
        )
        .bind(host_id)
        .bind(&desc.provider)
        .bind(&desc.native_session_id)
        .fetch_optional(&mut *tx)
        .await?;
        let ps_id = match existing {
            Some((id, bound_thread)) => {
                if bound_thread != thread_id {
                    anyhow::bail!("provider session already bound to another thread");
                }
                if let Some(requested) = requested_provider_session_id
                    && requested != id
                {
                    anyhow::bail!("provider_session_id does not match existing binding");
                }
                sqlx::query(
                    "UPDATE provider_sessions SET last_seen_at=?2, title=COALESCE(?3, title), cwd=COALESCE(?4, cwd) WHERE id=?1",
                )
                .bind(&id)
                .bind(&started_str)
                .bind(desc.title.as_deref())
                .bind(desc.cwd.as_deref())
                .execute(&mut *tx)
                .await?;
                id
            }
            None => {
                let ps_id = requested_provider_session_id
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(new_provider_session_id);
                if !relay_protocol::scalars::is_valid_identifier(&ps_id) {
                    anyhow::bail!("invalid provider_session_id");
                }
                let exists_id: i64 =
                    sqlx::query_scalar("SELECT COUNT(*) FROM provider_sessions WHERE id=?1")
                        .bind(&ps_id)
                        .fetch_one(&mut *tx)
                        .await?;
                if exists_id > 0 {
                    anyhow::bail!("provider_session_id already exists");
                }
                sqlx::query(
                    "INSERT INTO provider_sessions (id, thread_id, host_id, provider, native_session_id, locator_kind, locator, title, cwd, created_at, last_seen_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
                )
                .bind(&ps_id)
                .bind(&thread_id)
                .bind(host_id)
                .bind(&desc.provider)
                .bind(&desc.native_session_id)
                .bind(locator_kind)
                .bind(&desc.locator)
                .bind(desc.title.as_deref())
                .bind(desc.cwd.as_deref())
                .bind(&started_str)
                .execute(&mut *tx)
                .await?;
                ps_id
            }
        };
        provider_session_id = Some(ps_id);
    } else if let Some(requested) = requested_provider_session_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let row = sqlx::query_as::<_, (String, String, String)>(
            "SELECT id, thread_id, host_id FROM provider_sessions WHERE id=?1",
        )
        .bind(requested)
        .fetch_optional(&mut *tx)
        .await?;
        match row {
            Some((id, bound_thread, bound_host))
                if bound_thread == thread_id && bound_host == host_id =>
            {
                provider_session_id = Some(id);
            }
            Some(_) => anyhow::bail!("provider session binding conflict"),
            None => anyhow::bail!("unknown provider_session_id"),
        }
    }

    sqlx::query(
        r#"
INSERT INTO runs (
  id,
  project_id,
  host_id,
  thread_id,
  provider_session_id,
  tool,
  opencode_session_id,
  cwd,
  status,
  started_at,
  last_active_at,
  pending_request_id,
  pending_reason,
  pending_prompt,
  pending_op_tool,
  pending_op_args_summary,
  ended_at,
  exit_code,
  last_stderr,
  has_tool_error,
  session_todos
)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'running', ?9, ?9, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 0, NULL)
ON CONFLICT(id) DO UPDATE SET
  host_id=excluded.host_id,
  tool=excluded.tool,
  opencode_session_id=COALESCE(excluded.opencode_session_id, runs.opencode_session_id),
  provider_session_id=COALESCE(excluded.provider_session_id, runs.provider_session_id),
  cwd=excluded.cwd,
  status='running',
  started_at=excluded.started_at,
  last_active_at=excluded.last_active_at,
  ended_at=NULL,
  exit_code=NULL,
  last_stderr=NULL,
  has_tool_error=0,
  session_todos=NULL,
  pending_request_id=NULL,
  pending_reason=NULL,
  pending_prompt=NULL,
  pending_op_tool=NULL,
  pending_op_args_summary=NULL
"#,
    )
    .bind(run_id)
    .bind(&bound_project_id)
    .bind(host_id)
    .bind(&thread_id)
    .bind(provider_session_id.as_deref())
    .bind(tool)
    .bind(opencode_session_id)
    .bind(cwd)
    .bind(&started_str)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE threads SET last_active_at = CASE WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2 ELSE last_active_at END WHERE id=?1",
    )
    .bind(&thread_id)
    .bind(&started_str)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE projects SET last_active_at = CASE WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2 ELSE last_active_at END WHERE id=?1",
    )
    .bind(&bound_project_id)
    .bind(&started_str)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(RunStartedRecord {
        thread_id,
        provider_session_id,
    })
}

#[derive(sqlx::FromRow, serde::Serialize, Clone, Debug)]
pub struct ProjectRow {
    pub id: String,
    pub host_id: String,
    pub root_path: String,
    pub name: String,
    pub kind: String,
    pub git_remote: Option<String>,
    pub default_branch: Option<String>,
    pub created_at: String,
    pub last_active_at: Option<String>,
    pub archived_at: Option<String>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ProjectCounts {
    pub total_runs: i64,
    pub active_runs: i64,
    pub awaiting_runs: i64,
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct ProjectListItem {
    #[serde(flatten)]
    pub project: ProjectRow,
    pub counts: ProjectCounts,
}

pub async fn get_project(pool: &Db, project_id: &str) -> anyhow::Result<Option<ProjectRow>> {
    let row = sqlx::query_as::<_, ProjectRow>(
        "SELECT id, host_id, root_path, name, kind, git_remote, default_branch, created_at, last_active_at, archived_at FROM projects WHERE id=?1",
    )
    .bind(project_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn list_projects(
    pool: &Db,
    host_id: Option<&str>,
    include_archived: bool,
    q: Option<&str>,
    limit: i64,
) -> anyhow::Result<Vec<ProjectListItem>> {
    let limit = limit.clamp(1, 500);
    let host_filter = host_id.map(str::trim).filter(|s| !s.is_empty());
    let q_like = q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let include_archived_i = if include_archived { 1i64 } else { 0i64 };
    let rows = sqlx::query_as::<_, ProjectRow>(
        r#"
SELECT
  id,
  host_id,
  root_path,
  name,
  kind,
  git_remote,
  default_branch,
  created_at,
  COALESCE(last_active_at, (SELECT MAX(COALESCE(r.last_active_at, r.started_at)) FROM runs r WHERE r.project_id = projects.id)) AS last_active_at,
  archived_at
FROM projects
WHERE (?1 IS NULL OR host_id = ?1)
  AND (?2 = 1 OR archived_at IS NULL)
  AND (?3 IS NULL OR lower(name) LIKE ?3 OR lower(root_path) LIKE ?3 OR lower(COALESCE(git_remote, '')) LIKE ?3)
ORDER BY COALESCE(last_active_at, created_at) DESC, name ASC
LIMIT ?4
"#,
    )
    .bind(host_filter)
    .bind(include_archived_i)
    .bind(q_like.as_deref())
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for project in rows {
        let counts = sqlx::query_as::<_, (i64, i64, i64)>(
            r#"
SELECT
  COUNT(*),
  COALESCE(SUM(CASE WHEN status = 'running' THEN 1 ELSE 0 END), 0),
  COALESCE(SUM(CASE WHEN status IN ('awaiting_input', 'awaiting_approval') THEN 1 ELSE 0 END), 0)
FROM runs
WHERE project_id = ?1
"#,
        )
        .bind(&project.id)
        .fetch_one(pool)
        .await?;
        out.push(ProjectListItem {
            project,
            counts: ProjectCounts {
                total_runs: counts.0,
                active_runs: counts.1,
                awaiting_runs: counts.2,
            },
        });
    }
    Ok(out)
}

pub async fn upsert_project_from_resolved(
    pool: &Db,
    host_id: &str,
    root_path: &str,
    name: &str,
    kind: &str,
    git_remote: Option<&str>,
    default_branch: Option<&str>,
    now: DateTime<Utc>,
) -> anyhow::Result<ProjectRow> {
    if kind != "git" && kind != "folder" {
        anyhow::bail!("invalid project kind: {kind}");
    }
    let host_id = host_id.trim();
    let root_path = root_path.trim();
    let name = name.trim();
    if host_id.is_empty() {
        anyhow::bail!("missing host_id");
    }
    if root_path.is_empty() {
        anyhow::bail!("missing root_path");
    }
    if name.is_empty() {
        anyhow::bail!("missing project name");
    }
    let now_str = now.to_rfc3339();
    let mut tx = pool.begin().await?;

    let exact = sqlx::query_as::<_, ProjectRow>(
        "SELECT id, host_id, root_path, name, kind, git_remote, default_branch, created_at, last_active_at, archived_at FROM projects WHERE host_id=?1 AND root_path=?2",
    )
    .bind(host_id)
    .bind(root_path)
    .fetch_optional(&mut *tx)
    .await?;

    let target_id: String;
    let mut merged_ids: Vec<String> = Vec::new();

    if kind == "git" {
        let folders = sqlx::query_as::<_, ProjectRow>(
            "SELECT id, host_id, root_path, name, kind, git_remote, default_branch, created_at, last_active_at, archived_at FROM projects WHERE host_id=?1 AND kind='folder'",
        )
        .bind(host_id)
        .fetch_all(&mut *tx)
        .await?;
        let root = Path::new(root_path);
        let candidates: Vec<ProjectRow> = folders
            .into_iter()
            .filter(|p| Path::new(&p.root_path).starts_with(root))
            .collect();

        if let Some(existing) = exact {
            merged_ids = candidates
                .into_iter()
                .filter(|p| p.id != existing.id)
                .map(|p| p.id)
                .collect();
            let new_name = if existing.kind == "folder"
                && existing.name == default_project_name(&existing.root_path)
            {
                name.to_string()
            } else {
                existing.name.clone()
            };
            sqlx::query(
                "UPDATE projects SET root_path=?2, name=?3, kind='git', git_remote=?4, default_branch=?5 WHERE id=?1",
            )
            .bind(&existing.id)
            .bind(root_path)
            .bind(&new_name)
            .bind(git_remote)
            .bind(default_branch)
            .execute(&mut *tx)
            .await?;
            target_id = existing.id;
        } else if !candidates.is_empty() {
            let mut sorted = candidates;
            sorted.sort_by(|a, b| {
                a.created_at
                    .cmp(&b.created_at)
                    .then_with(|| a.id.cmp(&b.id))
            });
            let target = sorted.pop().expect("non-empty candidates");
            merged_ids = sorted.into_iter().map(|p| p.id).collect();
            let new_name = if target.name == default_project_name(&target.root_path) {
                name.to_string()
            } else {
                target.name.clone()
            };
            sqlx::query(
                "UPDATE projects SET root_path=?2, name=?3, kind='git', git_remote=?4, default_branch=?5 WHERE id=?1",
            )
            .bind(&target.id)
            .bind(root_path)
            .bind(&new_name)
            .bind(git_remote)
            .bind(default_branch)
            .execute(&mut *tx)
            .await?;
            target_id = target.id;
        } else {
            target_id = new_project_id();
            sqlx::query(
                "INSERT INTO projects (id, host_id, root_path, name, kind, git_remote, default_branch, created_at, last_active_at, archived_at) VALUES (?1,?2,?3,?4,'git',?5,?6,?7,NULL,NULL)",
            )
            .bind(&target_id)
            .bind(host_id)
            .bind(root_path)
            .bind(name)
            .bind(git_remote)
            .bind(default_branch)
            .bind(&now_str)
            .execute(&mut *tx)
            .await?;
        }
    } else if let Some(existing) = exact {
        // Folder ensure never downgrades a git project and never overwrites a user rename.
        target_id = existing.id;
    } else {
        target_id = new_project_id();
        sqlx::query(
            "INSERT INTO projects (id, host_id, root_path, name, kind, git_remote, default_branch, created_at, last_active_at, archived_at) VALUES (?1,?2,?3,?4,'folder',NULL,NULL,?5,NULL,NULL)",
        )
        .bind(&target_id)
        .bind(host_id)
        .bind(root_path)
        .bind(name)
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;
    }

    if !merged_ids.is_empty() {
        sqlx::query("DROP TRIGGER IF EXISTS runs_project_id_immutable")
            .execute(&mut *tx)
            .await?;
        for old_id in &merged_ids {
            sqlx::query("UPDATE runs SET project_id=?1 WHERE project_id=?2")
                .bind(&target_id)
                .bind(old_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM projects WHERE id=?1")
                .bind(old_id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(IMMUTABLE_TRIGGER_SQL).execute(&mut *tx).await?;
    }

    let project = sqlx::query_as::<_, ProjectRow>(
        "SELECT id, host_id, root_path, name, kind, git_remote, default_branch, created_at, last_active_at, archived_at FROM projects WHERE id=?1",
    )
    .bind(&target_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(project)
}

pub async fn rename_project(
    pool: &Db,
    project_id: &str,
    name: &str,
) -> anyhow::Result<Option<ProjectRow>> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        anyhow::bail!("name is required");
    }
    if trimmed.chars().count() > 200 {
        anyhow::bail!("name is too long");
    }
    if get_project(pool, project_id).await?.is_none() {
        return Ok(None);
    }
    sqlx::query("UPDATE projects SET name=?2 WHERE id=?1")
        .bind(project_id)
        .bind(trimmed)
        .execute(pool)
        .await?;
    get_project(pool, project_id).await
}

pub async fn archive_project(
    pool: &Db,
    project_id: &str,
    archived: bool,
    now: DateTime<Utc>,
) -> anyhow::Result<Option<ProjectRow>> {
    if get_project(pool, project_id).await?.is_none() {
        return Ok(None);
    }
    if archived {
        let ts = now.to_rfc3339();
        sqlx::query("UPDATE projects SET archived_at = COALESCE(archived_at, ?2) WHERE id=?1")
            .bind(project_id)
            .bind(&ts)
            .execute(pool)
            .await?;
    } else {
        sqlx::query("UPDATE projects SET archived_at = NULL WHERE id=?1")
            .bind(project_id)
            .execute(pool)
            .await?;
    }
    get_project(pool, project_id).await
}

pub async fn insert_event(
    pool: &Db,
    run_id: &str,
    seq: Option<i64>,
    ts: DateTime<Utc>,
    r#type: &str,
    stream: Option<&str>,
    actor: Option<&str>,
    input_id: Option<&str>,
    text: Option<&str>,
    text_redacted: Option<&str>,
    text_sha256: Option<&str>,
    data_json: Option<&str>,
) -> anyhow::Result<()> {
    sqlx::query(
        r#"
INSERT OR IGNORE INTO events (run_id, seq, ts, type, stream, actor, input_id, text, text_redacted, text_sha256, data_json)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
"#,
    )
    .bind(run_id)
    .bind(seq)
    .bind(ts.to_rfc3339())
    .bind(r#type)
    .bind(stream)
    .bind(actor)
    .bind(input_id)
    .bind(text)
    .bind(text_redacted)
    .bind(text_sha256)
    .bind(data_json)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn upsert_run_started(
    pool: &Db,
    run_id: &str,
    project_id: &str,
    host_id: &str,
    tool: &str,
    opencode_session_id: Option<&str>,
    cwd: &str,
    started_at: DateTime<Utc>,
) -> anyhow::Result<()> {
    record_run_started(
        pool,
        run_id,
        project_id,
        host_id,
        tool,
        opencode_session_id,
        cwd,
        started_at,
        None,
        None,
        None,
    )
    .await?;
    Ok(())
}

pub async fn set_run_opencode_session_id(
    pool: &Db,
    run_id: &str,
    opencode_session_id: &str,
    ts: DateTime<Utc>,
) -> anyhow::Result<()> {
    let ts_str = ts.to_rfc3339();
    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
UPDATE runs
SET opencode_session_id=?2,
    last_active_at = CASE
      WHEN last_active_at IS NULL OR last_active_at < ?3 THEN ?3
      ELSE last_active_at
    END
WHERE id=?1
"#,
    )
    .bind(run_id)
    .bind(opencode_session_id)
    .bind(&ts_str)
    .execute(&mut *tx)
    .await?;

    if let Some((thread_id, host_id, current_ps)) =
        sqlx::query_as::<_, (String, String, Option<String>)>(
            "SELECT thread_id, host_id, provider_session_id FROM runs WHERE id=?1",
        )
        .bind(run_id)
        .fetch_optional(&mut *tx)
        .await?
        && current_ps
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
        && relay_protocol::scalars::is_valid_identifier(opencode_session_id)
    {
        let existing = sqlx::query_as::<_, (String, String)>(
            "SELECT id, thread_id FROM provider_sessions WHERE host_id=?1 AND provider='opencode' AND native_session_id=?2",
        )
        .bind(&host_id)
        .bind(opencode_session_id)
        .fetch_optional(&mut *tx)
        .await?;
        let ps_id = match existing {
            Some((id, bound_thread)) if bound_thread == thread_id => Some(id),
            Some(_) => None,
            None => {
                let ps_id = new_provider_session_id();
                sqlx::query(
                    "INSERT INTO provider_sessions (id, thread_id, host_id, provider, native_session_id, locator_kind, locator, title, cwd, created_at, last_seen_at) VALUES (?1, ?2, ?3, 'opencode', ?4, 'provider_api', ?4, NULL, NULL, ?5, ?5)",
                )
                .bind(&ps_id)
                .bind(&thread_id)
                .bind(&host_id)
                .bind(opencode_session_id)
                .bind(&ts_str)
                .execute(&mut *tx)
                .await?;
                Some(ps_id)
            }
        };
        if let Some(ps_id) = ps_id {
            sqlx::query("UPDATE runs SET provider_session_id=?2 WHERE id=?1")
                .bind(run_id)
                .bind(&ps_id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

pub async fn touch_run_last_active(
    pool: &Db,
    run_id: &str,
    ts: DateTime<Utc>,
) -> anyhow::Result<()> {
    let ts = ts.to_rfc3339();
    sqlx::query(
        r#"
UPDATE runs
SET last_active_at = CASE
  WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2
  ELSE last_active_at
END
WHERE id=?1
"#,
    )
    .bind(run_id)
    .bind(&ts)
    .execute(pool)
    .await?;
    let _ = sqlx::query(
        "UPDATE threads SET last_active_at = CASE WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2 ELSE last_active_at END WHERE id=(SELECT thread_id FROM runs WHERE id=?1)",
    )
    .bind(run_id)
    .bind(&ts)
    .execute(pool)
    .await;
    Ok(())
}

pub async fn mark_run_awaiting_input(
    pool: &Db,
    run_id: &str,
    ts: DateTime<Utc>,
) -> anyhow::Result<()> {
    let ts = ts.to_rfc3339();
    sqlx::query(
        r#"
UPDATE runs
SET status='awaiting_input',
    last_active_at = CASE
      WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2
      ELSE last_active_at
    END
WHERE id=?1
"#,
    )
    .bind(run_id)
    .bind(ts)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn mark_run_awaiting_approval(
    pool: &Db,
    run_id: &str,
    ts: DateTime<Utc>,
) -> anyhow::Result<()> {
    let ts = ts.to_rfc3339();
    sqlx::query(
        r#"
UPDATE runs
SET status='awaiting_approval',
    last_active_at = CASE
      WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2
      ELSE last_active_at
    END
WHERE id=?1
"#,
    )
    .bind(run_id)
    .bind(ts)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_run_pending_permission(
    pool: &Db,
    run_id: &str,
    ts: DateTime<Utc>,
    request_id: &str,
    reason: Option<&str>,
    prompt: Option<&str>,
    op_tool: Option<&str>,
    op_args_summary: Option<&str>,
) -> anyhow::Result<()> {
    let ts = ts.to_rfc3339();
    sqlx::query(
        r#"
UPDATE runs
SET status='awaiting_approval',
    last_active_at = CASE
      WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2
      ELSE last_active_at
    END,
    pending_request_id=?3,
    pending_reason=?4,
    pending_prompt=?5,
    pending_op_tool=?6,
    pending_op_args_summary=?7
WHERE id=?1
"#,
    )
    .bind(run_id)
    .bind(ts)
    .bind(request_id)
    .bind(reason)
    .bind(prompt)
    .bind(op_tool)
    .bind(op_args_summary)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn mark_run_running(pool: &Db, run_id: &str, ts: DateTime<Utc>) -> anyhow::Result<()> {
    let ts = ts.to_rfc3339();
    sqlx::query(
        r#"
UPDATE runs
SET status='running',
    last_active_at = CASE
      WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2
      ELSE last_active_at
    END,
    pending_request_id=NULL,
    pending_reason=NULL,
    pending_prompt=NULL,
    pending_op_tool=NULL,
    pending_op_args_summary=NULL
WHERE id=?1
"#,
    )
    .bind(run_id)
    .bind(ts)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn clear_run_pending_permission_by_request_id(
    pool: &Db,
    run_id: &str,
    ts: DateTime<Utc>,
    request_id: &str,
) -> anyhow::Result<()> {
    let ts = ts.to_rfc3339();
    sqlx::query(
        r#"
UPDATE runs
SET status='running',
    last_active_at = CASE
      WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2
      ELSE last_active_at
    END,
    pending_request_id=NULL,
    pending_reason=NULL,
    pending_prompt=NULL,
    pending_op_tool=NULL,
    pending_op_args_summary=NULL
WHERE id=?1 AND pending_request_id=?3
"#,
    )
    .bind(run_id)
    .bind(ts)
    .bind(request_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn finish_run(
    pool: &Db,
    run_id: &str,
    ended_at: DateTime<Utc>,
    exit_code: i64,
) -> anyhow::Result<()> {
    let ended_at_str = ended_at.to_rfc3339();
    sqlx::query(
        r#"
UPDATE runs
SET status='exited', ended_at=?2, exit_code=?3
WHERE id=?1
"#,
    )
    .bind(run_id)
    .bind(&ended_at_str)
    .bind(exit_code)
    .execute(pool)
    .await?;
    let _ = sqlx::query(
        r#"
UPDATE runs
SET last_active_at = CASE
  WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2
  ELSE last_active_at
END,
pending_request_id=NULL,
pending_reason=NULL,
pending_prompt=NULL,
pending_op_tool=NULL,
pending_op_args_summary=NULL
WHERE id=?1
"#,
    )
    .bind(run_id)
    .bind(&ended_at_str)
    .execute(pool)
    .await;
    Ok(())
}

/// Keep the trailing `max_chars` characters of stderr output for a run.
pub async fn append_run_stderr(
    pool: &Db,
    run_id: &str,
    chunk: &str,
    max_chars: usize,
) -> anyhow::Result<()> {
    if chunk.is_empty() || max_chars == 0 {
        return Ok(());
    }
    let keep = -(max_chars as i64);
    sqlx::query(
        r#"
UPDATE runs
SET last_stderr = substr(COALESCE(last_stderr, '') || ?2, ?3)
WHERE id=?1
"#,
    )
    .bind(run_id)
    .bind(chunk)
    .bind(keep)
    .execute(pool)
    .await?;
    Ok(())
}

/// Mark that this run produced at least one failed tool result (`ok=false`).
pub async fn mark_run_tool_error(pool: &Db, run_id: &str) -> anyhow::Result<()> {
    sqlx::query("UPDATE runs SET has_tool_error=1 WHERE id=?1")
        .bind(run_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Persist the latest structured OpenCode session todo list as JSON (`[]` is
/// structured-present-empty; `NULL` means structured todo is absent).
pub async fn set_run_session_todos(
    pool: &Db,
    run_id: &str,
    todos: &serde_json::Value,
) -> anyhow::Result<()> {
    let encoded = serde_json::to_string(todos)?;
    sqlx::query("UPDATE runs SET session_todos=?2 WHERE id=?1")
        .bind(run_id)
        .bind(encoded)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn mark_stale_runs_for_host(pool: &Db, host_id: &str) -> anyhow::Result<u64> {
    let res = sqlx::query(
        r#"
UPDATE runs
SET status='stale'
WHERE host_id=?1 AND status IN ('running', 'awaiting_input', 'awaiting_approval')
"#,
    )
    .bind(host_id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

pub async fn unstale_runs_for_host(pool: &Db, host_id: &str) -> anyhow::Result<u64> {
    let res = sqlx::query(
        r#"
UPDATE runs
SET status='running'
WHERE host_id=?1 AND status='stale'
"#,
    )
    .bind(host_id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

pub async fn host_last_seen_at(pool: &Db, host_id: &str) -> anyhow::Result<Option<String>> {
    let row = sqlx::query_scalar::<_, Option<String>>("SELECT last_seen_at FROM hosts WHERE id=?1")
        .bind(host_id)
        .fetch_optional(pool)
        .await?
        .flatten();
    Ok(row)
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct HostAuthRow {
    pub token_hash: String,
    pub token_hash_prev: Option<String>,
    pub grace_until: Option<String>,
}

pub async fn get_host_auth(pool: &Db, host_id: &str) -> anyhow::Result<Option<HostAuthRow>> {
    let row = sqlx::query_as::<_, HostAuthRow>(
        "SELECT token_hash, token_hash_prev, grace_until FROM hosts WHERE id=?1",
    )
    .bind(host_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn clear_host_grace(pool: &Db, host_id: &str) -> anyhow::Result<()> {
    sqlx::query(
        "UPDATE hosts SET token_hash_prev = NULL, grace_until = NULL WHERE id=?1 AND (token_hash_prev IS NOT NULL OR grace_until IS NOT NULL)",
    )
    .bind(host_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn store_host_hello(
    pool: &Db,
    host_id: &str,
    protocol_version: i64,
    capabilities_json: &str,
    now_rfc3339: &str,
) -> anyhow::Result<bool> {
    let res = sqlx::query(
        "UPDATE hosts SET protocol_version=?2, capabilities_json=?3, last_seen_at=?4 WHERE id=?1",
    )
    .bind(host_id)
    .bind(protocol_version)
    .bind(capabilities_json)
    .bind(now_rfc3339)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

/// Atomically move the current hash into `token_hash_prev` and install the new
/// hash plus future `grace_until`. Both grace columns move together, obeying
/// the DB pair trigger. Returns `Ok(None)` for unknown hosts.
pub async fn rotate_host_token(
    pool: &Db,
    host_id: &str,
    new_hash: &str,
    grace_until_rfc3339: &str,
) -> anyhow::Result<Option<()>> {
    anyhow::ensure!(!new_hash.is_empty(), "empty token hash");
    let mut tx = pool.begin().await?;
    let old_hash = sqlx::query_scalar::<_, String>("SELECT token_hash FROM hosts WHERE id=?1")
        .bind(host_id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(old_hash) = old_hash else {
        return Ok(None);
    };
    anyhow::ensure!(
        old_hash != new_hash,
        "new token must differ from current token"
    );
    sqlx::query("UPDATE hosts SET token_hash_prev=?2, token_hash=?3, grace_until=?4 WHERE id=?1")
        .bind(host_id)
        .bind(&old_hash)
        .bind(new_hash)
        .bind(grace_until_rfc3339)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Some(()))
}

pub async fn list_active_run_ids_for_host(pool: &Db, host_id: &str) -> anyhow::Result<Vec<String>> {
    let rows = sqlx::query_scalar::<_, String>(
        r#"
SELECT id FROM runs
WHERE host_id=?1 AND status IN ('running', 'awaiting_input', 'awaiting_approval')
ORDER BY COALESCE(last_active_at, started_at) DESC
"#,
    )
    .bind(host_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AppSessionRow {
    pub id: String,
    pub created_at: String,
    pub expires_at: String,
    pub revoked_at: Option<String>,
}

pub async fn create_app_session(
    pool: &Db,
    id: &str,
    token_hash: &str,
    created_at: &str,
    expires_at: &str,
) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO app_sessions (id, token_hash, created_at, expires_at, last_seen_at, revoked_at) VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
    )
    .bind(id)
    .bind(token_hash)
    .bind(created_at)
    .bind(expires_at)
    .bind(created_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn find_valid_app_session_by_token_hash(
    pool: &Db,
    token_hash: &str,
    now_rfc3339: &str,
) -> anyhow::Result<Option<AppSessionRow>> {
    let row = sqlx::query_as::<_, AppSessionRow>(
        "SELECT id, created_at, expires_at, revoked_at FROM app_sessions WHERE token_hash=?1 AND revoked_at IS NULL AND expires_at > ?2 LIMIT 1",
    )
    .bind(token_hash)
    .bind(now_rfc3339)
    .fetch_optional(pool)
    .await?;
    if let Some(ref session) = row {
        let _ = sqlx::query("UPDATE app_sessions SET last_seen_at=?2 WHERE id=?1")
            .bind(&session.id)
            .bind(now_rfc3339)
            .execute(pool)
            .await;
    }
    Ok(row)
}

pub async fn revoke_app_session(
    pool: &Db,
    session_id: &str,
    now_rfc3339: &str,
) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE app_sessions SET revoked_at=COALESCE(revoked_at, ?2) WHERE id=?1")
        .bind(session_id)
        .bind(now_rfc3339)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM push_subscriptions WHERE app_session_id=?1")
        .bind(session_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn cleanup_expired_app_data(pool: &Db, now_rfc3339: &str) -> anyhow::Result<u64> {
    let mut tx = pool.begin().await?;
    let res = sqlx::query(
        "DELETE FROM push_subscriptions WHERE app_session_id IN (SELECT id FROM app_sessions WHERE revoked_at IS NOT NULL OR expires_at <= ?1)",
    )
    .bind(now_rfc3339)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM pairing_codes WHERE expires_at <= ?1 OR used_at IS NOT NULL")
        .bind(now_rfc3339)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(res.rows_affected())
}

pub async fn create_pairing_code(
    pool: &Db,
    code_hash: &str,
    created_at: &str,
    expires_at: &str,
) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM pairing_codes WHERE expires_at <= ?1 OR used_at IS NOT NULL")
        .bind(created_at)
        .execute(pool)
        .await?;
    sqlx::query("INSERT INTO pairing_codes (code_hash, created_at, expires_at, used_at) VALUES (?1, ?2, ?3, NULL)")
        .bind(code_hash)
        .bind(created_at)
        .bind(expires_at)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn consume_pairing_code_and_create_session(
    pool: &Db,
    code_hash: &str,
    now_rfc3339: &str,
    session_id: &str,
    token_hash: &str,
    session_created_at: &str,
    session_expires_at: &str,
) -> anyhow::Result<bool> {
    let mut tx = pool.begin().await?;
    let res = sqlx::query(
        "UPDATE pairing_codes SET used_at=?2 WHERE code_hash=?1 AND used_at IS NULL AND expires_at > ?2",
    )
    .bind(code_hash)
    .bind(now_rfc3339)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() != 1 {
        tx.rollback().await?;
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO app_sessions (id, token_hash, created_at, expires_at, last_seen_at, revoked_at) VALUES (?1, ?2, ?3, ?4, ?3, NULL)",
    )
    .bind(session_id)
    .bind(token_hash)
    .bind(session_created_at)
    .bind(session_expires_at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PushSubscriptionRow {
    pub id: String,
    pub app_session_id: String,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    pub created_at: String,
    pub last_success_at: Option<String>,
}

pub async fn upsert_push_subscription(
    pool: &Db,
    id: &str,
    app_session_id: &str,
    endpoint: &str,
    p256dh: &str,
    auth: &str,
    created_at: &str,
) -> anyhow::Result<()> {
    sqlx::query(
        r#"
INSERT INTO push_subscriptions (id, app_session_id, endpoint, p256dh, auth, created_at, last_success_at)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL)
ON CONFLICT(endpoint) DO UPDATE SET
  app_session_id=excluded.app_session_id,
  p256dh=excluded.p256dh,
  auth=excluded.auth
"#,
    )
    .bind(id)
    .bind(app_session_id)
    .bind(endpoint)
    .bind(p256dh)
    .bind(auth)
    .bind(created_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn unsubscribe_push_subscription(
    pool: &Db,
    app_session_id: &str,
    endpoint: &str,
) -> anyhow::Result<bool> {
    let res = sqlx::query("DELETE FROM push_subscriptions WHERE app_session_id=?1 AND endpoint=?2")
        .bind(app_session_id)
        .bind(endpoint)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_push_subscription_by_endpoint(pool: &Db, endpoint: &str) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM push_subscriptions WHERE endpoint=?1")
        .bind(endpoint)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_active_push_subscriptions(
    pool: &Db,
    now_rfc3339: &str,
) -> anyhow::Result<Vec<PushSubscriptionRow>> {
    let rows = sqlx::query_as::<_, PushSubscriptionRow>(
        r#"
SELECT sub.id, sub.app_session_id, sub.endpoint, sub.p256dh, sub.auth, sub.created_at, sub.last_success_at
FROM push_subscriptions sub
JOIN app_sessions s ON s.id = sub.app_session_id
WHERE s.revoked_at IS NULL AND s.expires_at > ?1
ORDER BY sub.created_at ASC
"#,
    )
    .bind(now_rfc3339)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn mark_push_success(pool: &Db, endpoint: &str, now_rfc3339: &str) -> anyhow::Result<()> {
    sqlx::query("UPDATE push_subscriptions SET last_success_at=?2 WHERE endpoint=?1")
        .bind(endpoint)
        .bind(now_rfc3339)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn count_awaiting_approval(pool: &Db) -> anyhow::Result<i64> {
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM runs WHERE status='awaiting_approval'")
            .fetch_one(pool)
            .await?;
    Ok(count)
}

#[derive(sqlx::FromRow, serde::Serialize, Clone, Debug)]
pub struct RunRow {
    pub id: String,
    pub host_id: String,
    pub project_id: String,
    pub thread_id: String,
    pub provider_session_id: Option<String>,
    pub tool: String,
    pub opencode_session_id: Option<String>,
    pub cwd: String,
    pub status: String,
    pub started_at: String,
    pub last_active_at: Option<String>,
    pub pending_request_id: Option<String>,
    pub pending_reason: Option<String>,
    pub pending_prompt: Option<String>,
    pub pending_op_tool: Option<String>,
    pub pending_op_args_summary: Option<String>,
    pub ended_at: Option<String>,
    pub exit_code: Option<i64>,
    pub last_stderr: Option<String>,
    pub has_tool_error: bool,
    pub session_todos: Option<sqlx::types::Json<serde_json::Value>>,
}

pub async fn list_runs(pool: &Db) -> anyhow::Result<Vec<RunRow>> {
    let rows = sqlx::query_as::<_, RunRow>(
        r#"
SELECT
  id,
  host_id,
  project_id,
  thread_id,
  provider_session_id,
  tool,
  opencode_session_id,
  cwd,
  status,
  started_at,
  last_active_at,
  pending_request_id,
  pending_reason,
  pending_prompt,
  pending_op_tool,
  pending_op_args_summary,
  ended_at,
  exit_code,
  last_stderr,
  has_tool_error,
  session_todos
FROM runs
ORDER BY COALESCE(last_active_at, started_at) DESC
LIMIT 200
"#,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn get_run(pool: &Db, run_id: &str) -> anyhow::Result<Option<RunRow>> {
    let row = sqlx::query_as::<_, RunRow>(
        r#"
SELECT
  id,
  host_id,
  project_id,
  thread_id,
  provider_session_id,
  tool,
  opencode_session_id,
  cwd,
  status,
  started_at,
  last_active_at,
  pending_request_id,
  pending_reason,
  pending_prompt,
  pending_op_tool,
  pending_op_args_summary,
  ended_at,
  exit_code,
  last_stderr,
  has_tool_error,
  session_todos
FROM runs
WHERE id = ?1
LIMIT 1
"#,
    )
    .bind(run_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn list_recent_runs(pool: &Db, limit: i64) -> anyhow::Result<Vec<RunRow>> {
    let limit = limit.clamp(1, 200);
    let rows = sqlx::query_as::<_, RunRow>(
        r#"
SELECT
  id,
  host_id,
  project_id,
  thread_id,
  provider_session_id,
  tool,
  opencode_session_id,
  cwd,
  status,
  started_at,
  last_active_at,
  pending_request_id,
  pending_reason,
  pending_prompt,
  pending_op_tool,
  pending_op_args_summary,
  ended_at,
  exit_code,
  last_stderr,
  has_tool_error,
  session_todos
FROM runs
ORDER BY COALESCE(last_active_at, started_at) DESC
LIMIT ?1
"#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct HostRow {
    pub id: String,
    pub name: Option<String>,
    pub last_seen_at: Option<String>,
    pub protocol_version: Option<i64>,
    pub capabilities_json: Option<String>,
}

pub async fn list_hosts(pool: &Db) -> anyhow::Result<Vec<HostRow>> {
    let rows = sqlx::query_as::<_, HostRow>(
        r#"
SELECT id, name, last_seen_at, protocol_version, capabilities_json
FROM hosts
ORDER BY id ASC
LIMIT 200
"#,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[derive(sqlx::FromRow)]
pub struct MessageEventRow {
    pub id: i64,
    pub seq: Option<i64>,
    pub ts: String,
    pub r#type: String,
    pub actor: Option<String>,
    pub input_id: Option<String>,
    pub text: Option<String>,
    pub text_redacted: Option<String>,
    pub data_json: Option<String>,
}

pub async fn list_message_events(
    pool: &Db,
    run_id: &str,
    include_output: bool,
    before_id: Option<i64>,
    after_seq: Option<i64>,
    limit: i64,
) -> anyhow::Result<Vec<MessageEventRow>> {
    let limit = limit.clamp(1, 500);
    let rows = sqlx::query_as::<_, MessageEventRow>(
        r#"
SELECT id, seq, ts, type, actor, input_id, text, text_redacted, data_json
FROM events
WHERE run_id=?1
  AND (?2 OR type != 'run.output')
  AND type IN (
    'run.started',
    'run.output',
    'run.permission_requested',
    'run.permission_decided',
    'run.input',
    'run.exited',
    'run.context_cleared',
    'run.context',
    'run.compaction',
    'tool.call',
    'tool.result'
  )
  AND (?3 IS NULL OR id < ?3)
  AND (?5 IS NULL OR seq > ?5)
ORDER BY id DESC
LIMIT ?4
"#,
    )
    .bind(run_id)
    .bind(include_output)
    .bind(before_id)
    .bind(limit)
    .bind(after_seq)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    async fn legacy_db() -> Db {
        let db = connect("sqlite::memory:").await.unwrap();
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS hosts (id TEXT PRIMARY KEY NOT NULL, name TEXT, token_hash TEXT NOT NULL, last_seen_at TEXT);",
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            r#"
CREATE TABLE IF NOT EXISTS runs (
  id TEXT PRIMARY KEY NOT NULL,
  host_id TEXT NOT NULL,
  tool TEXT NOT NULL,
  opencode_session_id TEXT,
  cwd TEXT NOT NULL,
  status TEXT NOT NULL,
  started_at TEXT NOT NULL,
  last_active_at TEXT,
  pending_request_id TEXT,
  pending_reason TEXT,
  pending_prompt TEXT,
  pending_op_tool TEXT,
  pending_op_args_summary TEXT,
  ended_at TEXT,
  exit_code INTEGER
);
"#,
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS events (id INTEGER PRIMARY KEY AUTOINCREMENT, run_id TEXT NOT NULL, seq INTEGER, ts TEXT NOT NULL, type TEXT NOT NULL, stream TEXT, actor TEXT, input_id TEXT, text TEXT, text_redacted TEXT, text_sha256 TEXT, data_json TEXT);",
        )
        .execute(&db)
        .await
        .unwrap();
        for (id, host, cwd, started) in [
            ("run-a", "host-1", "/work/repo", "2026-01-01T00:00:00Z"),
            ("run-b", "host-1", "/work/repo", "2026-01-02T00:00:00Z"),
            ("run-c", "host-2", "/work/repo", "2026-01-01T00:00:00Z"),
            ("run-d", "host-1", "/work/repo/sub", "2026-01-03T00:00:00Z"),
        ] {
            sqlx::query(
                "INSERT INTO runs (id, host_id, tool, opencode_session_id, cwd, status, started_at) VALUES (?1, ?2, 'opencode', NULL, ?3, 'exited', ?4)",
            )
            .bind(id)
            .bind(host)
            .bind(cwd)
            .bind(started)
            .execute(&db)
            .await
            .unwrap();
        }
        db
    }

    #[tokio::test]
    async fn project_migration_backfills_folder_projects_and_is_idempotent() {
        let db = legacy_db().await;
        init(&db).await.unwrap();

        let first = list_projects(&db, None, true, None, 100).await.unwrap();
        assert_eq!(first.len(), 3);
        for item in &first {
            assert_eq!(item.project.kind, "folder");
            assert!(item.project.git_remote.is_none());
        }

        let a = get_run(&db, "run-a").await.unwrap().unwrap();
        let b = get_run(&db, "run-b").await.unwrap().unwrap();
        let c = get_run(&db, "run-c").await.unwrap().unwrap();
        let d = get_run(&db, "run-d").await.unwrap().unwrap();
        assert!(!a.project_id.is_empty());
        assert_eq!(a.project_id, b.project_id);
        assert_ne!(a.project_id, c.project_id);
        assert_ne!(a.project_id, d.project_id);

        let mut ids_first: Vec<String> = first.iter().map(|p| p.project.id.clone()).collect();
        ids_first.sort();

        init(&db).await.unwrap();
        let second = list_projects(&db, None, true, None, 100).await.unwrap();
        assert_eq!(second.len(), 3);
        let mut ids_second: Vec<String> = second.iter().map(|p| p.project.id.clone()).collect();
        ids_second.sort();
        assert_eq!(ids_first, ids_second);

        let duplicate = sqlx::query(
            "INSERT INTO projects (id, host_id, root_path, name, kind, created_at) VALUES ('proj_dup', 'host-1', '/work/repo', 'dup', 'folder', '2026-01-01T00:00:00Z')",
        )
        .execute(&db)
        .await;
        assert!(
            duplicate.is_err(),
            "unique(host_id, root_path) must reject duplicates"
        );

        let notnull: i64 = sqlx::query_scalar(
            "SELECT \"notnull\" FROM pragma_table_info('runs') WHERE name = 'project_id'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(notnull, 1);

        let err = sqlx::query("UPDATE runs SET project_id = 'proj_other' WHERE id = 'run-a'")
            .execute(&db)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("immutable"));
    }

    #[tokio::test]
    async fn project_upsert_is_idempotent_and_merges_folder_projects() {
        let db = connect("sqlite::memory:").await.unwrap();
        init(&db).await.unwrap();
        let now = Utc::now();

        let root_folder = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo",
            "repo",
            "folder",
            None,
            None,
            now,
        )
        .await
        .unwrap();
        let sub_folder = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo/sub",
            "sub",
            "folder",
            None,
            None,
            now,
        )
        .await
        .unwrap();
        let sibling = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo2",
            "repo2",
            "folder",
            None,
            None,
            now,
        )
        .await
        .unwrap();
        upsert_run_started(
            &db,
            "run-sub",
            &sub_folder.id,
            "host-1",
            "opencode",
            None,
            "/work/repo/sub",
            now,
        )
        .await
        .unwrap();

        let merged = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo",
            "repo",
            "git",
            Some("https://example.com/repo.git"),
            Some("main"),
            now,
        )
        .await
        .unwrap();
        assert_eq!(merged.id, root_folder.id);
        assert_eq!(merged.kind, "git");
        assert_eq!(
            merged.git_remote.as_deref(),
            Some("https://example.com/repo.git")
        );
        assert_eq!(merged.default_branch.as_deref(), Some("main"));
        assert!(get_project(&db, &sub_folder.id).await.unwrap().is_none());
        assert!(get_project(&db, &sibling.id).await.unwrap().is_some());
        let run = get_run(&db, "run-sub").await.unwrap().unwrap();
        assert_eq!(run.project_id, merged.id);

        let again = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo",
            "host-suggested",
            "git",
            None,
            None,
            now,
        )
        .await
        .unwrap();
        assert_eq!(again.id, merged.id);
        assert_eq!(again.name, "repo");

        // When no project exists at the git root yet, an existing nested folder
        // project is promoted in place (same id) and keeps its run links.
        let nested = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/other/sub",
            "sub",
            "folder",
            None,
            None,
            now,
        )
        .await
        .unwrap();
        upsert_run_started(
            &db,
            "run-nested",
            &nested.id,
            "host-1",
            "opencode",
            None,
            "/work/other/sub",
            now,
        )
        .await
        .unwrap();
        let promoted = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/other",
            "other",
            "git",
            None,
            None,
            now,
        )
        .await
        .unwrap();
        assert_eq!(promoted.id, nested.id);
        assert_eq!(promoted.root_path, "/work/other");
        assert_eq!(promoted.kind, "git");
        let run_nested = get_run(&db, "run-nested").await.unwrap().unwrap();
        assert_eq!(run_nested.project_id, promoted.id);

        let err = sqlx::query("UPDATE runs SET project_id = 'x' WHERE id = 'run-sub'")
            .execute(&db)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("immutable"));
    }

    #[tokio::test]
    async fn run_started_conflict_keeps_project_id() {
        let db = connect("sqlite::memory:").await.unwrap();
        init(&db).await.unwrap();
        let now = Utc::now();
        let p1 =
            upsert_project_from_resolved(&db, "host-1", "/work/a", "a", "folder", None, None, now)
                .await
                .unwrap();
        let p2 =
            upsert_project_from_resolved(&db, "host-1", "/work/b", "b", "folder", None, None, now)
                .await
                .unwrap();
        upsert_run_started(
            &db, "run-1", &p1.id, "host-1", "opencode", None, "/work/a", now,
        )
        .await
        .unwrap();
        upsert_run_started(
            &db, "run-1", &p2.id, "host-1", "opencode", None, "/work/b", now,
        )
        .await
        .unwrap();
        let row = get_run(&db, "run-1").await.unwrap().unwrap();
        assert_eq!(row.project_id, p1.id);
    }

    #[tokio::test]
    async fn project_rename_archive_and_list_counts() {
        let db = connect("sqlite::memory:").await.unwrap();
        init(&db).await.unwrap();
        let now = Utc::now();
        let p1 = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo",
            "repo",
            "git",
            None,
            Some("main"),
            now,
        )
        .await
        .unwrap();
        let p2 = upsert_project_from_resolved(
            &db,
            "host-2",
            "/work/repo",
            "repo",
            "git",
            None,
            Some("main"),
            now,
        )
        .await
        .unwrap();

        let renamed = rename_project(&db, &p1.id, "  新名字  ")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(renamed.name, "新名字");
        assert!(rename_project(&db, &p1.id, "  ").await.is_err());
        assert!(
            rename_project(&db, "proj_missing", "x")
                .await
                .unwrap()
                .is_none()
        );

        upsert_run_started(
            &db,
            "run-1",
            &p1.id,
            "host-1",
            "opencode",
            None,
            "/work/repo",
            now,
        )
        .await
        .unwrap();
        upsert_run_started(
            &db,
            "run-2",
            &p1.id,
            "host-1",
            "opencode",
            None,
            "/work/repo",
            now,
        )
        .await
        .unwrap();
        upsert_run_started(
            &db,
            "run-3",
            &p1.id,
            "host-1",
            "opencode",
            None,
            "/work/repo",
            now,
        )
        .await
        .unwrap();
        sqlx::query("UPDATE runs SET status = 'awaiting_approval' WHERE id = 'run-2'")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE runs SET status = 'exited' WHERE id = 'run-3'")
            .execute(&db)
            .await
            .unwrap();

        let all = list_projects(&db, None, false, None, 200).await.unwrap();
        assert_eq!(all.len(), 2);
        let item = all.iter().find(|p| p.project.id == p1.id).unwrap();
        assert_eq!(item.counts.total_runs, 3);
        assert_eq!(item.counts.active_runs, 1);
        assert_eq!(item.counts.awaiting_runs, 1);
        assert_eq!(
            list_projects(&db, Some("host-2"), false, None, 200)
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            list_projects(&db, None, false, Some("新名字"), 200)
                .await
                .unwrap()
                .len(),
            1
        );

        let archived = archive_project(&db, &p1.id, true, now)
            .await
            .unwrap()
            .unwrap();
        let first_ts = archived.archived_at.clone().unwrap();
        let archived_again =
            archive_project(&db, &p1.id, true, now + chrono::Duration::seconds(60))
                .await
                .unwrap()
                .unwrap();
        assert_eq!(
            archived_again.archived_at.as_deref(),
            Some(first_ts.as_str())
        );
        assert_eq!(
            list_projects(&db, None, false, None, 200)
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            list_projects(&db, None, true, None, 200)
                .await
                .unwrap()
                .len(),
            2
        );
        let unarchived = archive_project(&db, &p1.id, false, now)
            .await
            .unwrap()
            .unwrap();
        assert!(unarchived.archived_at.is_none());
        assert_eq!(p2.host_id, "host-2");
    }

    #[tokio::test]
    async fn host_migration_adds_columns_and_enforces_grace_pair_trigger() {
        let db = connect("sqlite::memory:").await.unwrap();
        sqlx::query(
            "CREATE TABLE hosts (id TEXT PRIMARY KEY NOT NULL, name TEXT, token_hash TEXT NOT NULL, last_seen_at TEXT)",
        )
        .execute(&db)
        .await
        .unwrap();
        init(&db).await.unwrap();

        let cols: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pragma_table_info('hosts') WHERE name IN ('token_hash_prev','grace_until','protocol_version','capabilities_json')",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(cols, 4);
        // Idempotent re-init.
        init(&db).await.unwrap();

        sqlx::query("INSERT INTO hosts (id, token_hash, last_seen_at) VALUES ('host-1','h-old','2026-01-01T00:00:00Z')")
            .execute(&db)
            .await
            .unwrap();
        let err = sqlx::query("UPDATE hosts SET token_hash_prev='h-old' WHERE id='host-1'")
            .execute(&db)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("both present") || err.to_string().contains("grace"));

        sqlx::query(
            "UPDATE hosts SET token_hash_prev='h-old', grace_until='2026-01-02T00:00:00Z' WHERE id='host-1'",
        )
        .execute(&db)
        .await
        .unwrap();
        let err = sqlx::query("UPDATE hosts SET grace_until=NULL WHERE id='host-1'")
            .execute(&db)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("both present") || err.to_string().contains("grace"));

        clear_host_grace(&db, "host-1").await.unwrap();
        let auth = get_host_auth(&db, "host-1").await.unwrap().unwrap();
        assert!(auth.token_hash_prev.is_none());
        assert!(auth.grace_until.is_none());
    }

    #[tokio::test]
    async fn host_hello_rotation_and_active_runs_helpers() {
        let db = connect("sqlite::memory:").await.unwrap();
        init(&db).await.unwrap();
        sqlx::query("INSERT INTO hosts (id, token_hash, last_seen_at) VALUES ('host-1','h-old','2026-01-01T00:00:00Z')")
            .execute(&db)
            .await
            .unwrap();

        let auth = get_host_auth(&db, "host-1").await.unwrap().unwrap();
        assert_eq!(auth.token_hash, "h-old");

        assert!(
            rotate_host_token(&db, "host-1", "h-old", "2099-01-01T00:00:00Z")
                .await
                .is_err()
        );
        assert!(
            rotate_host_token(&db, "missing", "h-new", "2099-01-01T00:00:00Z")
                .await
                .unwrap()
                .is_none()
        );
        rotate_host_token(&db, "host-1", "h-new", "2099-01-01T00:00:00Z")
            .await
            .unwrap()
            .unwrap();
        let auth = get_host_auth(&db, "host-1").await.unwrap().unwrap();
        assert_eq!(auth.token_hash, "h-new");
        assert_eq!(auth.token_hash_prev.as_deref(), Some("h-old"));
        assert_eq!(auth.grace_until.as_deref(), Some("2099-01-01T00:00:00Z"));

        assert!(
            store_host_hello(
                &db,
                "host-1",
                1,
                r#"["rpc.run.start"]"#,
                "2026-12-17T00:00:00Z"
            )
            .await
            .unwrap()
        );
        assert!(
            !store_host_hello(&db, "missing", 1, "[]", "2026-12-17T00:00:00Z")
                .await
                .unwrap()
        );
        let hosts = list_hosts(&db).await.unwrap();
        let h = hosts.iter().find(|h| h.id == "host-1").unwrap();
        assert_eq!(h.protocol_version, Some(1));
        assert_eq!(h.capabilities_json.as_deref(), Some(r#"["rpc.run.start"]"#));

        let now = Utc::now();
        let project =
            upsert_project_from_resolved(&db, "host-1", "/work", "work", "folder", None, None, now)
                .await
                .unwrap();
        for (run_id, status) in [
            ("run-running", "running"),
            ("run-awaiting", "awaiting_approval"),
            ("run-input", "awaiting_input"),
            ("run-exited", "exited"),
            ("run-stale", "stale"),
        ] {
            upsert_run_started(
                &db,
                run_id,
                &project.id,
                "host-1",
                "opencode",
                None,
                "/work",
                now,
            )
            .await
            .unwrap();
            sqlx::query("UPDATE runs SET status=?2 WHERE id=?1")
                .bind(run_id)
                .bind(status)
                .execute(&db)
                .await
                .unwrap();
        }
        let active = list_active_run_ids_for_host(&db, "host-1").await.unwrap();
        assert_eq!(active.len(), 3);
        assert!(active.contains(&"run-running".to_string()));
        assert!(active.contains(&"run-awaiting".to_string()));
        assert!(active.contains(&"run-input".to_string()));
        assert!(!active.contains(&"run-exited".to_string()));
        assert!(!active.contains(&"run-stale".to_string()));
    }
    #[tokio::test]
    async fn mobile_session_and_push_helpers_migrate_idempotently() {
        let db = legacy_db().await;
        init(&db).await.unwrap();
        init(&db).await.unwrap();
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='table' AND name IN ('app_sessions','pairing_codes','push_subscriptions') ORDER BY name",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(
            tables,
            vec!["app_sessions", "pairing_codes", "push_subscriptions"]
        );

        let now = Utc::now();
        let now_s = now.to_rfc3339();
        let exp_s = (now + chrono::Duration::seconds(300)).to_rfc3339();
        create_pairing_code(&db, "pair-hash", &now_s, &exp_s)
            .await
            .unwrap();
        assert!(
            consume_pairing_code_and_create_session(
                &db,
                "pair-hash",
                &now_s,
                "sess-1",
                "tok-hash",
                &now_s,
                &exp_s,
            )
            .await
            .unwrap()
        );
        assert!(
            !consume_pairing_code_and_create_session(
                &db,
                "pair-hash",
                &now_s,
                "sess-replay",
                "tok-replay",
                &now_s,
                &exp_s,
            )
            .await
            .unwrap()
        );
        let found = find_valid_app_session_by_token_hash(&db, "tok-hash", &now_s)
            .await
            .unwrap()
            .expect("session");
        assert_eq!(found.id, "sess-1");

        upsert_push_subscription(
            &db,
            "push-1",
            "sess-1",
            "https://push.test/a",
            &"A".repeat(87),
            &"B".repeat(22),
            &now_s,
        )
        .await
        .unwrap();
        let listed = list_active_push_subscriptions(&db, &now_s).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].app_session_id, "sess-1");
        assert!(
            !unsubscribe_push_subscription(&db, "other-session", "https://push.test/a")
                .await
                .unwrap()
        );
        assert!(
            unsubscribe_push_subscription(&db, "sess-1", "https://push.test/a")
                .await
                .unwrap()
        );

        upsert_push_subscription(
            &db,
            "push-2",
            "sess-1",
            "https://push.test/b",
            &"A".repeat(87),
            &"B".repeat(22),
            &now_s,
        )
        .await
        .unwrap();
        revoke_app_session(&db, "sess-1", &now_s).await.unwrap();
        assert!(
            find_valid_app_session_by_token_hash(&db, "tok-hash", &now_s)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            list_active_push_subscriptions(&db, &now_s)
                .await
                .unwrap()
                .is_empty()
        );

        upsert_run_started(
            &db,
            "run-pending",
            "proj-test",
            "host-1",
            "opencode",
            None,
            "/work",
            now,
        )
        .await
        .unwrap();
        set_run_pending_permission(
            &db,
            "run-pending",
            now,
            "req-pending",
            Some("permission"),
            Some("prompt"),
            Some("fs.write"),
            None,
        )
        .await
        .unwrap();
        assert_eq!(count_awaiting_approval(&db).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn legacy_runs_migrate_to_threads_and_provider_sessions_idempotently() {
        let db = legacy_db().await;
        sqlx::query("UPDATE runs SET opencode_session_id='ses_legacy_a' WHERE id='run-a'")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO events (run_id, seq, ts, type, text) VALUES ('run-a', 1, '2026-01-01T00:00:00Z', 'run.output', 'hello')",
        )
        .execute(&db)
        .await
        .unwrap();

        init(&db).await.unwrap();
        init(&db).await.unwrap();

        let thread_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM threads")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(thread_count, 4);
        let distinct_threads: i64 = sqlx::query_scalar(
            "SELECT COUNT(DISTINCT thread_id) FROM runs WHERE thread_id IS NOT NULL AND thread_id != ''",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(distinct_threads, 4);

        let run_a = get_run(&db, "run-a").await.unwrap().unwrap();
        assert!(run_a.thread_id.starts_with("thr_"));
        let thread = get_thread(&db, &run_a.thread_id).await.unwrap().unwrap();
        assert_eq!(thread.project_id, run_a.project_id);
        let ps_id = run_a
            .provider_session_id
            .clone()
            .expect("backfilled provider session");
        assert!(ps_id.starts_with("ps_"));
        let ps = sqlx::query_as::<_, ProviderSessionRow>(
            "SELECT id, thread_id, host_id, provider, native_session_id, locator_kind, locator, title, cwd, created_at, last_seen_at FROM provider_sessions WHERE id=?1",
        )
        .bind(&ps_id)
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(ps.thread_id, run_a.thread_id);
        assert_eq!(ps.host_id, "host-1");
        assert_eq!(ps.provider, "opencode");
        assert_eq!(ps.native_session_id, "ses_legacy_a");
        assert_eq!(ps.locator_kind, "provider_api");
        assert_eq!(ps.locator, "ses_legacy_a");

        let events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(events, 1);

        // Second init must be idempotent (no extra threads/sessions, same bindings).
        let threads_again: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM threads")
            .fetch_one(&db)
            .await
            .unwrap();
        let ps_again: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM provider_sessions")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(threads_again, 4);
        assert_eq!(ps_again, 1);
        let run_a_again = get_run(&db, "run-a").await.unwrap().unwrap();
        assert_eq!(run_a_again.thread_id, run_a.thread_id);
        assert_eq!(
            run_a_again.provider_session_id.as_deref(),
            Some(ps_id.as_str())
        );
    }

    #[tokio::test]
    async fn append_run_stderr_keeps_tail_and_marks_tool_error() {
        let db = connect("sqlite::memory:").await.unwrap();
        init(&db).await.unwrap();
        let now = Utc::now();
        let project = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo",
            "repo",
            "folder",
            None,
            None,
            now,
        )
        .await
        .unwrap();
        record_run_started(
            &db,
            "run-err",
            &project.id,
            "host-1",
            "opencode",
            None,
            "/work/repo",
            now,
            None,
            None,
            None,
        )
        .await
        .unwrap();

        append_run_stderr(&db, "run-err", &"é".repeat(250), 200)
            .await
            .unwrap();
        let row = get_run(&db, "run-err").await.unwrap().unwrap();
        let stderr = row.last_stderr.unwrap();
        assert_eq!(stderr.chars().count(), 200);
        assert_eq!(stderr, "é".repeat(200));
        assert!(!row.has_tool_error);

        append_run_stderr(&db, "run-err", "\nboom", 200)
            .await
            .unwrap();
        let row = get_run(&db, "run-err").await.unwrap().unwrap();
        let stderr = row.last_stderr.unwrap();
        assert_eq!(stderr.chars().count(), 200);
        assert!(stderr.ends_with("\nboom"));

        mark_run_tool_error(&db, "run-err").await.unwrap();
        let row = get_run(&db, "run-err").await.unwrap().unwrap();
        assert!(row.has_tool_error);
    }

    #[tokio::test]
    async fn set_run_session_todos_persists_json_and_resets_on_restart() {
        let db = connect("sqlite::memory:").await.unwrap();
        init(&db).await.unwrap();
        let now = Utc::now();
        let project = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo",
            "repo",
            "folder",
            None,
            None,
            now,
        )
        .await
        .unwrap();
        record_run_started(
            &db,
            "run-todo",
            &project.id,
            "host-1",
            "opencode",
            None,
            "/work/repo",
            now,
            None,
            None,
            None,
        )
        .await
        .unwrap();
        let row = get_run(&db, "run-todo").await.unwrap().unwrap();
        assert!(row.session_todos.is_none(), "fresh run has no structured todo");
        assert!(serde_json::to_value(&row).unwrap()["session_todos"].is_null());

        let todos = serde_json::json!([
            { "content": "阶段一", "status": "completed", "priority": "high" },
            { "content": "阶段二", "status": "in_progress", "priority": "medium" }
        ]);
        set_run_session_todos(&db, "run-todo", &todos).await.unwrap();
        let row = get_run(&db, "run-todo").await.unwrap().unwrap();
        let stored = row.session_todos.expect("stored todos").0;
        assert_eq!(stored, todos);
        assert!(row.last_stderr.is_none());

        set_run_session_todos(&db, "run-todo", &serde_json::json!([]))
            .await
            .unwrap();
        let row = get_run(&db, "run-todo").await.unwrap().unwrap();
        assert_eq!(row.session_todos.expect("structured empty").0, serde_json::json!([]));

        // Restarting the same run id clears structured todo.
        record_run_started(
            &db,
            "run-todo",
            &project.id,
            "host-1",
            "opencode",
            None,
            "/work/repo",
            now,
            None,
            None,
            None,
        )
        .await
        .unwrap();
        let row = get_run(&db, "run-todo").await.unwrap().unwrap();
        assert!(row.session_todos.is_none());
    }

    #[tokio::test]
    async fn thread_id_is_immutable_and_single_active_run_is_enforced() {
        let db = connect("sqlite::memory:").await.unwrap();
        init(&db).await.unwrap();
        let now = Utc::now();
        let project = upsert_project_from_resolved(
            &db,
            "host-1",
            "/work/repo",
            "repo",
            "folder",
            None,
            None,
            now,
        )
        .await
        .unwrap();

        let first = record_run_started(
            &db,
            "run-1",
            &project.id,
            "host-1",
            "opencode",
            None,
            "/work/repo",
            now,
            None,
            None,
            None,
        )
        .await
        .unwrap();
        assert!(first.thread_id.starts_with("thr_"));

        let err = sqlx::query("UPDATE runs SET thread_id='thr_other' WHERE id='run-1'")
            .execute(&db)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("immutable"));

        let err = record_run_started(
            &db,
            "run-2",
            &project.id,
            "host-1",
            "opencode",
            None,
            "/work/repo",
            now,
            Some(&first.thread_id),
            None,
            None,
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("UNIQUE") || err.to_string().contains("single active"));

        finish_run(&db, "run-1", now, 0).await.unwrap();
        let second = record_run_started(
            &db,
            "run-2",
            &project.id,
            "host-1",
            "opencode",
            None,
            "/work/repo",
            now,
            Some(&first.thread_id),
            None,
            None,
        )
        .await
        .unwrap();
        assert_eq!(second.thread_id, first.thread_id);

        // Inserting without thread_id is rejected by the DB guard.
        let err = sqlx::query(
            "INSERT INTO runs (id, host_id, project_id, thread_id, tool, cwd, status, started_at) VALUES ('run-bad','host-1',?1,'','opencode','/work/repo','exited',?2)",
        )
        .bind(&project.id)
        .bind(now.to_rfc3339())
        .execute(&db)
        .await
        .unwrap_err();
        assert!(err.to_string().contains("thread_id is required"));
    }

    #[tokio::test]
    async fn record_run_started_binds_provider_session_and_rejects_conflicts() {
        let db = connect("sqlite::memory:").await.unwrap();
        init(&db).await.unwrap();
        let now = Utc::now();
        let p1 =
            upsert_project_from_resolved(&db, "host-1", "/work/a", "a", "folder", None, None, now)
                .await
                .unwrap();
        let p2 =
            upsert_project_from_resolved(&db, "host-1", "/work/b", "b", "folder", None, None, now)
                .await
                .unwrap();
        let descriptor = relay_protocol::ProviderSessionDescriptor {
            provider: "opencode".into(),
            native_session_id: "ses_native_1".into(),
            locator_kind: relay_protocol::ProviderSessionLocatorKind::ProviderApi,
            locator: "ses_native_1".into(),
            title: Some("fix login".into()),
            cwd: Some("/work/a".into()),
        };

        let descriptor_pre = relay_protocol::ProviderSessionDescriptor {
            provider: "opencode".into(),
            native_session_id: "ses_pre_1".into(),
            locator_kind: relay_protocol::ProviderSessionLocatorKind::ProviderApi,
            locator: "ses_pre_1".into(),
            title: None,
            cwd: Some("/work/a".into()),
        };
        // Server-preallocated Thread/Provider Session ids commit together with run.started.
        let pre = record_run_started(
            &db,
            "run-pre",
            &p1.id,
            "host-1",
            "opencode",
            None,
            "/work/a",
            now,
            Some("thr_preallocated"),
            Some("ps_preallocated"),
            Some(&descriptor_pre),
        )
        .await
        .unwrap();
        assert_eq!(pre.thread_id, "thr_preallocated");
        assert_eq!(pre.provider_session_id.as_deref(), Some("ps_preallocated"));
        assert!(get_thread(&db, "thr_preallocated").await.unwrap().is_some());
        finish_run(&db, "run-pre", now, 0).await.unwrap();

        // A second preallocated thread cannot duplicate the same native Provider Session.
        let dup = record_run_started(
            &db,
            "run-pre-dup",
            &p1.id,
            "host-1",
            "opencode",
            None,
            "/work/a",
            now,
            Some("thr_preallocated_2"),
            Some("ps_preallocated_2"),
            Some(&descriptor_pre),
        )
        .await;
        assert!(dup.is_err());
        let first = record_run_started(
            &db,
            "run-a",
            &p1.id,
            "host-1",
            "opencode",
            None,
            "/work/a",
            now,
            None,
            None,
            Some(&descriptor),
        )
        .await
        .unwrap();
        let ps_id = first
            .provider_session_id
            .clone()
            .expect("provider session bound");
        let row = get_run(&db, "run-a").await.unwrap().unwrap();
        assert_eq!(row.thread_id, first.thread_id);
        assert_eq!(row.provider_session_id.as_deref(), Some(ps_id.as_str()));

        // Same thread + same provider session after run ended reuses the binding.
        finish_run(&db, "run-a", now, 0).await.unwrap();
        let second = record_run_started(
            &db,
            "run-a2",
            &p1.id,
            "host-1",
            "opencode",
            None,
            "/work/a",
            now,
            Some(&first.thread_id),
            Some(&ps_id),
            Some(&descriptor),
        )
        .await
        .unwrap();
        assert_eq!(second.thread_id, first.thread_id);
        assert_eq!(second.provider_session_id.as_deref(), Some(ps_id.as_str()));
        let ps_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM provider_sessions")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(ps_count, 2);

        // The same native provider session cannot bind to a second Thread.
        let conflict = record_run_started(
            &db,
            "run-b",
            &p2.id,
            "host-1",
            "opencode",
            None,
            "/work/b",
            now,
            None,
            None,
            Some(&descriptor),
        )
        .await
        .unwrap_err();
        assert!(conflict.to_string().contains("another thread"));
        assert!(get_run(&db, "run-b").await.unwrap().is_none());

        // Invalid preallocated Thread id is rejected without persisting a Run.
        let bad_thread = record_run_started(
            &db,
            "run-x",
            &p1.id,
            "host-1",
            "opencode",
            None,
            "/work/a",
            now,
            Some("thr bad"),
            None,
            None,
        )
        .await
        .unwrap_err();
        assert!(bad_thread.to_string().contains("invalid thread_id"));
        assert!(get_run(&db, "run-x").await.unwrap().is_none());

        // Direct duplicate insert violates the unique binding constraint.
        let err = sqlx::query(
            "INSERT INTO provider_sessions (id, thread_id, host_id, provider, native_session_id, locator_kind, locator, created_at) VALUES ('ps_dup', 'thr_other', 'host-1', 'opencode', 'ses_native_1', 'provider_api', 'ses_native_1', ?1)",
        )
        .bind(now.to_rfc3339())
        .execute(&db)
        .await
        .unwrap_err();
        assert!(err.to_string().to_lowercase().contains("unique"));
    }

    #[tokio::test]
    async fn late_opencode_session_id_binds_provider_session_once() {
        let db = connect("sqlite::memory:").await.unwrap();
        init(&db).await.unwrap();
        let now = Utc::now();
        let project =
            upsert_project_from_resolved(&db, "host-1", "/work/a", "a", "folder", None, None, now)
                .await
                .unwrap();
        let rec = record_run_started(
            &db,
            "run-late",
            &project.id,
            "host-1",
            "opencode",
            None,
            "/work/a",
            now,
            None,
            None,
            None,
        )
        .await
        .unwrap();
        assert!(rec.provider_session_id.is_none());
        set_run_opencode_session_id(&db, "run-late", "ses_late_1", now)
            .await
            .unwrap();
        set_run_opencode_session_id(&db, "run-late", "ses_late_1", now)
            .await
            .unwrap();
        let row = get_run(&db, "run-late").await.unwrap().unwrap();
        let ps_id = row.provider_session_id.expect("late binding");
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM provider_sessions")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(count, 1);
        let thread_id: String =
            sqlx::query_scalar("SELECT thread_id FROM provider_sessions WHERE id=?1")
                .bind(&ps_id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(thread_id, rec.thread_id);
    }
}

/// Commit the Thread + Provider Session binding for a successful unbound
/// resume before returning to the client (closes the concurrent-resume race
/// while host `run.started` may still be in flight; idempotent with it).
#[allow(clippy::too_many_arguments)]
pub async fn ensure_provider_session_binding(
    pool: &Db,
    thread_id: &str,
    project_id: &str,
    provider_session_id: &str,
    host_id: &str,
    provider_session: &relay_protocol::ProviderSessionDescriptor,
    ts: DateTime<Utc>,
    thread_title: Option<&str>,
) -> anyhow::Result<()> {
    let ts_str = ts.to_rfc3339();
    let mut tx = pool.begin().await?;
    let existing_thread: Option<(String,)> =
        sqlx::query_as("SELECT project_id FROM threads WHERE id=?1")
            .bind(thread_id)
            .fetch_optional(&mut *tx)
            .await?;
    match existing_thread {
        Some((existing_project,)) if existing_project != project_id => {
            anyhow::bail!("thread {thread_id} belongs to another project");
        }
        Some(_) => {}
        None => {
            sqlx::query(
                "INSERT INTO threads (id, project_id, title, created_at, last_active_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            )
            .bind(thread_id)
            .bind(project_id)
            .bind(thread_title)
            .bind(&ts_str)
            .execute(&mut *tx)
            .await?;
        }
    }
    let locator_kind = match provider_session.locator_kind {
        relay_protocol::ProviderSessionLocatorKind::ProviderApi => "provider_api",
        relay_protocol::ProviderSessionLocatorKind::TranscriptFile => "transcript_file",
    };
    sqlx::query(
        r#"
INSERT OR IGNORE INTO provider_sessions
  (id, thread_id, host_id, provider, native_session_id, locator_kind, locator, title, cwd, created_at, last_seen_at)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)
"#,
    )
    .bind(provider_session_id)
    .bind(thread_id)
    .bind(host_id)
    .bind(&provider_session.provider)
    .bind(&provider_session.native_session_id)
    .bind(locator_kind)
    .bind(&provider_session.locator)
    .bind(provider_session.title.as_deref())
    .bind(provider_session.cwd.as_deref())
    .bind(&ts_str)
    .execute(&mut *tx)
    .await?;
    let bound: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT thread_id, host_id, provider, native_session_id FROM provider_sessions WHERE id=?1",
    )
    .bind(provider_session_id)
    .fetch_optional(&mut *tx)
    .await?;
    match bound {
        Some((tid, hid, prov, native))
            if tid == thread_id
                && hid == host_id
                && prov == provider_session.provider
                && native == provider_session.native_session_id => {}
        Some(_) => anyhow::bail!("provider_session binding conflict"),
        None => anyhow::bail!("provider_session binding was not created"),
    }
    tx.commit().await?;
    Ok(())
}

pub async fn get_provider_session(
    pool: &Db,
    provider_session_id: &str,
) -> anyhow::Result<Option<ProviderSessionRow>> {
    let row = sqlx::query_as::<_, ProviderSessionRow>(
        r#"
SELECT id, thread_id, host_id, provider, native_session_id, locator_kind, locator, title, cwd, created_at, last_seen_at
FROM provider_sessions WHERE id=?1 LIMIT 1
"#,
    )
    .bind(provider_session_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn get_thread_input_result(
    pool: &Db,
    thread_id: &str,
    input_id: &str,
) -> anyhow::Result<Option<(String, String)>> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT run_id, result_json FROM thread_inputs WHERE thread_id=?1 AND input_id=?2",
    )
    .bind(thread_id)
    .bind(input_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn store_thread_input_result(
    pool: &Db,
    thread_id: &str,
    input_id: &str,
    run_id: &str,
    result_json: &str,
    ts: DateTime<Utc>,
) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO thread_inputs (thread_id, input_id, run_id, result_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(thread_id)
    .bind(input_id)
    .bind(run_id)
    .bind(result_json)
    .bind(ts.to_rfc3339())
    .execute(pool)
    .await?;
    Ok(())
}

/// Validate an optional `through_event_id` boundary for Fork. `Ok(Some(id))`
/// resolves the frozen boundary (explicit valid visible event or the latest
/// visible event of the Thread); `Ok(None)` means the Thread has no visible
/// events; `Err` means an explicit id was invalid/not in this Thread.
pub async fn resolve_thread_event_boundary(
    pool: &Db,
    thread_id: &str,
    through_event_id: Option<i64>,
) -> anyhow::Result<Result<Option<i64>, &'static str>> {
    if let Some(id) = through_event_id {
        if id <= 0 {
            return Ok(Err("invalid_through_event_id"));
        }
        let found: Option<i64> = sqlx::query_scalar(
            r#"
SELECT e.id FROM events e
JOIN runs r ON r.id = e.run_id
WHERE r.thread_id = ?1 AND e.id = ?2
  AND e.type IN (
    'run.started','run.output','run.permission_requested','run.permission_decided',
    'run.input','run.exited','run.context_cleared','run.context','run.compaction','tool.call','tool.result'
  )
LIMIT 1
"#,
        )
        .bind(thread_id)
        .bind(id)
        .fetch_optional(pool)
        .await?;
        return Ok(match found {
            Some(id) => Ok(Some(id)),
            None => Err("through_event_id_not_in_thread"),
        });
    }
    let latest: Option<i64> = sqlx::query_scalar(
        r#"
SELECT e.id FROM events e
JOIN runs r ON r.id = e.run_id
WHERE r.thread_id = ?1
  AND e.type IN (
    'run.started','run.output','run.permission_requested','run.permission_decided',
    'run.input','run.exited','run.context_cleared','run.context','run.compaction','tool.call','tool.result'
  )
ORDER BY e.id DESC LIMIT 1
"#,
    )
    .bind(thread_id)
    .fetch_optional(pool)
    .await?;
    Ok(Ok(latest))
}

/// All visible Thread events up to and including `through_event_id` ordered by
/// global event id ascending.
pub async fn list_thread_visible_events_through(
    pool: &Db,
    thread_id: &str,
    through_event_id: i64,
) -> anyhow::Result<Vec<ThreadMessageEventRow>> {
    let rows = sqlx::query_as::<_, ThreadMessageEventRow>(
        r#"
SELECT e.id AS id,
       e.run_id AS run_id,
       e.seq AS seq,
       e.ts AS ts,
       e.type AS type,
       e.actor AS actor,
       e.input_id AS input_id,
       e.text AS text,
       e.text_redacted AS text_redacted,
       e.data_json AS data_json
FROM events e
JOIN runs r ON r.id = e.run_id
WHERE r.thread_id = ?1 AND e.id <= ?2
  AND e.type IN (
    'run.started','run.output','run.permission_requested','run.permission_decided',
    'run.input','run.exited','run.context_cleared','run.context','run.compaction','tool.call','tool.result'
  )
ORDER BY e.id ASC
"#,
    )
    .bind(thread_id)
    .bind(through_event_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}
