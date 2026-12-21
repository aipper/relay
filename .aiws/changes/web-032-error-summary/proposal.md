# Proposal: web-032-error-summary

## Goal

落实需求合同 WEB-032（`web.session.detail.error_summary`，来源 `REQUIREMENTS.md:L270-L271`）：会话处于错误状态时，详情页显示原因摘要，优先展示 `exit_code` 与最后 `stderr` 片段（`stderr` 截断 200 字符），错误颜色与列表一致。

## Problem / Current Evidence

- `web/src/lib/stores/types.ts` 的 `RunRow` 目前只有 `exit_code?: number | null`，没有 `last_stderr` 字段。
- `web/src/lib/stores/utils.ts` 与 `web/src/lib/stores/relay-store.svelte.ts` 中的 `statusLabel` 仅把 `status === "exited" && exit_code != 0` 判为错误；尚未覆盖 `tool.result ok=false` 作为错误触发条件。
- `web/src/lib/components/SessionDetail.svelte` 顶部只显示状态胶囊与工具/模型等元信息，没有任何错误摘要块。
- `server/src/main.rs` 的 `run.exited` 事件目前只带 `exit_code`；DB `runs` 表也只有 `exit_code`。历史 run 的终端输出由 store 的 `outputByRun` 缓冲，但未见持久化的 `last_stderr` 字段。
- 需求 CSV 的 Data_Model 写的是 `RunRow(exit_code,last_stderr)`，Notes 同时标注“实施前需复核范围”。下一 session 必须先做一次范围复核，再选择最小且符合合同的数据路径（例如由已有输出/事件派生并填充 `RunRow.last_stderr`，或评估 server/protocol/db 的最小增量；若确需 API/schema 扩展，记录原因并同步合同）。

## Scope (expected, confirm in design)

- 前端：`web/src/lib/stores/types.ts`、`web/src/lib/stores/utils.ts`、`web/src/lib/stores/relay-store.svelte.ts`、`web/src/lib/components/SessionDetail.svelte`（以及必要的 `SessionsPage.svelte` 透传）。
- 错误判定统一：`exit_code != 0` 或 `tool.result ok=false`（列表与详情一致）。
- 错误摘要 UI：详情页显示 `exit_code` + 最后 stderr 片段（截断 200 字符）；无 stderr 时显示可读的兜底（例如退出码/错误状态）；颜色与列表错误态一致；适配 1440/768/390 与明暗主题。
- 测试：`web/src/lib/stores/utils.test.ts` 单测；`web/tests/e2e/fixtures/app.ts` 与对应 e2e 覆盖错误 run 摘要（以及 tool.result ok=false 情形，如合同要求）。
- 合同：`.aiws/requirements/requirements-issues.csv` 仅更新 WEB-032 行（保持 CRLF），`.aiws/requirements/CHANGELOG.md` 增加条目。

## Non-goals

- 不重做终止会话/中断按钮，不改审批弹窗，不改 ChatFeed 主流程，不重构无关工作台模块。
- 不引入新的外部依赖或后台任务。

## Decisions (to confirm in t01-design)

- D1 数据来源：优先复用已有输出/事件派生 vs 扩展 server/protocol/db 字段；依据合同 `no api change` 与现有 `RunRow` 语义做 Yes/No 结论并写入证据。
- D2 `tool.result ok=false` 的错误状态落点：仅 UI 派生错误态，还是需要同步影响列表排序/状态标签；保持列表与详情一致，避免破坏既有 e2e。
- D3 stderr 截断语义：按字符数 200 截断，保留尾部，显示省略标记；空 stderr 的兜底文案。

## Acceptance

- 错误 run（`exit_code != 0`）在详情页显示错误摘要，包含退出码与最后 stderr 尾部，stderr 截断到 200 字符以内，错误色与列表错误标签一致。
- `tool.result ok=false` 满足合同触发条件时，详情页同样展示错误摘要（按设计结论落位）。
- 既有单测、构建、Playwright 聚焦+全量、ui-gate（记录既有 W8）、`aiws validate` 与 `ws_change_check --strict` 通过。
- `.aiws/changes/web-032-error-summary/` 具备 tasks、evidence、review、handoff 与合同更新。

## Rollback

- 单 change 分支/提交；回滚前端 UI/派生改动即可恢复现状，合同/CHANGELOG 同步恢复。
