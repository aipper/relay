# Change Proposal: opencode-real-smoke-fixes

> Title: OpenCode 真机 smoke 暴露的 SSE/上下文修复
>
> Created: 2026-12-21T01:25:03Z

## Bindings

- `Change_ID:` opencode-real-smoke-fixes
- `Req_ID:` none
- `Problem_ID:` PROB-002
- `Contract_Row:` PROB-002, SRV-005, WEB-083
- `Plan_File:` .aiws/plan/2026-12-21_09-25-03-opencode-real-smoke-fixes.md
- `Evidence_Path:` .aiws/changes/opencode-real-smoke-fixes/evidence/
- `Change_Type:` backend-fix

## 目标与非目标

**目标：**
- 修复真实 OpenCode `serve` 联调中暴露的 3 个阻断/错误行为：SSE 多帧丢失与 chunked 未解码、assistant 创建阶段误发 `estimate 0`、`/runs/:id/messages` 漏投 `run.context`/`run.compaction`。
- 用真实 OpenCode + 模型完成两轮真机 smoke，验证 `run.context.estimate` 正常递增且投影到 run/thread messages API。

**非目标：**
- 不新增 pi runtime，不改变 context/compaction 协议字段与状态机语义。
- 不升级 hostd 适配到 OpenCode v2 API；本次真机 smoke 使用 hostd 既有的 legacy OpenCode `1.18.31` API。

## 变更归因（强制二选一）

- 需求交付：无（回归验证 SRV-005 / WEB-083 的已归档 context-events 交付）
- 问题修复：`Problem_ID` = PROB-002（关联 SRV-005 / WEB-083 真机回归发现）

## 现状与问题

- 真实 OpenCode `serve` 返回 `Transfer-Encoding: chunked` 的 SSE，且一次 TCP read 会包含多条 SSE 帧；`SseConn::next_event` 每次只返回第一条并丢弃同批其余帧，导致 `message.updated`/`session.idle` 丢失、run 卡死且没有 `run.context` 终值。
- OpenCode 在 assistant 消息创建时先发 `message.updated`（tokens 全 0、无 `time.completed`/`finish`），hostd 误将其当时终态发出 `estimate used_tokens=0`，随后才发真实 usage。
- `server/src/db.rs::list_message_events`（`GET /runs/:id/messages`）的 visible kinds 未包含 `run.context_cleared`/`run.context`/`run.compaction`，Thread 消息接口有但 run 消息接口没有。

## 方案概述（What changes）

- `hostd/src/opencode_serve.rs`：`SseConn` 支持 `Transfer-Encoding: chunked` 增量解码；一次读出多条完整 SSE frame 时全部解析入队，逐条返回；新增 chunked 与批处理单测。
- `hostd/src/run_manager.rs`：`process_assistant_context_info` 跳过未完成且 `used_tokens == 0` 的 in-progress assistant 消息；补单测。
- `server/src/db.rs`：`list_message_events` visible kinds 增加 `run.context_cleared`、`run.context`、`run.compaction`。
- 同步更新 `docs/hostd-local-api.md` 与 `docs/protocol.md` 对 SSE/estimate 时机与 `/runs/:id/messages` visible kinds 的说明。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `hostd/src/opencode_serve.rs`、`hostd/src/run_manager.rs`
  - `server/src/db.rs`
  - `docs/hostd-local-api.md`、`docs/protocol.md`
- 可能影响的外部接口/使用方：
  - OpenCode serve 实时事件读取更可靠；不改变协议字段。
  - `/runs/:id/messages` 新增返回现有 context/compaction 系统消息，与 Thread messages 对齐。

## 风险与回滚

- 风险：
  - 手写 chunked 解码器对超长/畸形 chunk 的处理；已限制缓冲上限并覆盖 partial chunk 单测。
- 回滚方案（必须可执行）：
  - `git revert` 本 change 提交即可回到逐帧旧实现；无数据迁移。

## 验证计划（必须可复现）

> 从 `AI_WORKSPACE.md` 选择验证入口。

- 命令：
  - `cargo fmt --all -- --check`
  - `cargo test --workspace`
  - 隔离起最新 debug server/hostd + legacy OpenCode 1.18.31，模型 `aipper/qwen3.6` 两轮 prompt
- 期望结果：
  - 工作区 172 tests 全绿；真机 smoke 输出完整、`run.context` 为 `unknown(new_run)` → `estimate 13085` → `estimate 13152`、无 0 值 estimate、`/runs/:id/messages` 含 `run.context`。

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：不需要（SRV-005/WEB-083 已验收，本次为真机回归修复）
- `requirements/CHANGELOG.md`：不需要
- `requirements/requirements-issues.csv`：不需要（Notes 在 PROB-002 关联 SRV-005）
- `issues/problem-issues.csv`：需要（新增 PROB-002 并置 DONE）
- 证据落盘（`.agentdocs/tmp/...`）：`.aiws/changes/opencode-real-smoke-fixes/evidence/verify-2026-12-21.md`
