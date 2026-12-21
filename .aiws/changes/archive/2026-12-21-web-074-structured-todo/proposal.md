# Change Proposal: web-074-structured-todo

> Title: OpenCode 结构化 todo 展示与自动完成（WEB-074）
>
> Created: 2026-12-21T09:12:08Z

## Bindings

- `Change_ID:` web-074-structured-todo
- `Req_ID:` WEB-074
- `Problem_ID:` none
- `Contract_Row:` WEB-074
- `Plan_File:` .aiws/plan/2026-12-21_17-22-08-web-074-structured-todo.md
- `Evidence_Path:` .aiws/changes/web-074-structured-todo/evidence/
- `Change_Type:` frontend-behavior-feature
- `Goal:` relay-backlog / web-074-structured-todo

> 遵循 `AI_WORKSPACE.md` 的 change/task/evidence 协议。

## 目标与非目标

**目标：**
- 落实需求合同 WEB-074（`web.opencode.todo.structured_auto_complete`，`REQUIREMENTS.md` / `.aiws/requirements/requirements-issues.csv` 第 28 行）：OpenCode structured session 优先展示真实结构化 session todo；任务完成后自动刷新 completed；localStorage 手写待办仅作补充；仅当结构化 todo 缺失时回落 `run.output` 的 `TODO:` / `- [ ]` 文本建议。
- hostd 通过 legacy OpenCode serve `GET /session/{sessionID}/todo` 与 SSE `todo.updated` 获取结构化 todo，以 additive `run.todo` 事件发给 server；server 持久化到 `runs.session_todos` 并通过 `RunRow.session_todos` additive 暴露。
- 前端待办面板优先渲染“OpenCode 计划”（状态/进度/只读列表），WS `run.todo` 实时刷新 completed 状态；缺失时回落到文本建议。

**非目标：**
- 不升级 hostd 适配 OpenCode v2 `/api/...`；沿用既有 legacy 1.18.31 `/session`/`/event` 契约。
- 不做结构化 todo 手动编辑；不新增 HTTP endpoint；不重构工作台其他 tab/审批/ChatFeed；不引入新依赖。

## 需求依据与现状

- 需求合同 WEB-074：当前会话为 opencode structured session 且存在结构化 todo 时优先显示；任务完成后自动刷新 completed；禁止仅依赖 `run.output` 文本解析维护计划状态；缺失才回落 `TODO:` / `- [ ]` 文本建议；API Impact 为 `api additive`。
- 现状：`web/src/lib/stores/relay-store.svelte.ts` 仅有 `todos`（localStorage 新增/勾选/删除）与空 `todoSuggestions`；`TodoPanel.svelte`/`WorkbenchPanel.svelte` 无结构化 todo 概念；`hostd/src/run_manager.rs` 未处理 `todo.updated`；`hostd/src/opencode_serve.rs` 无 `/session/:id/todo` 调用；server `runs` 无 todo 字段。
- 外部实测（隔离 legacy OpenCode 1.18.31 `/tmp/ocpkg/package/bin/opencode`）：`GET /session/{sessionID}/todo` → `Todo[]`（必填 `content/status/priority`；status=`pending|in_progress|completed|cancelled`）；SSE `todo.updated` 的 `properties` 或 `data` 含 `{sessionID, todos}`。

## 方案概述

- **hostd**：`opencode_serve.rs` 增加 `fetch_todos`（best-effort，解析 `Todo[]`）；`run_manager.rs` 扩展 `ServePumpState.last_todos` 去重，`map_serve_event` 处理 `todo.updated` 发 `run.todo`，`serve_catch_up` 在消息补拉后额外拉取 `/todo` 作为补偿刷新；新增归一化与单测。
- **server**：`runs` 增加 `session_todos TEXT`（best-effort ALTER）；`RunRow.session_todos: Option<Json<Value>>` additive；`run.started` 冲突重置为空；host 事件桥收到 `run.todo` 存 `data.todos` JSON；补 DB 单测。
- **web store/types**：`SessionTodo` 与 `RunRow.session_todos`；`utils.ts` 新增 `normalizeSessionTodos`、`todoStatusLabel`、`extractTodoSuggestions` 等纯函数及单测；store 派生 `selectedStructuredTodos`/`selectedTodoSuggestions`，WS 处理 `run.todo` 同步 `runs`/`selectedThreadDetail`，切换会话加载对应 localStorage 待办。
- **web UI**：`TodoPanel` 在结构化 todo 非 null 时渲染“OpenCode 计划”（完成计数、状态图标/文案、只读项，`data-testid="structured-todos"`），为空显示“OpenCode 暂无计划”；为 null 时才显示文本建议；localStorage 作为“本地补充”保留。`WorkbenchPanel`/`SessionsPage` 透传结构化数据。
- **测试**：hostd/server/unit 单测；fixture `?e2e_todo=1|empty|fallback` 分别注入 3 项结构化 todo、结构化空列表、缺失并含输出 TODO 建议；`structured-todo.spec.ts` 4 条覆盖结构化优先/WS 自动 refresh completed/缺失回落文本建议/结构化空列表不回落。

## 决策冻结（D1–D4）

- **D1** 唯一结构化来源为 legacy OpenCode `/session/:id/todo` 与 SSE `todo.updated`；`run.output` 文本解析不写入结构化状态。归一化 `[{content,status,priority}]`，content 截断 500、最多 100 项。
- **D2** hostd 发 additive `run.todo`（`data:{todos:[...]}`）并按 `last_todos` 去重；catch-up 补齐。server 落 `runs.session_todos` JSON；`RunRow.session_todos=null` 表示缺失，`[]` 表示结构化存在但空；新 run 重置 NULL。
- **D3** UI：`session_todos != null` 优先渲染结构化计划（只读、状态/进度自动刷新）；`== null` 才展示 `extractTodoSuggestions` 文本建议（去重最多 10 条）；localStorage 待办保留为“本地补充”。
- **D4** WS `run.todo` 实时更新 `#runsUpdateInPlace`（同步 `selectedThreadDetail.runs/current_run`）；刷新/切换从 `RunRow.session_todos` 恢复。

## 验证（reproducible）

- `cargo test -p relay-hostd`
- `cargo test -p relay-server`
- `cd web && bun run test:unit`
- `cd web && bun run build`
- `cd web && bunx playwright test tests/e2e/structured-todo.spec.ts --project=desktop --reporter=line`
- `cd web && bunx playwright test --reporter=line`
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render`
- `python3 .aiws/tools/requirements_contract.py validate`
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`
- `aiws validate .`

## 验收与回滚

- 验收：OpenCode 结构化 session 存在 todo 时待办面板优先显示真实计划；`todo.updated` 变为 completed 后 UI 自动刷新无需手动刷新；无结构化 todo 时回落文本建议；localStorage 仅作本地补充；hostd/server/unit/e2e/ui-gate/合同/change 校验全绿并留证；`RunRow.session_todos` additive 向后兼容。
- 回滚：回滚本 change 提交即可恢复旧 TodoPanel 行为；`runs.session_todos` 为 additive 列可保留；hostd 忽略 `run.todo` 即回退；合同/CHANGELOG 同步恢复。
