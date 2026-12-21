# Handoff Evidence: web-074-structured-todo

> 本文件为本 change 的完成证据（缺失=未完成）。计划：`.aiws/plan/2026-12-21_17-22-08-web-074-structured-todo.md`。

## Status

DONE（实现 + 验证全过；goal `relay-backlog` candidate `web-074-structured-todo`）

## Completed

- [x] `hostd/src/opencode_serve.rs`：新增 `fetch_todos`（legacy `GET /session/:id/todo`，非数组报错）与 `normalize_todos`（`{content,status,priority}`，trim/非空/500 字符/最多 100 项/缺省 pending+medium）；单测覆盖归一化/上限与本地 HTTP 请求路径断言。
- [x] `hostd/src/run_manager.rs`：`ServePumpState.last_todos` 去重签名、`serve_emit_todos_if_changed` 发 additive `run.todo`、`map_serve_event` 处理 `todo.updated`、`serve_catch_up` 补偿拉 `/todo`；单测覆盖映射/去重/completed 刷新/空列表 `[]`。
- [x] `server/Cargo.toml` + `server/src/db.rs` + `server/src/main.rs`：sqlx `json` feature；`runs.session_todos TEXT` + best-effort `ALTER TABLE`；`RunRow.session_todos` additive（null/数组）；`record_run_started` 冲突重置 NULL；`set_run_session_todos`；事件桥将 `run.todo` 数组落库；单测覆盖 fresh null/写入数组/写入 `[]`/重启重置。
- [x] `web/src/lib/stores/types.ts` + `utils.ts` + `utils.test.ts`：`SessionTodo`/`RunRow.session_todos`；`normalizeSessionTodos`/`todoStatusState`/`todoStatusLabel`/`sessionTodoProgress`/`extractTodoSuggestions`；3 条新单测。
- [x] `web/src/lib/stores/relay-store.svelte.ts`：派生 `selectedStructuredTodos`/`selectedTodoSuggestions`（结构化非 null 隐藏文本建议）；WS `run.todo` 经 `#runsUpdateInPlace` 同步；切换会话容错加载/保存 localStorage 待办。
- [x] UI：`TodoPanel.svelte` 结构化优先“OpenCode 计划”（只读/进度/状态标签/空态/自动同步说明），缺失才回落文本建议，`本地补充` 独立；`WorkbenchPanel.svelte` 透传/计数覆盖/空态/样式覆盖；`SessionDetail.svelte`、`SessionsPage.svelte` 透传。
- [x] 测试：`fixtures/app.ts` 新增 `?e2e_todo=1|empty|fallback` 种子；`structured-todo.spec.ts` 4 条 E2E 覆盖结构化优先、WS 自动刷新 completed、缺失回落、结构化空列表不回落。
- [x] 需求合同/CHANGELOG/plan/proposal/tasks/evidence/review/shots/.ws-change.json 完整；全量 Playwright 238 passed / 80 skipped / 0 failed（11.3m）。

## Files Changed

| 文件 | 变更 |
|---|---|
| `hostd/src/opencode_serve.rs` | `fetch_todos`/`normalize_todos` 与单测 |
| `hostd/src/run_manager.rs` | `last_todos`、`run.todo` 映射/去重/catch-up 与单测 |
| `server/Cargo.toml` | sqlx `json` feature |
| `server/src/db.rs` | `runs.session_todos` 列/迁移、`RunRow` 字段投影、`set_run_session_todos`、单测 |
| `server/src/main.rs` | host 桥接 `run.todo` 落库；测试行补字段 |
| `web/src/lib/stores/types.ts` | `SessionTodo` 与 `RunRow.session_todos` |
| `web/src/lib/stores/utils.ts` | 结构化 todo 归一化/状态/进度/文本建议 helpers |
| `web/src/lib/stores/utils.test.ts` | 3 条新单测 |
| `web/src/lib/stores/relay-store.svelte.ts` | 派生、WS `run.todo` 更新、按 run 加载/保存本地待办 |
| `web/src/lib/components/TodoPanel.svelte` | 结构化计划优先 UI + 本地补充/文本回落 |
| `web/src/lib/components/WorkbenchPanel.svelte` | `structuredTodos` 透传、tab 计数/空态/样式覆盖 |
| `web/src/lib/components/SessionDetail.svelte` | `structuredTodos` 透传 |
| `web/src/lib/pages/SessionsPage.svelte` | 传 `selectedStructuredTodos`/`selectedTodoSuggestions` |
| `web/tests/e2e/fixtures/app.ts` | `?e2e_todo=1|empty|fallback` 种子与输出建议 |
| `web/tests/e2e/structured-todo.spec.ts` | 4 条结构化 todo E2E |
| `.aiws/requirements/requirements-issues.csv` | WEB-074 TODO→DONE，API_Impact/Tests/Evidence/Notes 更新（保持 CRLF） |
| `.aiws/requirements/CHANGELOG.md` | WEB-074 条目 |
| `.aiws/plan/2026-12-21_17-22-08-web-074-structured-todo.md` | 计划 + light Frontend plan |
| `.aiws/changes/web-074-structured-todo/` | proposal/tasks/evidence/review/handoff/shots/.ws-change.json |

未改动：`protocol/`、`docs/`、其他工作台 tab、审批/ChatFeed、依赖版本（仅启用 sqlx 既有 json feature）。

## Verification

- `cargo test -p relay-hostd` → **75 passed**
- `cargo test -p relay-server` → **70 passed**
- `cd web && bun run test:unit` → **9 files / 155 passed**
- `cd web && bun run build` → 成功
- 聚焦 Playwright structured-todo → **4 passed**
- 全量 Playwright → **238 passed, 80 skipped, 0 failed (11.3m)**
- ui-gate → **26 pass / 1 known fail（W8 SPA 壳 h1=0）**
- `python3 .aiws/tools/requirements_contract.py validate` → OK
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → 通过（exit 0）
- `aiws validate .` → `valid: true`，`issues: []`

## Evidence

- `evidence/verify-2026-12-21.md`：完整验证与实现摘要
- `evidence/shots/todo-{1440-light,1440-dark,768,390}.png`：四张视觉截图
- `review/spec-review.md`、`review/quality-review.md`
