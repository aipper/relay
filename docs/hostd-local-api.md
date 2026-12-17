# hostd Local API (unix socket, MVP)

`hostd` exposes a local control API over a unix domain socket (HTTP).

Default socket path (dev): `/tmp/relay-hostd.sock`  
Recommended on Linux: `/run/relay/hostd.sock`

Examples (requires `curl`):

```sh
curl --unix-socket /tmp/relay-hostd.sock http://localhost/runs \
  -H 'content-type: application/json' \
  -d '{"tool":"opencode","cmd":"opencode","cwd":null,"model":null}'
```

`model` is optional and currently applies to `opencode` structured runs.

List runs:

```sh
curl --unix-socket /tmp/relay-hostd.sock http://localhost/runs
```

Send input:

```sh
curl --unix-socket /tmp/relay-hostd.sock http://localhost/runs/<run_id>/input \
  -H 'content-type: application/json' \
  -d '{"input_id":"<uuid>","actor":"cli","text":"y\n"}'
```

Stop:

```sh
curl --unix-socket /tmp/relay-hostd.sock http://localhost/runs/<run_id>/stop \
  -H 'content-type: application/json' \
  -d '{"signal":"term"}'
```

## Filesystem (scoped to run cwd)

All filesystem and git endpoints are scoped to the run's working directory (`cwd`) and only allow relative paths.

Read file (UTF-8, max 1MiB):

```sh
curl --unix-socket /tmp/relay-hostd.sock \
  "http://localhost/runs/<run_id>/fs/read?path=README.md"
```

Search with ripgrep (requires `rg` in PATH, max 200 matches):

```sh
curl --unix-socket /tmp/relay-hostd.sock \
  "http://localhost/runs/<run_id>/fs/search?q=TODO"
```

Write file (UTF-8, max 1MiB, requires approval):

```sh
curl --unix-socket /tmp/relay-hostd.sock http://localhost/runs/<run_id>/fs/write \
  -H 'content-type: application/json' \
  -d '{"path":"README.md","content":"hello\\n","actor":"cli"}'
```

Run shell command (requires approval):

```sh
curl --unix-socket /tmp/relay-hostd.sock http://localhost/runs/<run_id>/bash \
  -H 'content-type: application/json' \
  -d '{"cmd":"git status --porcelain=v1 -b","actor":"cli"}'
```

## Git (scoped to run cwd)

Status:

```sh
curl --unix-socket /tmp/relay-hostd.sock \
  "http://localhost/runs/<run_id>/git/status"
```

Diff (optional path filter):

```sh
curl --unix-socket /tmp/relay-hostd.sock \
  "http://localhost/runs/<run_id>/git/diff"

curl --unix-socket /tmp/relay-hostd.sock \
  "http://localhost/runs/<run_id>/git/diff?path=src/main.rs"
```

## opencode serve mode (default)

`opencode` runs use a hostd-managed `opencode serve` process by default. hostd keeps
one shared serve instance (auto port on `127.0.0.1`), creates one serve session per
run, and maps SSE events to the existing envelope shapes (`run.output`, `tool.call`,
`tool.result`, `run.permission_requested`). The one-shot `opencode run` path was
removed; the PTY/TUI path stays as fallback.

```sh
RELAY_OPENCODE_MODE=serve  # default (also: structured, json)
RELAY_OPENCODE_MODE=tui    # PTY fallback (or: pty)
```

Related env: `RELAY_OPENCODE_BIN`, `OPENCODE_SERVER_PASSWORD` (serve auth, never
logged), `RELAY_OPENCODE_SERVE_PORT` (0 = auto), `RELAY_OPENCODE_SERVE_HOST`
(default `127.0.0.1`), `RELAY_OPENCODE_SERVE_HEALTH_MS`,
`RELAY_OPENCODE_SERVE_START_TIMEOUT_MS`, `RELAY_OPENCODE_PERMISSION_MODE`
(`inherit` disables the non-TTY allow-all default).

## Default model (opencode)

Switch the host-wide opencode default model (WEB-078). Backs up `opencode.json`
next to itself (`opencode.json.bak-<timestamp>`), rewrites only the top-level
`model` value (all other bytes preserved), and restores the backup when the
write or the post-write verification fails. The value must already appear in
the host's model list (`rpc.host.info`); unknown or empty models are rejected
and the file is left untouched. Because `opencode serve` never hot-reloads
`opencode.json`, an already running serve child is restarted with a fresh
generation (live runs keep their snapshot model; new runs pick up the new
default). Concurrent writes are last-write-wins.

```sh
curl --unix-socket /tmp/relay-hostd.sock http://localhost/opencode/default_model \
  -H 'content-type: application/json' \
  -d '{"new_default_model":"provider/model"}'
```

Response: `previous_default_model`, `new_default_model`, `backup_file`,
`serve_restarted` (false when no serve child was running), and
`serve_restart_error` (null unless the file was updated but the restart failed).

## Projects (ensure resolver)

Hostd resolves project roots for `rpc.projects.ensure` and for every run start. Local control API:

```sh
curl --unix-socket /tmp/relay-hostd.sock http://localhost/projects/ensure \
  -H 'content-type: application/json' \
  -d '{"path":"/home/me/repo/subdir"}'
```

Response: `{ root_path, name, kind, git_remote, default_branch }`.

Resolution rules:

1. Trim the requested `path` (must be non-empty), canonicalize it (resolving symlinks); errors if missing or not a directory.
2. If `git` is available, run `git -C <canonical> rev-parse --show-toplevel`. On success, canonicalize that top-level path: `kind="git"`, `root_path` = canonical git root, `name` = basename of root (`/` for filesystem root). Best-effort metadata: `git_remote` = sanitized `origin` remote URL from `git -C <root> config --get remote.origin.url` (URL userinfo/credentials stripped; empty/null when absent), `default_branch` = `origin/HEAD` short name with `origin/` stripped, falling back to the current branch from `rev-parse --abbrev-ref HEAD` when not detached, else null.
3. Otherwise (not a git repository, `git` missing, or `rev-parse` fails) fall back to a folder project: `kind="folder"`, `root_path` = canonical requested path, `name` = basename of `root_path` (or `root_path` for a filesystem root), `git_remote=null`, `default_branch=null`.
4. `POST /runs` and `rpc.run.start` use the same resolver for the run's resolved `cwd` and include the resulting descriptor in `run.started.data.project`; when the server supplied a validated `project_id` in `rpc.run.start`, hostd echoes it as `run.started.data.project_id`.
