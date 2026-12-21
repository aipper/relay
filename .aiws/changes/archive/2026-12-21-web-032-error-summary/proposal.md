# Change Proposal: web-032-error-summary

> Title: 详情页错误摘要 exit_code + stderr（WEB-032）
>
> Created: 2026-12-21T08:00:00Z

## Bindings

- `Change_ID:` web-032-error-summary
- `Req_ID:` WEB-032
- `Problem_ID:` none
- `Contract_Row:` WEB-032
- `Plan_File:` .aiws/plan/2026-12-21_16-21-19-web-032-error-summary.md
- `Evidence_Path:` .aiws/changes/web-032-error-summary/evidence/
- `Change_Type:` frontend-behavior-fix
- `Goal:` relay-backlog / web-032-error-summary

## 目标与非目标

**目标：**
- 落实需求合同 WEB-032（`web.session.detail.error_summary`，来源 `REQUIREMENTS.md:L270-L271` / `.aiws/requirements/requirements-issues.csv`）：会话错误态在详情页显示错误摘要（`exit_code` + 最后 `stderr` 片段，`stderr` 截断 200 字符），错误色与列表一致。
- 错误判定统一为 `exit_code != 0` 或出现 `tool.result ok=false`，列表与详情共用 `statusLabel` / `isRunError` 语义。
- server 侧最小 additive 持久化：`runs.last_stderr`、`runs.has_tool_error`，并通过 `RunRow` 返回，保证刷新后摘要仍可用。

**非目标：**
- 不改 `hostd/` 与 `protocol/` 事件协议；不新增 HTTP endpoint；不重构 ChatFeed/审批/工作台；不改旧输出页自动滚动；不引入新依赖。

## 需求依据与现状

- 需求合同：WEB-032（`requirements-issues.csv` 第 9 行，Data_Model `RunRow(exit_code,last_stderr)`，约束 `stderr 截断 200；错误色与列表一致`）；`AI_WORKSPACE.md` / `REQUIREMENTS.md` L270-L271、L314。
- 原 `RunRow` 只有 `exit_code`；`statusLabel` 仅在 `status === "exited" && exit_code != 0` 判错误，遗漏 `tool.result ok=false`；`SessionDetail` 无错误摘要 UI；server 仅存 `exit_code`，历史刷新无法恢复 stderr 尾部。
- 合同 `API_Impact` 原写 `no api change`，本实现只在既有 `RunRow` 上追加向后兼容的可选字段（无新 endpoint、无协议变更），已同步更新合同行说明。

## 方案概述

- **server**：`runs` 表新增 `last_stderr TEXT`、`has_tool_error INTEGER NOT NULL DEFAULT 0`（含 best-effort `ALTER TABLE` 迁移）；`record_run_started` 重置字段；`finish_run` 保留退出码；host 桥收到 `run.output(stream=stderr)` 调用 `append_run_stderr(..., 200)` 保留尾部 200 字符，收到 `tool.result ok=false` 调用 `mark_run_tool_error`；`RunRow` 增加字段并在所有 SELECT 中投影。
- **前端 store/types**：`RunRow.last_stderr/has_tool_error`；`utils.ts` 新增 `isRunError`、`runErrorSummary`、`truncateCharsTail` 与 `RUN_ERROR_STDERR_MAX_CHARS=200`；`statusLabel` 在 host_offline 之后优先统一判错误（覆盖 stale/等待/running/exited）；`relay-store` 派生 `selectedErrorSummary`，WS 实时处理 `run.output(stderr)`、`tool.result ok=false`、`run.exited` 并同步 `selectedThreadDetail`。
- **前端 UI**：`SessionDetail` 在 `context-bar` 下渲染 `role="alert"` 的 `.error-summary`（标题 + exit_code/工具调用失败/截断提示 + 等宽 stderr `<pre>`，空 stderr 兜底“无 stderr 输出”），复用 `--danger` 令牌与列表错误色；SessionsPage 透传 `errorSummary`。
- **测试**：`server/src/db.rs` 单测覆盖尾部 200 字符与 tool error 标记；`web/src/lib/stores/utils.test.ts` 覆盖 helper/statusLabel；`error-summary.spec.ts` + fixture `?e2e_error=1` 覆盖历史错误摘要、实时 WS 更新、正常会话不显示。

## 决策冻结（D1–D5）

- **D1** 服务端持久化 `last_stderr`（200 字符尾部），`RunRow` additive 暴露；不改 hostd/协议、不新增 endpoint。
- **D2** `has_tool_error` 由任何 `tool.result ok=false` 置位且保持；错误判定 `exit_code !== 0 || has_tool_error`，列表与详情一致。
- **D3** 摘要取 `last_stderr` 去尾部空白后最后 200 个 Unicode code point，超出标记“仅显示最后 200 字符”；空 stderr 显示“无 stderr 输出”。
- **D4** UI 放 `context-bar` 后，`role="alert"` + `data-testid="error-summary"`，`--danger` token，pre-wrap 不横向溢出，适配 1440/768/390 与明暗主题。
- **D5** WS 实时与 thread detail 刷新双路径；`#runsUpdateInPlace` 同步更新 `selectedThreadDetail.runs/current_run`，避免详情页读取旧 run 状态。

## 验证（reproducible）

- `cd web && bun run test:unit`
- `cd web && bun run build`
- `cargo test -p relay-server`
- `cd web && bunx playwright test tests/e2e/error-summary.spec.ts --project=desktop --reporter=line`
- `cd web && bunx playwright test --reporter=line`
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render`
- `python3 .aiws/tools/requirements_contract.py validate`
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`
- `aiws validate .`

## 验收与回滚

- 验收：错误 run（exit_code 非零或 tool.result ok=false）详情页显示 `exit_code` + 最后 200 字符 stderr + 工具失败标识，错误色与列表一致；正常会话不显示；历史刷新与实时 WS 均成立；全量门禁通过并留证。
- 回滚：单 change 分支提交；回滚前端 UI/helper 与 server 事件落库/字段投影即可；DB 新增列为 additive 可保留，合同/CHANGELOG 同步恢复。
