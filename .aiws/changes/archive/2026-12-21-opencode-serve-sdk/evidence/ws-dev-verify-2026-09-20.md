# Verify log — opencode-serve-sdk implementation (ws-dev, 2026-09-20)

Branch: `change/opencode-serve-sdk`. No commit (per task instruction).

## Fix round 1 (2026-09-20 ~16:40 UTC+8) — emit blocker RESOLVED, no code defect

Root cause: **no code defect — observation artifacts.** The emit leg was proven
correct twice over:

1. In-process: 3 new `#[tokio::test]`s drive `map_serve_event` against a REAL
   broadcast `Receiver` — delta → exactly one `run.output`, dedup of final part,
   permission.asked → `permission_requested` + `awaiting_input`, foreign-session
   events ignored. All pass.
2. Live: isolated run (`SPOOL_DB_PATH` private, no shared-DB contention) spooled the
   full lifecycle through the real channel — `run.started / run.ready / run.input /
   run.output{stdout: E2E_ISOLATED} / run.exited{0}` — and the run disappeared from
   `list_runs` after `stop term`.

Why earlier observations showed nothing: model turns take 1–8 min (Sisyphus agent),
broadcast has no replay (every check subscribed after emission), background
subscribers were reaped between tool calls, and two hostds sharing one spool DB
caused silent SQLITE_BUSY row drops. `docs/hostd-local-api.md` serve-mode section
written; temporary payload-dump debug logging removed (kept: `sse connected`,
`prompt_async accepted`, sse error warns).

Final: `cargo test -p relay-hostd` **23 passed, 0 failed**; `cargo fmt --check` clean;
clippy shows no warnings in new code (remaining hits pre-existing: codex MCP blocks,
`decide_permission`, test `EnvVarGuard::unset`, kept `== false` assert).

## What was implemented (plan Steps 1–3, code side)

- NEW `hostd/src/opencode_serve.rs` (~1040 lines incl. tests): shared `opencode serve`
  child lifecycle (lazy start, `/global/health` probe every 5s, crash restart on a fresh
  port, refcount + 60s linger shutdown), zero-dependency HTTP/1.1 + SSE client over
  `tokio::net::TcpStream`, session REST (`create/get/prompt_async/abort/delete`,
  `fetch_messages` catch-up, `reply_permission` with legacy fallback), Basic
  `opencode:<password>` auth from `OPENCODE_SERVER_PASSWORD`.
- `hostd/src/run_manager.rs`: serve is the opencode default (`serve`/`structured`/`json`
  → serve, `tui`/`pty` → PTY fallback kept); one-shot `opencode run --format json`
  path deleted (`opencode_submit_prompt`, `TempOpencodeConfigHome`, structured config
  value, bin resolver, silent watchdog, process-group signalling); per-run SSE pump with
  sessionID filter, role tracking, text-delta → `run.output`, tool part →
  `tool.call`/`tool.result`, `permission.asked/v2` → `run.permission_requested` +
  `run.awaiting_input`, `session.idle` → message catch-up, restart-resume with metadata;
  `send_input`/`write_stdin_bytes` → `prompt_async`; decisions → permission reply;
  `stop int` → abort, `stop term/kill` → abort + session delete + `run.exited` + release.
- `hostd/src/main.rs`: `mod opencode_serve;`. `hostd/Cargo.toml`: tokio `+io-util`
  (no new crates).
- Serve API verified live against opencode 1.18.31 (`/doc` spec + real sessions):
  `POST /session?directory=`, `POST /session/:id/prompt_async` (204),
  `GET /session/:id/message`, `POST /session/:id/abort`, `DELETE /session/:id`,
  `POST /permission/:id/reply {reply}`, `GET /event?directory=` (directory scoping
  REQUIRED for session events), Basic auth username must be `opencode`.

## Verify results (2026-09-20 ~16:05 UTC+8)

- `cargo test -p relay-hostd`: **ok, 20 passed, 0 failed** (10 new: base64, url-encode,
  split-model, SSE framing ×2, event wrapper ×1, head parse ×1, content-length ×1,
  tool transitions ×2, permission summary ×1).
- `cargo build -p relay-server -p relay-hostd`: **success**.
- `cargo fmt --check -p relay-hostd`: **clean**.
- `cargo clippy -p relay-hostd --all-targets`: no warnings point at new code
  (remaining warnings are pre-existing repo-wide under clippy 1.97).
- Live loop (real hostd + real serve + working provider): serve boot/health/session
  create/prompt_async/SSE-connect/pump-receives-events all confirmed via debug logs;
  abort/delete/stop wired (code, not yet exercised live).

## NOT done / deviations

- ❌ Plan Step 3 docs (`docs/` RELAY_OPENCODE_MODE=serve) — not written yet.
- ❌ REQUIREMENTS.md HST-023 条款 + requirements/CHANGELOG.md — untouched (needs
  ws-req-change, out of implement scope).
- ❌ Plan Steps 6 (PWA 真机走查), 7 (dual review), 8 (commit/finish) — 6 impossible in
  this env; 7–8 owned by later phases (commit explicitly forbidden).
- Deviation: no new SSE/HTTP crate (hand-rolled; only tokio `io-util` feature added).
- Deviation: `structured`/`json` mode now aliases to serve (one-shot removed per plan).
- Deviation: permission reply uses current `POST /permission/:id/reply`, legacy
  `POST /session/:id/permissions/:id` as 404-fallback (plan named only the deprecated one).
- Limitation: ApproveForSession → `once` (no `always`); opencode `question.*` events ignored.
- Temporary `tracing::debug!` instrumentation in pump/mapper (`serve sse event`,
  `serve event detail`) still in tree — remove before review.

## ⛔ Blocker (open, under investigation)

Pump receives serve events (proven by debug logs: deltas + part updates with matching
sessionID) but **no relay `run.output` was observed** on the local `/runs/:id/stdout`
stream or in hostd spool across 4 live runs, including one turn verified complete in
serve's sqlite with a live subscriber connected throughout. Mapping code re-read as
correct; unit tests cover the pure mapping core. Observations were confounded by
harness artifacts (broadcast has no replay; background subscribers reaped between
tool calls; two hostds sharing one spool DB → possible SQLITE_BUSY row drops), so the
defect is narrowed but not yet isolated to emit-vs-broadcast-vs-observe. Next step:
single-call live test with foreground subscriber + emit-side trace, or a harness-level
broadcast test driving `map_serve_event` against a real Receiver.
