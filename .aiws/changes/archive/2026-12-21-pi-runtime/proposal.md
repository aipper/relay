# Change Proposal: pi-runtime

> Title: Add Pi RPC runtime integration
>
> Created: 2026-12-21T01:57:08Z

## Bindings

- `Change_ID:` pi-runtime
- `Req_ID:` SRV-006
- `Problem_ID:` none
- `Contract_Row:` SRV-006
- `Plan_File:` .aiws/plan/2026-12-21_09-57-08-pi-runtime.md
- `Evidence_Path:` .aiws/changes/pi-runtime/evidence/
- `Change_Type:` backend-feature

## 目标与非目标

**目标：**
- 参考现有 OpenCode 集成，把 Pi Coding Agent（`pi --mode rpc` JSONL）接入为 `tool:"pi"` run runtime，并保持现有 Run/Context/Compaction 协议兼容。
- 支持启动、流式输出、工具事件、上下文 estimate、压缩事件、abort/stop、Provider Session 扫描与恢复、模型发现与默认模型切换，以及 CLI/PWA 入口。

**非目标：**
- 不修改 `run.context`/`run.compaction` 协议 schema，不新增数据库表。
- 不替换或改动 OpenCode 路径；不把 Pi 的 HTTP/SSE 化或 PTY 化。
- 不在 hostd 端实现 Pi extension UI 交互协议（交互对话框 MVP 自动 cancel 防挂起）。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = SRV-006
- 问题修复：`Problem_ID` = none

## 现状与问题

- 当前 build 仅支持 `opencode`；CLI/hostd 模型列表/Provider Session 恢复和 Web 启动流程均围绕 opencode 硬编码。
- 本机 Pi 1.10.0 提供 `pi --mode rpc`（stdin/stdout JSONL）：`get_state`、`prompt`、`abort`、`message_update`/`message_end`、`tool_execution_start|end`、`compaction_start|end`、`agent_settled` 等，可直接映射现有 `run.*` 事件而不改协议。

## 方案概述（What changes）

- 新增 `hostd/src/pi_rpc.rs`：Pi 子进程 JSONL RPC 传输（请求 id 路由、事件队列、退出码）、模型/usage/文本/错误解析、settings 默认模型读写（备份+校验）与单测。
- `hostd/src/run_manager.rs`：新增 `StartRunOptions.tool=="pi"` 分支；启动 `pi --mode rpc --session-dir <relay_state>/pi-sessions`，支持 `--model`、新建 `--session-id` 或恢复 `--session <transcript_file>`；映射 Pi 事件到 `run.output`/`tool.call`/`tool.result`/`run.context`/`run.compaction`/`run.exited`；`signal:"int"` 发 `abort` 保活，其余信号终止；resume 校验 session locator 与 cwd；`provider_session` 使用 `provider:"pi"` + `transcript_file`；恢复时从 transcript 最后一个 assistant usage catch-up context。
- `hostd/src/provider_sessions.rs`：`provider=="pi"` 扫描 `<relay_state_dir>/pi-sessions/*.jsonl` 元数据（header id/cwd、session_info.name、mtime），不返回正文。
- `hostd/src/main.rs` / `local_api.rs`：tools/capabilities 增加 `pi`；`rpc.host.info` 返回 Pi models/default_model；`rpc.host.set_default_model` 支持可选 `tool:"pi"`；provider session resume 用 descriptor.provider 决定 tool/cmd（修正原先硬编码 opencode）。
- `cli/src/index.ts`：`requireSupportedTool` 允许 `opencode|pi`；新增 `relay pi` 命令与 usage。
- `web/`：`startTool` 允许 pi；模型选择/默认模型切换按当前 tool 查询；启动 run 时传 model；Provider Session 导入对 pi 生效；`run.output` 对 pi 走结构化渲染（与 opencode 一致）。
- 同步 `docs/protocol.md`、`docs/hostd-local-api.md`、`README.md`、`REQUIREMENTS.md`、requirements CSV/CHANGELOG。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `hostd/src/pi_rpc.rs`、`hostd/src/run_manager.rs`、`hostd/src/provider_sessions.rs`、`hostd/src/main.rs`、`hostd/src/local_api.rs`、`hostd/Cargo.toml`
  - `cli/src/index.ts`
  - `web/src/lib/stores/relay-store.svelte.ts`、`web/src/lib/blocks/reduce.ts`、`web/src/lib/pages/LaunchPage.svelte`、`web/src/lib/pages/SessionsPage.svelte`、`web/src/lib/components/StartRun.svelte`
  - `docs/protocol.md`、`docs/hostd-local-api.md`、`README.md`、`REQUIREMENTS.md`、`.aiws/requirements/**`
  - `.aiws/plan/**`、`.aiws/core/changes/pi-runtime/**`、`.aiws/changes/pi-runtime/**`
- 可能影响的外部接口/使用方：
  - `rpc.run.start`/`capabilities`/`host.info` 新增 additive `pi` tool；`rpc.provider_sessions.*` 支持 `pi`；`rpc.host.set_default_model` 支持可选 `tool`。
  - 现有 opencode 启动/恢复/模型切换与事件路径保持不变。

## 风险与回滚

- 风险：
  - Pi AST/事件字段随版本漂移（当前按 1.10.0 RPC 验证）；解析按缺省容错，模型/usage 缺失时不伪造数值。
  - Pi extension 交互对话框不会映射到 Relay 审批（MVP 自动 cancel 并输出 stderr 提示），可能限制依赖交互确认的 extension。
  - `sessionFile` 在首次 prompt 前可能尚未落盘，hostd 在已知 session root 内词法归一化路径以保证启动时 `provider_session` 可用。
  - 默认模型切换重写 `settings.json` 需保留字段；已做备份与写后校验，失败恢复备份。
- 回滚方案（必须可执行）：
  - `git revert` 本 change 提交即可移除 Pi runtime、CLI/PWA 入口与文档更新；无数据库迁移，现有 opencode 数据不受影响。

## 验证计划（必须可复现）

> 从 `AI_WORKSPACE.md` 选择验证入口。

- 命令：
  - `cargo fmt --all -- --check`
  - `cargo test --workspace`
  - `cd web && bun run test:unit && bun run build`
  - 隔离启动 `relay-server` + `relay-hostd`，使用真实 `pi 1.10.0`（`PI_CODING_AGENT_DIR=/home/ab/.pi/agent`、`RELAY_STATE_DIR=/tmp/relay-pi-smoke/state`）
  - 经 `ws-start-run --tool pi` 启动、两轮输入、`ws-stop term`、HTTP `/threads/:id/input` 自动恢复、受工具调用 prompt、`stop int` abort 后继续输入；调用本地 `/provider_sessions/list` 与 `rpc.host.info`
- 期望结果：
  - 单测与 web build 全绿。
  - 真机 smoke 输出 `RELAY_PI_SMOKE_OK`/`RELAY_PI_SECOND`/`RELAY_PI_RESUMED`/`PI_TOOL_OK`/`PI_AFTER_ABORT`；`run.context` estimate 递增（8264→8315，resume catch-up 8315→8353，工具 8463，abort 后 8511），0 值 estimate 为 0；`tool.call`/`tool.result`、`run.exited(143)`、Pi provider session 候选与模型列表均可见。

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：需要（当前运行时范围与 SRV-006 条款）
- `requirements/CHANGELOG.md`：需要（2026-12-21 SRV-006）
- `requirements/requirements-issues.csv`：需要（新增 SRV-006）
- `issues/problem-issues.csv`：不需要
- 证据落盘（`.agentdocs/tmp/...`）：`.aiws/changes/pi-runtime/evidence/verify-2026-12-21.md`
