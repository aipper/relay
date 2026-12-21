# Design: pi-runtime

> Title: Add Pi RPC runtime integration
>
> Created: 2026-12-21T01:57:08Z

## Context

- Relay 的 `Run` 事件流已经支持结构化工具（当前 OpenCode serve）映射到 `run.output`/`tool.call`/`tool.result`/`run.context`/`run.compaction`。
- Pi 1.10.0 提供 `pi --mode rpc`：stdin/stdout 按 LF 分隔 JSONL；命令带客户端 `id`，响应 `{"type":"response","id",...}`，会话事件通常无 `id`；事件流包括 `message_update`（delta-only）、`message_end`、`tool_execution_start|end`、`compaction_start|end`、`agent_settled`。

## Goals / Non-Goals

**Goals:**
- 以最小可维护面接入 Pi 作为第二个 run tool，复用既有协议与 server/web 事件投影。
- 支持会话恢复（`provider_session` transcript_file）、模型发现/默认模型切换、abort 保活与 term/kill 退出。
- 不改动 OpenCode 路径语义。

**Non-Goals:**
- 不实现 Pi extension UI 交互/审批桥接（MVP 自动 cancel）。
- 不引入 HTTP/SSE 代理层，不新增协议事件类型。

## Decisions

- **子进程模型**：每个 Pi run 一个长驻 `pi --mode rpc` 子进程；session 目录固定在 `<relay_state_dir>/pi-sessions`，新建用 `--session-id <run_id>`，恢复用 `--session <validated transcript_file>`，可选 `--model provider/model`。
- **启动握手**：spawn 后同步发 `get_state`（超时 `RELAY_PI_START_TIMEOUT_MS`，默认 15s）获取 sessionFile/sessionId/model/contextWindow，再发 `run.started`/`run.ready`；`resolve_pi_session_file` 允许 Pi 报告但尚未落盘的 sessionFile（要求父目录在 session root 内），保证 `provider_session` 在启动时即可持久化。
- **RPC 传输**：`PiRpcHandle` 持有 stdin writer 队列 + pending `oneshot` map（请求 id `relay-N` 原子递增）；stdout reader 将匹配 response 回填 pending，其余事件入 unbounded channel 由 pump 消费；stderr 仅 debug 日志（不污染 run.output）。
- **事件映射**：
  - `message_update.assistantMessageEvent.text_delta` -> `run.output(stdout)`；`message_end` 若本 assistant 消息未曾流式输出则用 `extract_text_blocks` 兜底一次，避免重复。
  - assistant `message_end.usage` -> `used_tokens = input + cacheRead + cacheWrite`，`window_tokens` 取当前 Pi model `contextWindow`；跳过 0 值及 `stopReason=="aborted"`；model 变化走 `note_model_change` + `emit_context_raw`。
  - `tool_execution_start` -> `tool.call`（actor `pi`, request_id=toolCallId, args 经 redactor）；`tool_execution_end` -> `tool.result`（ok=!isError，result/error 经 redactor）。
  - `compaction_start`/`compaction_end` 复用 `handle_compaction_started/ended`（end 时将 `result.tokensBefore/estimatedTokensAfter` 展平到 tokens_before/tokens_after）；`agent_settled` 调用 `settle_open_compaction`。
  - `extension_ui_request` 仅对 select/confirm/input/editor 回复 `{"type":"extension_ui_response","id":...,"cancelled":true}` 并输出一次 stderr 提示。
- **生命周期**：`send_input` 将 prompt 作为 `{"type":"prompt","message":...}` 发送；`stop int` 发 `{"type":"abort"}` 保活等待可继续输入；`term/kill` 发信号并等待 pump 收口，超时兜底 finalize 并 emit `run.exited`。
- **Provider Session**：descriptor `provider:"pi"`, `locator_kind:"transcript_file"`, `locator` 为 canonical（或词法归一化）jsonl 路径，`cwd` 为 run cwd；恢复时校验路径在 session root 内、descriptor cwd 与 transcript header cwd 均在 project root 内。扫描 `provider_sessions.rs` 仅读 header/元数据/`session_info.name`（上限 5000 行/文件，title ≤200）。
- **模型**：`pi_model_choices` 读 `~/.pi/agent/settings.json`（`PI_CODING_AGENT_DIR` 覆盖）默认模型 + `pi --list-models` 输出（按 provider/model 去重排序，确保默认模型在列表首位）；`set_pi_default_model` 备份 `settings.json.bak-<timestamp>`，写 `defaultProvider`/`defaultModel` 后回读校验，失败恢复。
- **Web/CLI**：CLI 允许 `opencode|pi` 并新增 `relay pi`；Web `startTool` 支持 pi（模型列表按当前 tool 取状态、传 `model`），Provider Session 导入对 pi 开放，`run.output` 对 pi 与 opencode 一样参与消息渲染；默认模型切换通过 `rpc.host.set_default_model` 带 `tool` 区分。

## Risks / Trade-offs

- Pi 尚未落盘 sessionFile 时 descriptor 指向预期路径；恢复时 hostd 会做存在性/包含性校验，因此错误路径会硬失败而非静默新建。
- 不桥接 extension UI 交互是 MVP 的已知限制；后续可映射到 `run.permission_requested`。
- 默认模型写入 `settings.json` 会重排缩进（保留所有字段 + 备份）；并发写为 last-write-wins，与 opencode 默认模型策略一致。
- `pi --list-models` 是阻塞子进程调用，仅 host info/doctor 和默认模型切换触发，不在 run 事件路径上。

## Migration / Rollback

- 无 DB/协议 schema 迁移；新增 `pi` tool/provider 为 additive。
- 回滚：revert 本 change 提交；已生成的 `<relay_state_dir>/pi-sessions` transcript 可保留或手动清理，不影响 opencode。
