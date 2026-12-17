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
    let started_str = started_at.to_rfc3339();
    sqlx::query(
        r#"
INSERT INTO runs (
  id,
  project_id,
  host_id,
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
  exit_code
)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'running', ?7, ?7, NULL, NULL, NULL, NULL, NULL, NULL, NULL)
ON CONFLICT(id) DO UPDATE SET
  host_id=excluded.host_id,
  tool=excluded.tool,
  opencode_session_id=COALESCE(excluded.opencode_session_id, runs.opencode_session_id),
  cwd=excluded.cwd,
  status='running',
  started_at=excluded.started_at,
  last_active_at=excluded.last_active_at,
  ended_at=NULL,
  exit_code=NULL,
  pending_request_id=NULL,
  pending_reason=NULL,
  pending_prompt=NULL,
  pending_op_tool=NULL,
  pending_op_args_summary=NULL
"#,
    )
    .bind(run_id)
    .bind(project_id)
    .bind(host_id)
    .bind(tool)
    .bind(opencode_session_id)
    .bind(cwd)
    .bind(&started_str)
    .execute(pool)
    .await?;
    // Track activity on the run's authoritative project_id (never rebound on conflict).
    let _ = sqlx::query(
        "UPDATE projects SET last_active_at = CASE WHEN last_active_at IS NULL OR last_active_at < ?2 THEN ?2 ELSE last_active_at END WHERE id = (SELECT project_id FROM runs WHERE id=?1)",
    )
    .bind(run_id)
    .bind(&started_str)
    .execute(pool)
    .await;
    Ok(())
}

pub async fn set_run_opencode_session_id(
    pool: &Db,
    run_id: &str,
    opencode_session_id: &str,
    ts: DateTime<Utc>,
) -> anyhow::Result<()> {
    let ts = ts.to_rfc3339();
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
    .bind(ts)
    .execute(pool)
    .await?;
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
    .bind(ts)
    .execute(pool)
    .await?;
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

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct RunRow {
    pub id: String,
    pub host_id: String,
    pub project_id: String,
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
}

pub async fn list_runs(pool: &Db) -> anyhow::Result<Vec<RunRow>> {
    let rows = sqlx::query_as::<_, RunRow>(
        r#"
SELECT
  id,
  host_id,
  project_id,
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
  exit_code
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
  exit_code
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
  exit_code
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
}
