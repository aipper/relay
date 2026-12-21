# Proposal: web-074-structured-todo

## Goal

落实需求合同 WEB-074（`web.opencode.todo.structured_auto_complete`，`REQUIREMENTS.md` / `requirements-issues.csv` 第 28 行）：PWA 在 OpenCode structured session 下优先展示结构化 session todo；任务完成后自动刷新 completed；`localStorage` 建议仅作补充，不得仅依赖 `run.output` 文本解析维护计划状态；结构化 todo 缺失时才回落到 `TODO:`/`- [ ]` 文本建议。

## Problem / Current Evidence

- `web/src/lib/stores/relay-store.svelte.ts` 目前仅维护 `todos` localStorage 列表（`addTodo`/`toggleTodo`/`removeTodo`）与 `todoText` 文本建议；`TodoPanel.svelte`/`WorkbenchPanel.svelte` 只消费这些本地数据。
- `server/src`、`hostd/src`、`protocol/src` 当前无结构化 todo 事件/字段（已 grep 无 `todo` 命中）；OpenCode structured session 的真实 todo 状态尚未接入。
- 需求合同要求 api additive、可观察性：计划状态与 agent 真实进度一致；手动测试要点：session todo visible; completed auto refreshes。

## Scope (expected, confirm in design)

- hostd/opencode 事件：确认 OpenCode structured 输出/事件中结构化 todo 的数据形状与拉取/刷新方式（事件流或 additive API），落库/转发为 additive 数据。
- server/protocol（如需）：additive 透传/持久化 session todo；不改既有事件语义。
- web：store/UI 优先展示结构化 session todo，任务完成时自动刷新 completed；localStorage 建议仅补充；缺结构化 todo 时回落文本建议。
- 测试：单测 + e2e fixture（结构化 todo 展示、完成自动刷新、缺失回落），适配 1440/768/390。

## Non-goals

- 不重构工作台/会话列表/审批；不引入新外部依赖；不改变现有 localStorage 手动待办的新增/勾选/删除语义（作为补充保留）。

## Decisions (to confirm in t01-design)

- D1 结构化 todo 数据来源：OpenCode structured event/API 的实际字段与刷新机制（必要时 hostd/server additive 落库；禁止文本解析充当结构化源）。
- D2 自动完成刷新：completed 状态如何随 OpenCode 真实进度更新（事件驱动 vs 刷新拉取），以及与会话切换/重连的清理。
- D3 回落边界：结构化 todo 缺失（字段为 null/空）时才启用 `TODO:`/`- [ ]` 文本建议；结构化空列表不应被文本建议覆盖。

## Acceptance

- 当前会话为 opencode structured session 且存在结构化 todo 时，待办面板优先显示真实结构化 todo。
- 任务完成后 completed 状态自动刷新（无需手动刷新页面）。
- 结构化 todo 缺失时回落既有文本建议；`localStorage` 仅作补充。
- 单测、构建、聚焦/全量 Playwright、ui-gate（记录 W8 known fail）、合同/change 校验通过并留证。

## Rollback

- 单 change 分支/提交；回滚 hostd/server additive 字段或前端展示逻辑即可；DB/协议若无破坏性变更可保留；合同/CHANGELOG 同步恢复。
