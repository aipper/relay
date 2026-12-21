# Protocol (MVP)

This document defines the minimal wire protocol between:

- `hostd` ↔ `server` (WebSocket, outbound from host to server)
- `web` ↔ `server` (WebSocket, from browser/PWA to server)

## Identifiers

- `host_id`: unique host machine identifier
- `run_id`: unique execution-run identifier (scoped globally; a Run owns a `(run_id, seq)` event stream)
- `opencode_session_id`: provider-native OpenCode session identifier kept as run/event metadata for compatibility; the first-class resumable handle is `provider_session_id` / `provider_session` (see Thread model)
- `seq`: monotonically increasing per `run_id` event sequence
- `input_id`: client-generated UUID to make inputs idempotent
- `project_id`: unique project identifier (server-issued `proj_...`, scoped globally)
- `thread_id`: unique Thread identifier (server-issued `thr_...`, scoped globally)
- `provider_session_id`: relay-local Provider Session identifier (server-issued `ps_...`, scoped globally; owned by exactly one Thread)
- `request_id`: client-generated UUID identifying an RPC request/response pair

Identifier validation (P2, enforced on WebSocket entry):

- `host_id`, `run_id`, `thread_id`, `provider_session_id`, `input_id`, and `request_id` MUST match `^[A-Za-z0-9_-]{1,64}$`; `through_event_id` (when present) MUST be a positive integer; `snapshot_id` MUST match `^[A-Za-z0-9_-]{1,64}$`.
- An invalid `host_id` on `/ws/host` is rejected with HTTP 401 before any database access or log line containing the raw value.
- Any WebSocket frame containing an invalid `host_id`, `run_id`, `thread_id`, `provider_session_id`, `input_id`, or `request_id` is dropped without persistence or logging; the raw value is never written to logs.
- Host capability tokens in `host.hello` must match `^[A-Za-z0-9][A-Za-z0-9_.:-]{0,63}$` (1..=64 bytes, at most 32 tokens; raised from 16 in thread-model for the new Provider Session/handoff RPCs).

## Event Envelope

All WebSocket messages use a JSON envelope:

```json
{
  "type": "run.output",
  "ts": "2025-01-01T00:00:00Z",
  "host_id": "host_...",
  "run_id": "run_...",
  "seq": 123,
  "data": {}
}
```

Rules:

- Fields may be added over time; unknown fields must be ignored.
- `type` is a stable string; do not rename existing types.
## Thread / Run / Provider Session model (thread-model)

Pre-launch breaking rename (ADR 0001–0011). UI “session” means **Thread** only:

- **Thread**: durable Project-scoped work history composed of one or more Runs; survives provider process exits. API id `thr_...`.
- **Run**: one provider runtime execution instance owning a `(run_id, seq)` event stream; may receive multiple inputs before exit.
- **Provider Session**: provider-owned persistent native session used as the resumable handle; relay id `ps_...` plus provider/native id and locator (ADR 0004/0011).
- **App Session**: browser/device auth session (`relay_session` cookie) only; unrelated to Threads and Provider Sessions.

Invariants:

- A Thread has at most one active Run (`running`, `awaiting_input`, `awaiting_approval`) at any time. Input, approval, and stop target that unique Run; parallel work uses a separate Thread. The server serializes Run creation per Thread and a DB unique constraint/trigger backs it; CLI/WS calls cannot bypass.
- Thread history is a query projection over existing `events` rows joined to Runs (`runs.thread_id = thread_id`), ordered by global `events.id` ascending; there is no thread-level event table. `events.id` is the stable cursor for Thread message pagination and Fork boundaries.
- `/threads*` are the user-visible Thread APIs; `/sessions*` aliases are removed and return `404`. `/runs*` remain the execution-stream APIs; `/auth/session` remains the App Session endpoint. `rpc.sessions.*` is replaced by `rpc.provider_sessions.*`.
- One-time migration creates one Thread per existing Run in the same Project (events preserved); existing `opencode_session_id` values bind to Provider Session rows when present. Runtime code never infers a Project or Provider Session from cwd/path strings.

### Data model (server-side SQLite)

`threads`:

- `id TEXT PRIMARY KEY NOT NULL` (`thr_<uuid>`), `project_id TEXT NOT NULL`, `title TEXT` (nullable server display label), `created_at TEXT NOT NULL`, `last_active_at TEXT`.
- `runs.thread_id TEXT NOT NULL` and immutable after creation (enforced by a DB trigger/constraint).
- A partial unique constraint/trigger enforces at most one Run per Thread with status in `('running','awaiting_input','awaiting_approval')`.
- One-time migration creates a Thread per existing Run (`created_at = run.started_at`, `last_active_at = COALESCE(run.last_active_at, run.started_at)`) and backfills `runs.thread_id`; migration is idempotent.

`provider_sessions`:

- `id TEXT PRIMARY KEY NOT NULL` (`ps_<uuid>`, relay-local id owned by exactly one `thread_id`), `thread_id TEXT NOT NULL`, `host_id TEXT NOT NULL`, `provider TEXT NOT NULL` (currently `opencode` or `pi`), `native_session_id TEXT NOT NULL`, `locator_kind TEXT NOT NULL` (`provider_api | transcript_file`), `locator TEXT NOT NULL`, optional `title`, `cwd`, `created_at`, `last_seen_at`.
- `UNIQUE(host_id, provider, native_session_id)` prevents the same provider-native session from binding to two Threads. Concurrent unbound resumes serialize and resolve to the same Thread.
- Locator discrimination: `provider_api` means `locator` is a provider API session id (OpenCode `ses_...`, never treated as a readable path); `transcript_file` means `locator` is an absolute host-local regular transcript file path validated by hostd. A SQLite row/DB reference is never a transcript file and must be reported not resumable rather than converted to a path. Only hostd validates resumability/locators and performs restore.
- `runs.provider_session_id` is a nullable relay reference to the Provider Session a Run attached to. Historical Runs keep their old Provider Session references; only the latest Provider Session of a Thread is implicitly resumable. Pre-clear Provider Sessions remain read-only history.

Limits (added to `RELAY_LIMITS` in `protocol/src/limits.rs`):

| Limit | Value | Enforcement |
|---|---|---|
| Handoff Snapshot content | 65536 bytes UTF-8 | Server bounds snapshot content with a declared omission marker; hostd rejects larger write requests and any non-owned path |
| Thread clear stop wait | 15000 ms | Server waits bounded time for the active Run to reach a terminal status before clear fails with no new Run |
| Host capability tokens | 32 | `host.hello` accepts at most 32 tokens (raised from 16 for new Provider Session/handoff RPCs) |
 
## WebSocket Endpoints (MVP)

- App/PWA (browser): `GET /ws/app` authenticated by the HttpOnly `relay_session` cookie (P4; no token in URL)
- App/CLI (compat): `GET /ws/app?token=<access_token>` or `Authorization: Bearer <access_token>` (P2/P4)
- Host daemon: `GET /ws/host?host_id=<id>&host_token=<token>`

Notes:

- Browsers/PWA use the HttpOnly Cookie (`relay_session`) for `/ws/app` and HTTP APIs; they must not put tokens in URL query or localStorage. CLI/API compatibility keeps `Authorization: Bearer` (and `/ws/app?token=`).
- The host connection is outbound from `hostd` to `server` (works behind NAT).
- Host authentication uses **TOFU (Trust On First Use)**:
  - On first successful connection for a given `host_id`, the server stores `sha256(host_token)` in the DB.
  - Subsequent connections for the same `host_id` must present the current `host_token`, or the previous token while `UTC now < grace_until` after `rpc.host.rotate_token` (see below); `host_token` is never stored in plaintext.
  - `host_token` is never stored in plaintext.

### Transport limits, keepalive, and close codes (P2)

All numeric limits live once in `protocol/src/limits.rs` (`RELAY_LIMITS`):

| Limit | Value | Enforcement |
|---|---|---|
| First-frame deadline | 2 s | `/ws/host` first JSON frame must be `host.hello`; `/ws/app` must complete any inbound frame within 2 s (server sends an immediate Ping; browsers and tungstenite reply Pong). Otherwise close `4408` with `host_close_reason=first_frame_timeout`. |
| App ping interval / idle timeout | 15 s / 60 s | Server sends RFC6455 Ping every 15 s to app and host sockets; every inbound frame resets the idle timer; no inbound frame for 60 s closes `4408` `idle_timeout`. |
| Max frame / message | 1 MiB (1048576 bytes) | Applied on WebSocket upgrade (`max_frame_size`/`max_message_size`); oversized frames close `1009` with after-the-fact `frame_too_large` reason. |
| Max connections per host | 8 concurrent `/ws/host` sockets per `host_id` | Without an active slot the 9th connection is closed `4429` `connection_limit`. Old connections are removed by id; a host is offline only when all slots are empty. |
| Pre-auth per-source limit | 30 attempts / 60 s per source IP (app + host combined) | Exceeded attempts are rejected at HTTP upgrade with `429 Too Many Requests` before auth/DB; no token or raw payload is logged. |
| App outbound queue | 256 messages per app connection | Bounded `mpsc::channel(256)`; `try_send` full closes the slow client `4408` `slow_client` and logs only an aggregate counter (never tokens/content). |
| Spool/event retention | 3 days (259200 s) | `hostd` spool prune and server events cleanup use the same constant. |
| Token grace | 24 h (86400 s) | Previous host token accepted only while `now < grace_until` after rotation. |
| Payload budgets | `run.output` 64 KiB; structured 8 KiB; ≤1 KiB strings protected | See “Payload budgets and truncation” below; `data.truncated_bytes` carries removed bytes. |

#### Close codes and `host_close_reason`

When the server closes a WebSocket it uses one of these codes and a stable, non-localized snake_case reason string in the WS close frame reason field (independent of the code; clients map it to localized UI text):

| Code | Name | Typical `host_close_reason` |
|---|---|---|
| `4401` | Authentication failure / expiry | `auth_failed`, `auth_expired` |
| `4404` | Host offline | `host_offline` (also in `run.host_offline.data.close_code/host_close_reason`) |
| `4408` | Slow/unresponsive client | `slow_client`, `first_frame_timeout`, `idle_timeout` |
| `4429` | Rate/connection limit | `connection_limit`, `rate_limited` |
| `1008` | Policy/protocol error (standard) | `protocol_error`, `invalid_identifier` |
| `1009` | Message too big (standard) | `frame_too_large` |

Web clients must distinguish three connection states from code + reason: auth failure (`4401` or `auth_*`), host offline (`4404`/`host_offline`), and limited (`4408`/`4429` or `slow_client`/`rate_limited`/timeout reasons).

#### `host.hello` (hostd → server; first frame on `/ws/host`)

After the `/ws/host` upgrade, `hostd` MUST send `host.hello` as its first JSON frame within the first-frame deadline, before spool replay, heartbeats, or any event:

```json
{
  "type": "host.hello",
  "host_id": "host-...",
  "ts": "2026-01-01T00:00:00Z",
  "data": {
    "protocol_version": 1,
    "capabilities": ["rpc.run.start", "rpc.projects.ensure"]
  }
}
```

- `protocol_version`: integer, must equal current `PROTOCOL_VERSION` (`1`).
- `capabilities`: array of at most 32 capability tokens, each 1..=64 bytes matching the capability token pattern; `hostd` sends its `supported_rpc` list (thread-model raises the cap from 16 to 32 for Provider Session and handoff RPCs).
- The server validates before marking the host online or registering its socket. A missing/timeout first frame closes `4408` `first_frame_timeout`; a non-hello or invalid hello closes `1008` `protocol_error` and never registers/updates the host connection.
- Accepted hello is persisted additively in `hosts.protocol_version` (INTEGER) and `hosts.capabilities_json` (JSON array text) and updates `last_seen_at`; `GET /hosts` includes `protocol_version` and `capabilities`. `host.hello` and `host.heartbeat` are control frames: they are never persisted into `events` or broadcast to apps.

#### `run.host_offline` (server → web/cli)

When the last active `/ws/host` connection for a `host_id` closes, the server broadcasts one live event per active (`running`, `awaiting_input`, `awaiting_approval`) run on that host:

```json
{
  "type": "run.host_offline",
  "ts": "2026-01-01T00:00:00Z",
  "host_id": "host-...",
  "run_id": "run-...",
  "data": {
    "host_id": "host-...",
    "reason": "host_disconnected",
    "close_code": 4404,
    "host_close_reason": "host_offline"
  }
}
```

It is a live notification only (not persisted in `events`); reconnect or `/hosts` refresh clears offline state. Web marks the host and matching runs offline (`run-state` offline/主机离线) until refreshed.

#### Payload budgets and truncation

The server applies payload budgets before persistence/broadcast; `hostd` applies the same function to every outbound WS frame and spool insert (so both boundaries agree and re-running is idempotent):

- `run.output`: `data.text` is truncated to a UTF-8 character-boundary prefix of at most **64 KiB (65536 bytes)**. Removed byte count is added to `data.truncated_bytes` (unsigned integer).
- Other structured `data`: the serialized JSON value must be at most **8 KiB (8192 bytes)**. String values whose original UTF-8 byte length is **≤1024 bytes are never shortened** (preserving ids/paths). Strings longer than 1024 bytes are truncated at UTF-8 character boundaries as needed; if the payload is still over 8 KiB, trailing array elements and then trailing object fields are dropped (protected strings are never shortened). Total removed bytes go to top-level `data.truncated_bytes`.
- `data.truncated_bytes` is reserved (cumulative removed byte count; absent/0 when untouched). Running the budget on an already bounded payload returns byte-identical data and does not increment `truncated_bytes`.
- `run.context` and `run.compaction` are validated/normalized by the shared context schema before the generic 8 KiB structured budget; see “Context reporting (`run.context` / `run.compaction`)” for the exact normalization order (model/category-name UTF-8 truncation → category tail drop with `categories_omitted` → downgrade to `unknown{reason:"extraction_failed"}` if still over budget; never emit a schema-violating context payload).
- Browser-originated commands (`run.send_input`, approval commands, etc.) are bounded by the 1 MiB inbound frame limit; any server-persisted derivative (for example `run.permission_decided`) is passed through the structured budget before storage.

## HTTP Endpoints (MVP)

All HTTP endpoints except `/health`, `/auth/login`, `/pair/complete`, `/push/config` require authentication: either `Authorization: Bearer <JWT>` (CLI/API) or the browser HttpOnly `relay_session` cookie (P4). In per-endpoint descriptions below "(Bearer auth)" means either accepted credential.

- `POST /auth/login` → `{ "access_token": "...", "expires_at": "..." }` and sets the 30-day HttpOnly `relay_session` cookie (single-admin password login; JWT remains for CLI/API)
- `GET /auth/session` (cookie or Bearer) → `{ "authenticated": true, "username": "admin", "expires_at": "..." }` or `401`
- `POST /auth/logout` (cookie or Bearer) → revokes the current app session (when cookie-backed), deletes its push subscriptions, clears the cookie, returns `204`
- `POST /pair/start` (cookie or Bearer) → creates a one-time pairing code (see P4 section) and returns `{code, url, qr_svg, expires_at}`
- `POST /pair/complete` (no auth; per-source rate limited) → `{code}` exchanges a one-time code for a 30-day `relay_session` cookie; returns `{username, expires_at}` or `401`
- `GET /push/config` (public) → `{enabled, public_key, subject}` (no secrets)
- `POST /push/subscribe` (cookie session) → upserts a push subscription bound to the current app session
- `POST /push/unsubscribe` (cookie session) → deletes the endpoint for the current session
- `POST /runs/:run_id/input` → forwards `run.send_input` to the owning host (execution-stream endpoint; web uses Thread input below)
- `GET /threads`, `GET /threads/recent`, `GET /threads/:thread_id`, `GET /threads/:thread_id/messages` (cookie/Bearer) → Thread list/recent/detail and cross-Run message projection (see Threads & Provider Sessions)
- `POST /threads/:thread_id/input` (cookie/Bearer) → sends input to the Thread's active Run or auto-resumes its latest Provider Session (see Threads & Provider Sessions)
- `/sessions*` aliases are removed (404) — use `/threads*` for user-visible history and `/runs*` for execution streams
- `GET /ws/app` and `GET /ws/host` share the pre-auth per-source rate limit (HTTP `429 Too Many Requests` before auth/DB).
- `GET /hosts` returns additive optional `protocol_version` and `capabilities` fields from the host's accepted `host.hello`.

## Events (hostd → server → web)

### `run.started`

`data`:

- `tool`: `opencode` | `pi`
- `cwd`: working directory path
- `command`: full command line (string)
- Optional:
  - `runner_mode`: `tui | structured` (best-effort; used by some tools like Codex)
  - `mcp_args`: array of strings (when `runner_mode=structured`, the tool-specific server args)
  - `opencode_session_id`: OpenCode-native session identifier when already known at run start; may be `null` initially and arrive later via `run.metadata`
  - for Pi, `pi_session_id` / `pi_session_file` are additional run metadata (the resumable handle is still `provider_session`)
  - `project_id`: server-bound project id; present on the server-broadcast `run.started` (hostd echoes it when the server injected a validated `project_id` into `rpc.run.start`; otherwise the server persists/upserts the project from `project` and injects the bound `project_id` before broadcasting)
  - `project`: host-resolved project descriptor `{ root_path, name, kind, git_remote, default_branch }` (same shape as `rpc.projects.ensure` result; `project_id` is not part of this descriptor); present on every run start emitted by hostd. The server persists/upserts the project by `(host_id, root_path)` and binds the run to it when `project_id` was not supplied.
  - `thread_id`: server-bound Thread id; present on every server-persisted/broadcast `run.started` (hostd echoes a server-supplied `thread_id`; a hostd-local start without one is bound to a new server-created Thread before broadcast).
  - `provider_session_id`: relay Provider Session id persisted/bound by the server (hostd echoes a supplied id; fresh hostd sessions receive the server-bound id).
  - `provider_session`: host-resolved provider session descriptor `{ provider, native_session_id, locator_kind, locator, title?, cwd? }`; present on every run start. The server upserts/binds it to `provider_sessions` by `(host_id, provider, native_session_id)` and fails persistence if the binding conflicts.

### `run.metadata`

Additive metadata update for an existing run. Clients that do not care about these fields can ignore this event.

`data`:

- Optional:
  - `tool`: tool identifier for the metadata source (for OpenCode structured runs this is `opencode`)
  - `mode`: best-effort runner mode (for OpenCode structured runs this is `structured`)
  - `opencode_session_id`: OpenCode-native session identifier discovered after `run.started`

### `run.output`

`data`:

- `stream`: `stdout | stderr`
- `text`: output chunk (utf-8), budgeted to 64 KiB
- `truncated_bytes`: optional integer total bytes removed from `text` by the payload budget

### `run.awaiting_input`

`data`:

- `reason`: `permission | choice | prompt | unknown`
- `prompt`: optional short prompt extracted from output
- `request_id`: optional UUID for structured approvals (see `run.permission_requested`)

### `run.exited`

`data`:

- `exit_code`: integer

### `run.input` (recorded)

This is emitted after an input is accepted and written to the PTY.

`data`:

- `actor`: `web | cli | system`
- `input_id`: UUID (for idempotency/auditing)
- `text_redacted`: redacted input text for UI replay
- `text_sha256`: sha256 of the raw input (hex)

### `run.context_cleared` (clear boundary)

Emitted by hostd as the FIRST event (`seq=1`) of the new Run created by a clear action, before `run.started` (`seq=2`). The server accepts and persists this event before the new Run row exists, then projects it in order once `run.started` binds the Run; old Thread history remains.

`data`:

- `previous_run_id`: previous Run id in the same Thread (required)
- `previous_provider_session_id`: previous Provider Session relay id (nullable when none)

Fork never emits `run.context_cleared` because it creates a new Thread.

### `run.context` (context state snapshot)

Emitted by hostd at most once per distinct context fact for a Run. Hostd is the only estimator/reporter; server validates and persists/forwards without estimating or modifying numbers. Context belongs to the Run event stream and is queried/replayed through the normal messages APIs.

Common `data` fields (all states):

- `state`: `"report" | "estimate" | "percentage" | "unknown"` (required)
- `captured_at`: RFC3339 timestamp string with timezone (required; hostd capture time, UTC recommended). The event envelope `ts` is emission time and may equal `captured_at`.
- `model`: optional string, max **256 UTF-8 bytes**. Hostd UTF-8-safely prefix-truncates longer values before emission; server rejects values over the limit.

State-specific fields (a field not listed for a state is forbidden in that state's `data`):

| `state` | Required | Optional | Forbidden |
|---|---|---|---|
| `report` | `used_tokens` (non-negative finite integer), `window_tokens` (positive finite integer > 0) | `auto_compact_at_tokens` (non-negative finite integer), `categories` (array, ≤64 items), `categories_omitted` (non-negative integer) | `percent`, `reason` |
| `estimate` | `used_tokens` (non-negative finite integer) | `window_tokens` (positive finite integer when present) | `percent`, `reason`, `auto_compact_at_tokens`, `categories`, `categories_omitted` |
| `percentage` | `percent` (non-negative finite JSON number; **not clamped**, may be >100, e.g. `128` or `72.5`) | — | `used_tokens`, `window_tokens`, `auto_compact_at_tokens`, `categories`, `categories_omitted`, `reason` |
| `unknown` | `reason` (closed set below) | — | `used_tokens`, `window_tokens`, `auto_compact_at_tokens`, `categories`, `categories_omitted`, `percent` |

`categories[]` element shape:

```json
{ "name": "system", "tokens": 1200, "deferred": false }
```

- `name`: required non-empty string, max **80 UTF-8 bytes** (hostd UTF-8-safely prefix-truncates longer values; server rejects over-limit).
- `tokens`: required non-negative finite integer.
- `deferred`: optional boolean (omitted means `false`).
- `categories` is ordered provider order; over-limit/tail trimming preserves order and never reorders. Hostd drops only the tail and records the total number dropped in `categories_omitted` (optional integer, absent or `0` means none omitted; canonical dedupe treats absent and `0` as equal). Name truncation does not increment `categories_omitted`.
- Structured payload budget still applies (8 KiB). Normalization order is fixed: (1) truncate `model`/category names at UTF-8 boundaries; (2) if more than 64 categories, keep the first 64 and add the dropped count to `categories_omitted`; (3) if the serialized `data` still exceeds 8 KiB, drop category tail items one at a time and add each to `categories_omitted`; (4) if still over 8 KiB (or schema cannot be satisfied), hostd instead emits `unknown { reason: "extraction_failed" }`. Server re-validates the same rules; a schema-invalid context payload is never persisted/broadcast.

`unknown.reason` is a closed set:

| `reason` | Meaning |
|---|---|
| `unsupported` | Provider/adapter does not expose context/usage reporting. |
| `extraction_failed` | Provider payload missing/malformed/invalid fields, provider/serve restarted without a reliable re-read, or normalization could not produce a valid snapshot. |
| `model_changed` | The Run's provider model changed; old context value is no longer comparable. |
| `after_compaction` | A `run.compaction` was recorded; wait for a new valid `run.context`. |
| `after_clear` | Run was created by clear and follows `run.context_cleared`; initial context state. |
| `new_run` | Normal new Run initial state before the first reliable snapshot. |

Semantics:

- **Report vs estimate**: `report` is a provider authoritative aggregate (`used_tokens`/`window_tokens` + optional threshold/categories); `estimate` is the latest primary-thread assistant response's input context size (OpenCode mapping: `input + cache_read + cache_creation`, i.e. OpenCode `tokens.input + tokens.cache.read + tokens.cache.write`; this is context size, not cumulative billing). `window_tokens` is optional for `estimate` and is emitted only when the model context window is known (>0). `percentage` carries only a provider percentage; UI may clamp only the visual bar width, never the text value.
- **Initial/transition states**: a normal new Run emits one `run.context { state:"unknown", reason:"new_run" }` after `run.started`; a clear-created Run emits `run.context_cleared` (`seq=1`), `run.started` (`seq=2`), then `run.context { state:"unknown", reason:"after_clear" }`. After `run.compaction`, state becomes `unknown reason:"after_compaction"` until a new valid `run.context`. Model switch emits `unknown reason:"model_changed"` until a new valid snapshot. Provider unsupported → `unsupported`; extraction/parse/field failure or provider restart without reliable value → `extraction_failed`.
- **Dedupe**: hostd suppresses repeating the same `unknown.reason` until a new valid `run.context` is emitted or the state/reason changes. Server additionally computes a canonical fingerprint of each `run.context.data` ignoring `captured_at` (treating absent/`0` `categories_omitted` and omitted/`false` `deferred` canonically equal) and does not persist or broadcast a duplicate snapshot for the same Run. Duplicate/bad context events are still consumed for ack/spool progression.
- **No local estimation fallback**: hostd/server never synthesize token counts from text length, message count, or transcript bytes. Missing/invalid provider data always becomes `unknown` with a closed-set reason.
- **Logging**: hostd/server log only aggregate counters/reason distribution for context extraction/validation/dedupe, never raw provider usage payloads, transcript text, or tokens.

### `run.compaction` (context compaction boundary)

Emitted by hostd when the provider compacts a Run's context. `data`:

- `trigger`: `"auto" | "provider_command" | "relay_command"` (required). OpenCode mapping: automatic compaction → `auto`; manual provider compaction command → `provider_command`; Relay-initiated compaction path → `relay_command` (reserved until such a path exists).
- `tokens_before`: optional non-negative finite integer; omit when provider value is unavailable (**never fill 0**).
- `tokens_after`: optional non-negative finite integer; omit when unavailable (never fill 0).
- `turns_covered`: optional positive finite integer; omit when unavailable (never fill 0).

Semantics:

- `tokens_before` may be populated only from a previously observed valid context value or provider-reported value; `tokens_after` only from provider-reported value. Missing fields are omitted from `data`, not set to `0`/null.
- Hostd MUST settle any open compaction (started without ended) before the turn reaches terminal state (`run.exited`/turn end) by emitting a `run.compaction` with known `trigger` and omitting unavailable optional fields.
- Recording `run.compaction` transitions the Run's context state to `unknown reason:"after_compaction"` (one deduped `run.context`) until a new valid `run.context` arrives. The compaction event itself remains in history and is projected by Thread Messages/WS.
- Server validates `run.compaction` with the same shared schema/budget; invalid compaction payloads are not persisted/broadcast and are consumed for ack without disrupting output/tool events or Run terminal state.

### Server context validation and persistence (context-events)

For every incoming `run.context`/`run.compaction` from a host:

1. Validate against the shared protocol schema/limits (including state-specific required/forbidden fields, finite non-negative numbers, closed sets, UTF-8 bounds, structured 8 KiB budget).
2. Invalid payload: do **not** insert into `events`, do **not** broadcast to apps, increment only an aggregate drop counter (by event type/reason), and treat the frame as consumed for ack/spool progression. Subsequent `run.output`, tool events, approvals, and Run terminal state continue unaffected.
3. Duplicate `run.context` canonical fact for the same Run: do not persist/broadcast or increment a user-visible event; advance ack/spool normally.
4. Valid new payload: persist as an ordinary Run event and broadcast on `/ws/app`; `GET /threads/:thread_id/messages` includes `run.context`/`run.compaction` in visible kinds with owning `run_id` and global `events.id`.
5. Server never estimates token values, derives percentages from token counts to replace provider values, or mutates host-reported numbers.

Context limits (`RELAY_LIMITS`, pinned by tests and matching `protocol/src/limits.rs`):

| Limit | Value | Enforcement |
|---|---|---|
| `context_model_max_bytes` | 256 bytes UTF-8 | Host UTF-8-safe prefix truncation; server rejects over-limit |
| `context_categories_max` | 64 items | Keep provider order, drop tail, add dropped count to `categories_omitted` |
| `context_category_name_max_bytes` | 80 bytes UTF-8 | Host UTF-8-safe prefix truncation; server rejects over-limit |
| Context structured payload budget | 8192 bytes | Normalize protocol fields first, then tail-drop categories counting omitted, else downgrade to `unknown{extraction_failed}`; server re-validates |

## Commands (web/cli → server → hostd)

### `run.send_input`

`data`:

- `input_id`: UUID
- `text`: raw text to write to PTY stdin (should usually end with `\n`)

### `run.stop`

`data`:

- `signal`: `int | term | kill` (default `term`; `int` ≈ Ctrl+C)

## Acknowledgements (server ↔ hostd)

### `run.ack`

Used for offline spool replay.

`data`:

- `run_id`: the run being acknowledged
- `last_seq`: last persisted `seq` for this `run_id`

Delivery:

- Server sends `run.ack` back to the connected host after persisting a host→server event with a `seq`.
- Host uses this to delete spooled events up to `last_seq` and to resume replay after reconnect.

## Approvals (M3)

This section adds a structured approval flow on top of `run.awaiting_input`.

### `run.permission_requested` (hostd → server → web)

Emitted when a run needs an explicit user decision (approve/deny) to proceed.

`data`:

- `request_id`: UUID (stable identifier for the request)
- `reason`: `permission | choice | prompt | unknown`
- `prompt`: short prompt text for UI display
- `op_tool`: optional operation tool name for UI/risk hints (e.g. `rpc.fs.read`, `rpc.fs.write`, `bash`)
- `op_args`: optional full operation args (JSON object/value) for “view full args” UI; should be redacted/truncated as needed
- `op_args_summary`: optional short args summary for list/cards (recommended max 80 chars)
- `approve_text`: suggested text to write to PTY on approve (e.g. `"y\n"`)
- `deny_text`: suggested text to write to PTY on deny (e.g. `"n\n"`)
- `actions`: optional structured approval actions (additive; old clients ignore unknown fields and fall back to approve/deny):
  - `[{ id, label, behavior? }]` where `behavior` is `approve | deny | abort | custom`
  - When present, the UI renders one button per action (label = `label`); when absent, the UI renders the legacy approve/deny buttons.
- `suggestions`: optional suggested quick replies (additive): `[{ id?, label, text? }]`

### `run.permission.approve` / `run.permission.deny` (web/cli → server → hostd)

Structured decisions for a previous `run.permission_requested`.

`data`:

- `request_id`: UUID
- `actor`: `web | cli | system` (optional)
- `selected_action_id`: optional id of the chosen `actions[]` entry (additive; hosts fall back to the envelope type when absent)

## WS-RPC (M4-A2)

WS-RPC provides request/response operations over the existing WS paths:

- web/cli → server → hostd: `rpc.*` requests
- hostd → server → web/cli: `rpc.response` responses

All RPC requests MUST include a `request_id` (UUID) in `data`. Responses echo the same `request_id`.

## Tool Events (H3)

To make tool usage auditable and renderable as a message thread, `hostd` emits tool lifecycle events
in addition to (and compatible with) `rpc.response`.

### `tool.call` (hostd → server → web)

Emitted when `hostd` is about to perform a tool operation (via WS-RPC or local unix API).

`data`:

- `request_id`: UUID (correlates call/result)
- `tool`: tool identifier (e.g. `rpc.fs.read`, `fs.search`, `git.diff`)
- `actor`: `local | web | cli | system` (best-effort; informational)
- `args`: arbitrary JSON arguments (tool-specific)

### `tool.result` (hostd → server → web)

Emitted after a `tool.call` completes.

`data`:

- `request_id`: UUID (correlates call/result)
- `tool`: same tool identifier as the call
- `actor`: `local | web | cli | system` (best-effort; informational)
- `ok`: boolean
- `duration_ms`: integer
- `result`: arbitrary JSON (present when `ok=true`)
- `error`: string (present when `ok=false`)

### `rpc.fs.read` (web/cli → server → hostd)

Read a UTF-8 file relative to the run's `cwd` (hostd enforces scope; absolute paths are rejected).

`data`:

- `request_id`: UUID
- `path`: relative file path (e.g. `"README.md"`)

### `rpc.fs.search` (web/cli → server → hostd)

Search within the run's `cwd` using ripgrep (`rg` must exist on the host).

`data`:

- `request_id`: UUID
- `q`: query string

### `rpc.fs.list` (web/cli → server → hostd)

List a directory under the run's `cwd` (hostd enforces scope; absolute paths are rejected).

`data`:

- `request_id`: UUID
- `path`: optional relative dir path (default `"."`)

Response `result`:

- `path`: same as request (string)
- `entries`: array of `{ name, is_dir, size_bytes }` (size is only populated for regular files)

### `rpc.fs.write` (web/cli → server → hostd)

Write a UTF-8 file relative to the run's `cwd`.

Notes:

- This operation is **permission-gated**: hostd emits `run.permission_requested` and waits for `run.permission.approve` / `run.permission.deny`.
- For safety/UI, `run.permission_requested.data.op_args` may contain only a redacted/truncated preview rather than full content.

`data`:

- `request_id`: UUID
- `path`: relative file path (e.g. `"README.md"`)
- `content`: UTF-8 content to write (hostd may truncate to a max size)

### `rpc.bash` (web/cli → server → hostd)

Execute a shell command (`bash -lc`) under the run's `cwd`.

Notes:

- This operation is **permission-gated**: hostd emits `run.permission_requested` and waits for `run.permission.approve` / `run.permission.deny`.
- Outputs are truncated for UI/storage.

`data`:

- `request_id`: UUID
- `cmd`: command string to execute
- `truncated`: boolean (when entry count hits max)

### `rpc.git.status` / `rpc.git.diff` (web/cli → server → hostd)

Run `git status` / `git diff` in the run's `cwd`.

`rpc.git.diff` `data`:

- `request_id`: UUID
- `path`: optional relative file path filter

### `rpc.response` (hostd → server → web/cli)

`data`:

- `request_id`: UUID
- `ok`: boolean
- `rpc_type`: the request type string (e.g. `"rpc.fs.read"`)
- `result`: arbitrary JSON (when `ok=true`)
- `error`: string (when `ok=false`)

### `rpc.run.start` (web/cli → server → hostd)

Start a new Run on a specific host. This RPC does **not** require `run_id` in the envelope. For app callers it starts a **new Thread** under the validated `project_id` with a fresh Provider Session and one Run; the server creates the Thread and binds `thread_id`/`provider_session_id` before broadcasting `run.started`. Existing-Thread operations use `POST /threads/:thread_id/input`, `rpc.threads.clear`, `rpc.threads.fork`, and `rpc.provider_sessions.resume`; app-supplied `thread_id`, `provider_session_id`, `provider_session`, `context_cleared`, `handoff_snapshot_path`, and `initial_input` fields are ignored/rejected and never trusted.

`data`:

- `request_id`: UUID
- `host_id`: target host machine id
- `tool`: `opencode` | `pi`
- `cmd`: command to run (string, executed via `bash -lc`)
- `cwd`: optional working directory on the host (string or null)
- `model`: optional per-run model override (used by `opencode` structured runs and Pi RPC runs; Pi expects `provider/model`)
- `project_id`: optional server-validated project binding (WEB-080). When present, the server requires the project to exist, belong to `host_id`, and not be archived; `cwd` defaults to the project's `root_path` and, if provided, must be an absolute directory inside `root_path` (may be a subdirectory). When omitted, hostd resolves the project from `cwd` with the same rules as `rpc.projects.ensure` and reports the descriptor in `run.started.project`; the server persists/binds it when the run is recorded. The server never infers a project from cwd string matching on its own.
- `thread_id` / `provider_session_id` / `provider_session` / `context_cleared` / `handoff_snapshot_path` / `initial_input`: **server-injected host fields only** (see `docs/hostd-local-api.md`); the server derives them from Thread/Provider Session state and never trusts client-supplied values. A host run start carrying `provider_session` MUST restore that exact Provider Session (hard failure, never a fresh fallback); `context_cleared` makes `run.context_cleared` the first event before `run.started`; `handoff_snapshot_path` validates a Host-state-dir Handoff Snapshot and delivers the fixed read-only template; `initial_input` is delivered only after a successful restore/start.

Response:

- `rpc.response` with `run_id` set in the envelope and `data.result` containing `{run_id, thread_id, provider_session_id}`; on failure `ok=false` with an error and no Thread/Run/Provider Session binding left behind

### `rpc.host.info` / `rpc.host.doctor` (web/cli → server → hostd)

Fetch host/machine information and basic health checks from a specific host. These RPCs do **not**
require `run_id` in the envelope.

`data`:

- `request_id`: UUID
- `host_id`: target host machine id

Response:

- `rpc.response` with `data.result` containing host fields and tool/dependency statuses
- for `opencode` and `pi`, `data.result.tools[*]` may also include `models`, `default_model`, and `models_error` (Pi models come from `pi --list-models` plus `~/.pi/agent/settings.json` default)

### `rpc.host.capabilities` (web/cli → server → hostd)

Return a structured capability manifest for the target host (supported RPC types, tools, deps, local socket path, etc).

`data`:

- `request_id`: UUID
- `host_id`: target host machine id

### `rpc.host.logs.tail` (web/cli → server → hostd)

Read the tail of the hostd log file for remote debugging. The host must set `HOSTD_LOG_PATH`.

`data`:

- `request_id`: UUID
- `host_id`: target host machine id
- `lines`: optional integer (default 200, max 2000)
- `max_bytes`: optional integer (default 200000, max 2000000)

Response `result`:

- `path`: log file path
- `text`: last N lines of text
- `truncated`: boolean (when file exceeds `max_bytes`)

### `rpc.host.set_default_model` (web/cli → server → hostd)

Switch the host-wide default model for a tool (WEB-078); the request may include `tool` (`opencode` default or `pi`). This complements the
per-run `model` override in `rpc.run.start`: per-run values snapshot at run
start, while this RPC rewrites the host default for future runs.

`data`:

- `request_id`: UUID
- `host_id`: target host machine id
- `new_default_model`: `provider/model` (must already appear in the host's
  model list from `rpc.host.info`; unknown values are rejected and the file
  is left untouched)

hostd behavior:

- Validates `new_default_model` against the existing model list.
- Backs up the edited config next to itself (`opencode.json.bak-<timestamp>`
  or `settings.json.bak-<timestamp>`) before writing.
- Rewrites only the top-level `model` value (other bytes preserved);
  on write/verify failure the backup is restored.
- Restarts the managed `opencode serve` so the new default takes effect
  (serve never hot-reloads config). Live runs keep their snapshot model;
  new runs pick up the new default. Concurrent writes are last-write-wins.
- Audit goes to the hostd log; nothing is written to the events table.

Response (`rpc.response`):

- `result` (when `ok=true`):
  - `previous_default_model`: string or null
  - `new_default_model`: string
  - `backup_file`: backup file name (host-local)
  - `serve_restarted`: boolean (false when no serve child was running;
    the next run starts fresh with the new config)
  - `serve_restart_error`: string or null (set when the file was updated
    but the serve restart failed; the model change itself still holds)
- `error` (when `ok=false`)

Notes:

- The server forwards this RPC opaquely: no persistence, no validation,
  and no model-value logging (redaction constraint).
- Additive: old clients/hosts ignore unknown fields/types.

### `rpc.runs.list` (web/cli → server → hostd)

List currently running runs on the host that owns the selected `run_id`.

`data`:

- `request_id`: UUID

Response:

- `rpc.response` with `data.result.runs` (array)

### `rpc.run.stop` (web/cli → server → hostd)

Stop a run with an explicit ack response (request/response style).

`data`:

- `request_id`: UUID
- `signal`: `int | term | kill` (default `term`; `int` ≈ Ctrl+C)
- `actor`: `web | cli | system` (optional)

## Threads & Provider Sessions (thread-model)

### Thread summaries and HTTP endpoints

`GET /threads` (cookie/Bearer auth) query parameters: optional `project_id`, `limit` (default 200, clamped 1..500). Returns a bare JSON array of Thread summaries sorted by `COALESCE(last_active_at, created_at)` descending, then `id` ascending.

`GET /threads/recent` accepts optional `limit` (default 50, clamped 1..200) and returns the same shape sorted by activity descending.

Thread summary:

```json
{
  "id": "thr_...",
  "project_id": "proj_...",
  "host_id": "host-...",
  "title": "web",
  "created_at": "2026-01-01T00:00:00Z",
  "last_active_at": "2026-01-02T00:00:00Z",
  "active_run_id": "run-..." ,
  "latest_run_id": "run-...",
  "run_count": 2,
  "current_run": { "...RunRow...": "..." }
}
```

- `active_run_id` is the Thread's unique active Run (`running`/`awaiting_input`/`awaiting_approval`) or `null`; `latest_run_id` is the most recent Run by `(started_at DESC, id DESC)` or `null`; `current_run` is the active Run when present, else the latest Run, else `null`.
- `host_id` is the owning Project's host. `runs` rows now include `thread_id` and `provider_session_id`; existing `opencode_session_id` remains provider metadata.
- `GET /threads/:thread_id` returns the Thread summary object plus `"runs": [RunRow, ...]` ordered `(started_at ASC, id ASC)`. Unknown id returns `404`.

`GET /threads/:thread_id/messages` (cookie/Bearer auth) is the cross-Run Thread projection:

- Query: optional `limit` (default 200, clamped 1..500), `before_id` (only global `events.id < before_id`), `after_id` (only global `events.id > after_id`), `include_output` (default `true`; `false` excludes `run.output`). Returns a bare JSON array ordered by global `events.id` ascending.
- Each message is the existing message shape plus `run_id` (owning Run) and the global `id` (`events.id`); `seq` remains the Run-local host sequence (nullable). Visible kinds are the existing messages-API set plus `run.context_cleared`, `run.context`, and `run.compaction`. `before_id`/`after_id` are stable cursors across Runs.
- `/sessions`, `/sessions/recent`, `/sessions/:id`, and `/sessions/:id/messages` are removed and return `404`. `/runs*` and `/runs/:run_id/messages` remain the execution-stream endpoints; `/auth/session` stays the App Session endpoint.

`POST /threads/:thread_id/input` (cookie/Bearer auth) request body `{ "input_id": "<uuid>", "text": "...", "actor": "web" | "cli" }` (`actor` optional, default `web`):

- Processing is serialized per Thread. If the Thread has an active Run, the server forwards `run.send_input` to that Run and returns `202 Accepted` with `{ "thread_id": "...", "run_id": "<active_run_id>", "resumed": false, "created_run": false }`.
- If the Thread has no active Run, the server requires a latest Provider Session binding on the latest Run and host capability `rpc.provider_sessions.resume`. If none exists, it returns `409 Conflict` `{ "error": "no_resumable_provider_session", "thread_id": "..." }` and creates nothing.
- Otherwise the server invokes the host Provider Session resume flow with the Thread, latest Provider Session, and this input as `initial_input`. Hostd validates the locator, restores that exact Provider Session (never a fresh fallback), and creates a new Run in the same Thread attached to the same Provider Session; only after a successful start is the input delivered. Success returns `202 Accepted` `{ "thread_id": "...", "run_id": "<new_run_id>", "resumed": true, "created_run": true }`.
- Restore/start failure returns `409 Conflict` `{ "error": "provider_session_resume_failed", "message": "..." }` (or `502` when the host is offline/unreachable) and leaves no Run/Provider Session/Thread mutation and no empty Run. Retrying with the same `input_id` is idempotent; text is never logged.
- The older `POST /runs/:run_id/input` remains available for direct execution-run clients; the PWA uses the Thread input endpoint.

### `rpc.provider_sessions.list` and `rpc.provider_sessions.search` (web/cli → server → hostd)

Host-level RPCs (no `run_id` in the envelope). `data`:

- `request_id`: UUID
- `host_id`: target host machine id (missing/offline hosts receive an explicit `rpc.response` error, never silent drop)
- `provider`: optional string, default `"opencode"`
- `q` (for `list`) / `query` (required for `search`): optional/required substring filter (1..=200 chars); host matches provider-reported title, native session id, and cwd
- `limit`: optional integer (default 50, clamped 1..200)

Hostd scans the provider-native session store/API with bounded results (no raw transcript contents), sorts `updated_at DESC, native_session_id ASC`, and returns `result.provider_sessions` of candidates:

```json
{
  "provider": "opencode",
  "native_session_id": "ses_...",
  "locator_kind": "provider_api",
  "locator": "ses_...",
  "resumable": true,
  "unavailable_reason": null,
  "title": "fix login bug",
  "cwd": "/home/me/repo",
  "updated_at": "2026-01-02T00:00:00Z",
  "project": {
    "root_path": "/home/me/repo",
    "name": "repo",
    "kind": "git",
    "git_remote": "https://github.com/example/repo.git",
    "default_branch": "main"
  }
}
```

- `locator_kind`: `provider_api | transcript_file`. `provider_api` locator is a provider API session id (OpenCode `ses_...`); `transcript_file` locator is an absolute Host-local regular transcript file path (Pi stores relay-managed sessions under `<relay_state_dir>/pi-sessions` and reports that JSONL path). A SQLite row/DB reference is never a transcript file path and must be reported not resumable instead.
- `unavailable_reason`: `null` or a closed token (`not_found`, `provider_unavailable`, `unsupported_locator`, `unreadable_locator`).
- `project` is the Host-resolved Project descriptor from the provider session's recorded cwd (same shape as `rpc.projects.ensure`, no `project_id`), used only to prefill explicit Project selection in the UI.
- The server post-processes each candidate by looking up `provider_sessions` on `(host_id, provider, native_session_id)` and injects binding fields: `bound` (bool), `unbound` (bool, inverse), `provider_session_id` (string|null), `thread_id` (string|null), `thread_title` (string|null), `project_id` (string|null), and `archived` (bool; owning Project archived). Bound entries retain the host-reported `resumable`/reason so the UI can show why a bound session cannot be restored.
- Candidates never include transcript text, raw provider files, or secrets; logging is aggregate counts only.

### `rpc.provider_sessions.resume` (web/cli → server; server-orchestrated host-level)

`data`:

- `request_id`: UUID
- `host_id`: target host machine id
- `provider`: string (currently `opencode` or `pi`)
- `native_session_id`: provider-native session id
- `locator_kind`: `provider_api | transcript_file`
- `locator`: locator string validated by hostd
- `project_id`: required only for an unbound session; explicit Project on the same `host_id`

Behavior:

- Server serializes requests per `(host_id, provider, native_session_id)`.
- If a `provider_sessions` binding already exists: resolve to its existing Thread and return `result` `{ "thread_id": "...", "provider_session_id": "...", "active_run_id": "..."|null, "latest_run_id": "..."|null, "created_thread": false, "created_run": false }`. It never creates a second Thread; if an active Run exists, clients focus that Run. No host call is required.
- If unbound: `project_id` is required and the Project must exist, belong to `host_id`, and not be archived. Server allocates a new Thread (`thr_...`) and Provider Session id (`ps_...`), forwards a host-level resume execution to hostd with the Thread/Provider Session/Project context; hostd validates the locator, restores that exact Provider Session (failure is hard error, never fresh fallback), and starts a new Run in the new Thread. The server commits/binds Thread, Provider Session, and Run only for a successful start; failures return `ok=false` and leave no records or empty Run.
- Success for an unbound resume returns `result` `{ "thread_id": "...", "provider_session_id": "...", "run_id": "...", "active_run_id": "<run_id>", "latest_run_id": "<run_id>", "created_thread": true, "created_run": true }`.
- Concurrent duplicate resumes of the same unbound native session resolve to the same Thread (no duplicates, no second Run).
- Pre-clear (historical) Provider Sessions are read-only history and are not resumable within the same Thread; only a Thread's latest Provider Session is resumable.

### `rpc.threads.clear` (web/cli → server; server-orchestrated)

`data`: `{ "request_id": UUID, "thread_id": "thr_..." }`

Behavior (serialized per Thread):

1. If the Thread has an active Run, the server sends `run.stop` with `signal=term` and waits up to `thread_clear_stop_timeout_ms` (15 s) for a terminal status. Stop failure or timeout returns `ok=false` and creates nothing.
2. With no active Run, the Thread must have at least one prior Run. The server starts a new Run on the same host/Project using the latest Run's tool/cwd/model (errors if unavailable) with a **fresh** Provider Session (`ps_...` and new provider-native session) and `context_cleared` refs. Hostd emits `run.context_cleared` as the new Run's first event (`seq=1`) before `run.started` (`seq=2`).
3. Old Runs and old Provider Sessions remain immutable read-only history bound to the same Thread; no server-side summary of old history is generated; only the latest Provider Session is implicitly resumable afterwards.
4. Success returns `result { "thread_id", "run_id": "<new_run_id>", "provider_session_id": "<new_ps_id>", "previous_run_id", "previous_provider_session_id" }`. Failure leaves no new Run/Provider Session and the old Thread state unchanged (aside from a failed stop attempt).

### `rpc.threads.fork` (web/cli → server; server-orchestrated)

`data`: `{ "request_id": UUID, "thread_id": "thr_...", "through_event_id"?: positive integer }`

Behavior (serialized per source Thread):

- Validates the source Thread; if `through_event_id` is present it must be a visible event belonging to the source Thread (else `ok=false`). Omitted `through_event_id` freezes at the latest visible event at request arrival without waiting for an active Run; in-flight outputs are captured and partial Run/tool states are explicitly marked in the snapshot.
- Builds a bounded read-only **Handoff Snapshot** Markdown document (UTF-8 ≤ `handoff_snapshot_max_bytes` = 65536 bytes) from the source Thread's visible history through the boundary. Selection prioritizes the original request, recent user/assistant turns, and key tool outcomes; omitted history is replaced by a declared marker such as `[Earlier history omitted: N events / M bytes]`, never silently dropped, and the user's new prompt is never shortened. The snapshot includes source Thread/Project/Run ids, boundary event id, generated timestamp, truncation metadata, and in-progress markers.
- Calls host `rpc.handoff.write` to atomically write the snapshot under the target Host's relay state directory (never inside the Project workspace; directory 0700, file 0600, only owner readable; content/file path never logged), obtaining an absolute path.
- Starts a **new Run in a new Thread** in the same Project on the same Host with a fresh Provider Session (`ps_...`) and `handoff_snapshot_path`; the new Run's initial input contains only the Host-readable snapshot path plus the fixed read-only safety template (never inline transcript). Source Thread and source Provider Session remain untouched; the new Thread's timeline does not copy source events; no provider session is resumed, copied, or branched.
- Failures (snapshot write, readability check, host offline, run start) return `ok=false` and leave no new Thread/Provider Session/Run; an orphan snapshot file in the state directory may remain but is not workspace-visible and never contains secrets beyond what redacted history holds.
- Success returns `result { "thread_id": "<new_thread_id>", "source_thread_id": "...", "run_id": "...", "provider_session_id": "...", "handoff_snapshot_id": "...", "handoff_snapshot_path": "..." }`. `through_event_id` is also accepted as a frozen UI boundary for future per-message Fork; current UI calls Fork without it.

### `rpc.handoff.write` (server → hostd; internal host-level RPC)

Host capability advertised in `host.hello` / `rpc.host.capabilities`. `data`: `{ "request_id": UUID, "host_id": "...", "snapshot_id": "hs_...", "content": "<UTF-8 markdown>" }`.

Hostd validates `snapshot_id` (`^[A-Za-z0-9_-]{1,64}$`), `content.len() <= 65536` bytes, writes atomically (temp file + fsync + rename) to `<relay_state_dir>/handoffs/<snapshot_id>.md` (directory 0700, file 0600; never accepts a caller-supplied path; rejects symlinks/escape), verifies the file is readable by hostd, and returns `result { "snapshot_id", "absolute_path", "bytes" }`. Errors (`ok=false`) include invalid id, content too large, write/read failure. Content and path are never written to logs.

## Projects (M7 / WEB-080)

Projects are explicit workspace entities owned by one host. The same repository path on two different hosts is two independent projects. Runtime code binds runs through `project_id`; it never derives a project by comparing cwd strings.

### Data model (`projects` table, server-side)

- `id`: server-issued primary key (`proj_...`)
- `host_id`: owning host machine id
- `root_path`: canonical host-local root path; unique together with `host_id` (`UNIQUE(host_id, root_path)`)
- `name`: display name (defaults to the basename of `root_path`; user-renamable via `rpc.projects.rename`)
- `kind`: `git | folder`
- `git_remote`: sanitized `origin` remote URL when `kind=git` (URL userinfo/credentials stripped; null for folders / no remote)
- `default_branch`: best-effort default branch name when `kind=git` (null otherwise)
- `created_at`, `last_active_at`, `archived_at`: RFC 3339 timestamps; `archived_at=null` means active

`runs.project_id` is `NOT NULL` and immutable after creation. `runs.cwd` records the actual working directory of the run and may be a subdirectory of the project's `root_path`. One-time migration of pre-project databases creates a `folder` project per existing `(host_id, cwd)` pair and backfills `project_id`. A hostd `ensure` for a git root may upgrade/merge those folder projects into the git project in one transaction (rebinding run associations inside the migration/merge transaction); runtime updates may never change `runs.project_id`.

### `GET /projects` (Bearer auth)

Query parameters (all optional):

- `host_id`: filter to one host
- `include_archived`: `true` includes archived projects (default `false`; archived projects are hidden)
- `q`: case-insensitive substring filter over `name`, `root_path`, and `git_remote`
- `limit`: max rows (default 200, clamped 1..500)

Returns a bare JSON array sorted by most recent activity (`COALESCE(last_active_at, created_at)` descending, then `name` ascending). Each item is a project row with a nested `counts` object:

```json
{
  "id": "proj_...",
  "host_id": "host_...",
  "root_path": "/home/me/repo",
  "name": "repo",
  "kind": "git",
  "git_remote": "https://github.com/example/repo.git",
  "default_branch": "main",
  "created_at": "2026-01-01T00:00:00Z",
  "last_active_at": "2026-01-02T00:00:00Z",
  "archived_at": null,
  "counts": { "total_runs": 3, "active_runs": 1, "awaiting_runs": 1 }
}
```

`total_runs` counts all runs bound to the project; `active_runs` counts `status='running'`; `awaiting_runs` counts `awaiting_input` + `awaiting_approval`.

### `rpc.projects.ensure` (web/cli → server → hostd)

Host-level RPC (no `run_id` in the envelope). `data`:

- `request_id`: UUID
- `host_id`: target host machine id (must be connected; the server returns an error response for unknown/offline hosts instead of dropping the request)
- `path`: host-local path inside the wanted project (a subdirectory resolves to its project root)

hostd canonicalizes `path` and resolves the project root per the rules in `docs/hostd-local-api.md` (`git rev-parse --show-toplevel` when inside a git repository, otherwise folder fallback), returning:

```json
{
  "request_id": "...",
  "ok": true,
  "rpc_type": "rpc.projects.ensure",
  "result": {
    "root_path": "/home/me/repo",
    "name": "repo",
    "kind": "git",
    "git_remote": "https://github.com/example/repo.git",
    "default_branch": "main",
    "project_id": "proj_...",
    "project": { "...full project row including counts omitted..." }
  }
}
```

The server intercepts hostd's successful result and upserts the project idempotently by `(host_id, root_path)`, then injects `project_id` and `project` into `result` before forwarding the `rpc.response` to the requesting app. When a `git` resolution's `root_path` differs from existing `folder` projects on the same host that lie at that root or inside it, the server upgrades/merges those rows into one git project in a single transaction, preserving a custom project name unless it matched the basename of the old root, and rebinding the runs of merged folder projects. Re-running `ensure` for the same `(host_id, root_path)` is idempotent and returns the same `project_id`.

### `rpc.projects.rename` (web/cli → server)

Server-handled WS-RPC (does not require the host to be online). `data`:

- `request_id`: UUID
- `project_id`: project to rename
- `name`: non-empty trimmed display name (≤ 200 characters)

Response `result` contains `{ "project": { ...full project row... } }`. Unknown `project_id` or blank/too-long names return `ok=false` with an error. Rename never touches runs and is idempotent.

### `rpc.projects.archive` (web/cli → server)

Server-handled WS-RPC (does not require the host to be online). `data`:

- `request_id`: UUID
- `project_id`: project to archive/unarchive
- `archived`: optional boolean (default `true`)

Archiving sets `archived_at` to the current time only if it was previously null (idempotent: re-archiving keeps the original timestamp); `archived: false` clears `archived_at`. Response `result` contains `{ "project": { ...full project row... } }`. Archived projects keep all runs/events; starting a new run with an archived `project_id` is rejected.

### `rpc.host.rotate_token` (web/cli → server)

Roadmap name: `rotate_host_token` (wire type `rpc.host.rotate_token`).

Server-handled WS-RPC (the host need not be online; requires app Bearer auth). Rotates a host's shared credential without immediately breaking existing deployments.

`data`:

- `request_id`: UUID
- `host_id`: target host machine id (must exist in `hosts`)
- `new_token`: non-empty new shared token (≤512 chars; never logged, never echoed)

Behavior:

- Rejects unknown `host_id` and a `new_token` whose hash equals the current hash.
- Hashes `new_token` with `sha256`; stores `token_hash_prev = old token_hash`, `token_hash = new hash`, `grace_until = now + 24 h` in one transaction.
- Invariant: `token_hash_prev` and `grace_until` are all-present-or-absent (enforced by a DB trigger). `grace_until` must be strictly in the future at rotation time.
- `/ws/host` TOFU accepts the current hash or the previous hash only while `UTC now < grace_until`; at `now >= grace_until` the previous hash is rejected and the expired previous slot is cleared (`token_hash_prev=NULL, grace_until=NULL`) without affecting the current hash.

Response `result` contains `{ "host_id": "...", "rotated_at": "...", "grace_until": "..." }`; neither token nor hashes are returned.

## Mobile pairing, cookie sessions & Web Push (P4 / SRV-003)

Roadmap P4 adds mobile access while keeping the single-admin model. `/auth/login` + JWT remain for CLI/API; browsers use a 30-day HttpOnly Cookie app session created by password login or a one-time pairing code. Pairing is the convenience path to associate a phone PWA with this relay server: the QR/link embeds the server origin and `/#/pair?code=<code>`.

### Limits (single source: `protocol/src/limits.rs`)

| Limit | Value | Enforcement |
|---|---|---|
| Pairing code TTL | 300 s (5 min) | `POST /pair/complete` rejects expired/unused-checked codes; one-time only |
| App session TTL | 2,592,000 s (30 days) | Cookie `Max-Age=2592000`; expired/revoked sessions rejected with 401/4401 |
| Push declarative payload | ≤ 4096 B JSON (AES128GCM plaintext ≤3993 B) | Server payload builder caps body; `sad-web-push` enforces AES128GCM payload limit; encrypted HTTP body ≤4096 B |
| Push coalesce window | 1000 ms per run | `PushService` merges multiple triggers for the same run before sending |
| Push stale TTL | 900 s (15 min) | Waiting-type trigger is dropped unless run still awaiting the matching request and event age ≤15 min |
| Push send timeout | 10 s | `sad-web-push` hyper-rustls client timeout; failures counted, never block sockets |
| Push trigger queue | 256 | Bounded in-memory trigger queue; when full the oldest pending trigger is dropped and `queue_dropped` increments |

### Tables (server-side SQLite, additive)

- `app_sessions(id TEXT PRIMARY KEY, token_hash TEXT NOT NULL UNIQUE, created_at TEXT NOT NULL, expires_at TEXT NOT NULL, last_seen_at TEXT, revoked_at TEXT)`: `token_hash = sha256(cookie_value)`; cookie value is 32 random bytes base64url (43 chars). Never store/log plaintext token.
- `pairing_codes(code_hash TEXT PRIMARY KEY, created_at TEXT NOT NULL, expires_at TEXT NOT NULL, used_at TEXT)`: `code_hash = sha256(code)`; code is 32 random bytes base64url; single-use via transactional `used_at` update.
- `push_subscriptions(id TEXT PRIMARY KEY, app_session_id TEXT NOT NULL, endpoint TEXT NOT NULL UNIQUE, p256dh TEXT NOT NULL, auth TEXT NOT NULL, created_at TEXT NOT NULL, last_success_at TEXT)`: bound to the app session; logout/revocation/expiry removes its subscriptions. `endpoint` must be https (explicit test-only allow-insecure switch otherwise), keys non-empty and bounded lengths.

### Cookie and auth semantics

- Cookie name `relay_session`, attributes `Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000`; add `Secure` when the request is HTTPS (direct or via `X-Forwarded-Proto: https`).
- `POST /auth/login` sets a fresh app session cookie AND returns `{access_token}` for CLI/API; username/password rules unchanged (single admin).
- `POST /pair/start` requires authenticated cookie or Bearer. Creates a pairing code, returns `{code, url, qr_svg, expires_at}` where `url = <PUBLIC_BASE_URL>/#/pair?code=<code>` (fallback origin from request `Host`/`X-Forwarded-Proto` when unset), and `qr_svg` is server-generated SVG (`qrcode` crate). Code is never logged.
- `POST /pair/complete {code}` has no auth but shares the per-source pre-auth limiter. On success (unused and `now < expires_at`) it marks `used_at`, inserts an `app_session` expiring in 30 days, sets `relay_session`, returns `{username, expires_at}`. Invalid/expired/replayed codes return `401`.
- `GET /auth/session` returns `{authenticated:true, username, expires_at}` for valid Bearer or cookie auth; expired/revoked/missing returns `401`.
- `POST /auth/logout` revokes the cookie session (`revoked_at`), deletes its push subscriptions, clears cookie (`Max-Age=0`). Without a cookie session it is a no-op success.
- `/ws/app` accepts either Bearer (query `?token=` or `Authorization: Bearer`, CLI compat) or the Cookie. Expired/revoked credential closes `4401` (`auth_expired`/`auth_failed`). Browser PWA omits `token` from the WS URL.
- `/auth/login`, `/auth/session`, `/auth/logout`, `/pair/*` never log passwords, cookies, pairing codes, or raw credentials.

### Web Push config & credentials

- Env: `VAPID_PRIVATE_KEY` = 32-byte P-256 private scalar in unpadded base64url (43 chars, e.g. from `scripts/gen-vapid.sh`); `VAPID_SUBJECT` = contact subject (default `mailto:admin@localhost`); `PUBLIC_BASE_URL` = canonical HTTPS origin (no trailing slash) used for absolute push `navigate` URLs and pairing links.
- Server derives the 65-byte uncompressed public key from `VAPID_PRIVATE_KEY` at startup using `sad-web-push` (`PartialVapidSignatureBuilder::get_public_key`); no separate public-key env to drift. Push is disabled (`GET /push/config` → `enabled:false`, `public_key:null`) when private key is missing/invalid or `PUBLIC_BASE_URL` is missing; a single warning line is logged without secrets. Production requires HTTPS and these values.
- `GET /push/config` returns `{ "enabled": true, "public_key": "<base64url 65B>", "subject": "mailto:..." }` (no auth; contains no secret).
- `POST /push/subscribe` body mirrors browser `PushSubscription.toJSON()`: `{ "endpoint": "https://...", "keys": { "p256dh": "...", "auth": "..." } }`; server validates lengths/formats, upserts by unique endpoint and binds it to the current `app_session_id` (cookie session required; Bearer-only API call returns 401).
- `POST /push/unsubscribe` body `{ "endpoint": "https://..." }`; deletes only when endpoint belongs to the current cookie session.
- Push endpoints returning HTTP 404 / `EndpointNotFound` or 410 / `EndpointNotValid` cause the server to delete that subscription; successful sends update `last_success_at`.

### Triggers, coalescing, payload

Only three host→server event types trigger push:

1. `run.permission_requested` (approval needed)
2. `run.awaiting_input`
3. `run.exited` with `data.exit_code != 0` (failure/ended non-zero; exit 0 never pushes)

Server handling:

- Host events are observed after persistence/broadcast bookkeeping; PushService enqueues with a bounded queue and coalesces per `run_id` for 1 s. If the queue is full, the oldest pending trigger is dropped and aggregate `queue_dropped` is incremented.
- Before sending, the worker re-checks the DB: for permission/input triggers the run must still be `awaiting_approval`/`awaiting_input`, its `pending_request_id` must match the trigger's `request_id`, and the trigger age must be ≤15 min; otherwise it counts `skipped_stale` and sends nothing. A resolved/obsolete approval is never pushed. Non-zero `run.exited` sends once.
- Network sends run in the PushService background worker with bounded timeouts; they never block `/ws/host` or `/ws/app` loops.

Payload (Declarative Web Push JSON shared by iOS declarative and SW fallback; ≤4096 B):

```json
{
  "web_push": 8030,
  "notification": {
    "title": "需要审批",
    "body": "fs.write 请求审批",
    "navigate": "https://relay.example.com/#/r/run-...?focus=approval&req=req-...",
    "app_badge": 1,
    "tag": "relay-run-<run_id>",
    "data": { "run_id": "run-...", "kind": "permission_requested", "seq": 7 }
  }
}
```

Rules:

- `title`, `navigate` (absolute URL), and `web_push:8030` are required. `navigate` is never truncated or dropped; if serialized JSON exceeds 4096 B (or AES128GCM plaintext limit 3993 B), only `body` is shortened until it fits.
- `navigate` targets `/#/r/<run_id>?focus=approval&req=<request_id>` for permission requests (and permission awaiting_input with request_id), `/#/r/<run_id>?focus=input&seq=<seq>` for prompt awaiting_input, or `/#/r/<run_id>?focus=exit&seq=<seq>` for non-zero exit.
- `body` is one line of redacted summary (≤200 chars; never raw args/input/prompt content). `app_badge` is the count of runs currently `awaiting_approval`. `data` carries only `{run_id, kind, seq}`.
- Send uses `sad-web-push` (AES128GCM encryption + ES256 VAPID, hyper-rustls); VAPID `sub` uses `VAPID_SUBJECT`.
- Logging is aggregate counters only (`push_sent_total`, `push_failed_total`, `push_deleted_total`, `push_coalesced_total`, `push_skipped_stale_total`, `push_queue_dropped_total`); never log endpoints, p256dh/auth, notification bodies/titles, VAPID key material, pairing codes or tokens.

### Browser deep links & service worker

- PWA routes (hash based, no router dependency): `/#/pair?code=<code>` exchanges the pairing code and enters the session; `/#/r/<run_id>?focus=approval&req=<request_id>` selects the run, subscribes to it, and opens the existing ApprovalModal pre-filled when the pending request matches (if unauthenticated, the target is remembered and applied after login/pairing).
- VitePWA uses `injectManifest` with handwritten `web/src/sw.ts`: `push` parses the payload; if `web_push !== 8030` or `notification.title`/`notification.navigate` is missing it ignores the event without calling `showNotification`; otherwise it calls `showNotification(title, {body, tag, data: {navigate, ...}})` as the Chrome/Android fallback. `notificationclick` closes the notification, focuses an existing same-origin window and navigates it to `navigate`, or opens a new window.
- Subscription: client prefetches `GET /push/config`; the subscribe button calls `pushManager.subscribe({userVisibleOnly:true, applicationServerKey})` synchronously inside the user gesture (WebKit transient activation is consumed by awaits), then POSTs `/push/subscribe`. On every app launch it re-checks `pushManager.getSubscription()` and silently re-POSTs the current subscription (iOS does not fire `pushsubscriptionchange`). Safari tabs that are not installed/standalone show an "add to Home Screen" hint instead of a subscribe button. Notification permission denial is shown explicitly without prompting again.
- Manifest includes 192/512/maskable icons and `apple-touch-icon`; `index.html` includes `viewport-fit=cover` and standalone meta tags. HTTPS (Caddy or `tailscale serve` + `PUBLIC_BASE_URL=https://...`) is a hard prerequisite for PWA/Web Push; server keeps listening on HTTP.

## Messages API (M5)

`GET /runs/:run_id/messages?limit=200[&before_id=...][&after_seq=...][&include_output=...]` (Bearer auth)

Visible kinds in this Run-scoped endpoint include `run.context_cleared`, `run.context`, and `run.compaction` in addition to the existing execution-message kinds (`run.started`, `run.output`, `run.input`, permissions, `run.exited`, `tool.call`, `tool.result`).

- `before_id`: paginate backwards (only events with `id < before_id`).
- `after_seq`: incremental backfill (only events with `seq > after_seq`); omitted = old behavior.
- `include_output`: default `true`; `false` excludes `run.output` (unchanged by `after_seq`).

Each message carries `id`, `seq` (nullable for events without a host seq), `ts`, `role`, `kind`, `text`.

Thread history uses `GET /threads/:thread_id/messages` (see Threads & Provider Sessions), which projects existing events across all Runs of a Thread using the global `events.id` cursor (`before_id`/`after_id`), and adds `run_id`/global `id` to each message. `/sessions*` routes are removed.
