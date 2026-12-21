# Handoff Evidence: web-032-error-summary

> 本文件为本 change 的完成证据（缺失=未完成）。计划：`.aiws/plan/2026-12-21_16-21-19-web-032-error-summary.md`。

## Status

DONE（实现 + 验证全过；goal `relay-backlog` candidate `web-032-error-summary`）

## Completed

- [x] `server/src/db.rs`：`runs.last_stderr`/`runs.has_tool_error` schema + 兼容迁移、`RunRow` 字段与 4 处 SELECT 投影、`append_run_stderr`（尾部 200 字符）/`mark_run_tool_error`、回归单测。
- [x] `server/src/main.rs`：host 事件桥落库 stderr 与 `tool.result ok=false`；测试行字面量同步。
- [x] `web/src/lib/stores/types.ts` + `utils.ts`：`RunRow.last_stderr/has_tool_error`；`isRunError`/`runErrorSummary`/`truncateCharsTail`/`RUN_ERROR_STDERR_MAX_CHARS=200`；`statusLabel` 在 host_offline 后优先判错误。
- [x] `web/src/lib/stores/relay-store.svelte.ts`：`selectedErrorSummary` 派生、WS stderr/tool.result/run.exited 实时更新、`#runsUpdateInPlace` 同步 `selectedThreadDetail`、`statusLabel` 委托统一实现。
- [x] `web/src/lib/components/SessionDetail.svelte` + `web/src/lib/pages/SessionsPage.svelte`：`context-bar` 下错误摘要块（role=alert、exit_code、工具调用失败、截断提示、等宽 stderr、空 stderr 兜底、--danger 错误色、1440/768/390 响应式）。
- [x] `web/src/lib/stores/utils.test.ts`、`web/tests/e2e/fixtures/app.ts`、`web/tests/e2e/error-summary.spec.ts`：单测 + 历史/实时/正常会话 3 条 E2E。
- [x] 需求合同/CHANGELOG/plan/proposal/tasks/evidence/review/screenshots/.ws-change.json 完整。

## Files Changed

| 文件 | 变更 |
|---|---|
| `server/src/db.rs` | runs 新列 + 迁移、RunRow 字段投影、stderr/tool error 落库函数、单测 |
| `server/src/main.rs` | host 桥接 run.output(stderr) 与 tool.result ok=false；测试行补字段 |
| `web/src/lib/stores/types.ts` | RunRow additive 字段 |
| `web/src/lib/stores/utils.ts` | 错误判定、摘要与 200 字符尾部截断 helper；statusLabel 错误优先 |
| `web/src/lib/stores/relay-store.svelte.ts` | selectedErrorSummary 派生、WS 实时更新与 detail 同步 |
| `web/src/lib/stores/utils.test.ts` | 错误判定/摘要/截断单测 |
| `web/src/lib/components/SessionDetail.svelte` | 错误摘要 UI 与样式 |
| `web/src/lib/pages/SessionsPage.svelte` | errorSummary 透传 |
| `web/tests/e2e/fixtures/app.ts` | `?e2e_error=1` 历史错误 run + 实时 WS 错误流 |
| `web/tests/e2e/error-summary.spec.ts` | 3 条错误摘要 E2E |
| `.aiws/requirements/requirements-issues.csv` | WEB-032 TODO→DONE，API_Impact additive 说明（保持 CRLF） |
| `.aiws/requirements/CHANGELOG.md` | WEB-032 条目 |
| `.aiws/plan/2026-12-21_16-21-19-web-032-error-summary.md` | 计划 + light Frontend plan |
| `.aiws/changes/web-032-error-summary/` | proposal/tasks/evidence/review/handoff/shots/.ws-change.json |

未改动：`hostd/`、`protocol/`、`docs/`、依赖清单、ChatFeed、输出自动滚动、审批弹窗、工作台结构。

## Verification

- `cd web && bun run test:unit` → **9 files / 152 passed**
- `cargo test -p relay-server` → **69 passed**
- `cd web && bun run build` → 成功
- 聚焦 Playwright error-summary → **3 passed**
- 全量 Playwright → **226 passed, 80 skipped, 0 failed (10.9m)**（注：同日首次全量 desktop `refresh-perf` 的 scroll max frame 偶发 49.9ms 超 34ms，聚焦重跑 33.4ms 通过，随后全量重跑 0 failed）**
- ui-gate → **26 pass / 1 known fail（W8 SPA 壳 h1=0）**
- `python3 .aiws/tools/requirements_contract.py validate` → OK
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → 通过（exit 0，无错误）
- `aiws validate .` → ok: true，issues: []

## Evidence

- `evidence/verify-2026-12-21.md`：完整验证与实现摘要
- `evidence/shots/error-{1440-light,1440-dark,768,390}.png`：四张视觉截图
- `review/spec-review.md`、`review/quality-review.md`
