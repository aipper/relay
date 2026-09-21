# Change Proposal: opencode-serve-sdk

> Title: hostd 托管 opencode serve，SSE 结构化事件替代短进程/PTY
>
> Created: 2026-09-20

## Bindings

- Change_ID: opencode-serve-sdk
- Req_ID: HST-023
- Problem_ID: PROB-001
- Contract_Row: HST-023, PROB-001
- Plan_File: .aiws/plan/2026-09-20_14-51-18-opencode-serve-sdk.md
- Evidence_Path: .aiws/changes/opencode-serve-sdk/evidence/
- Change_Type: backend-api

## 目标与非目标

**目标：**
- hostd 拉起并托管 `opencode serve` 常驻进程，订阅 `/event` SSE，把 message/tool/permission/session 事件映射到现有 `run.output/tool.call/tool.result/permission_requested` 事件形状
- 删除短进程 `opencode run --format json` 路径；PWA 主视图不再见到 ANSI/prompt 刷屏
- 归因：`Req_ID` = HST-023，`Problem_ID` = PROB-001（根因级修复）

**非目标：**
- 不动 server 落盘/spool/ack/5ms coalescer；不动 web 事件视图渲染逻辑
- 不做 pi 集成；不改 `RELAY_OPENCODE_MODE=tui` 的 PTY fallback 路径（保留）
- 不引入新持久化模型；`opencode_session_id` 沿用现有元数据字段

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = HST-023
- 问题修复：`Problem_ID` = PROB-001

> 备注：PROB-001 阻塞 structured-first（WEB-061）；HST-023 Notes 已关联 PROB-001。

## 现状与问题

- opencode 会话默认走短进程 structured（逐 prompt 起 `run --format json` 子进程）或 TUI/PTY（`RELAY_OPENCODE_MODE=tui`，dev hostd 现状）；PTY 路把 starship 空闲 prompt + TUI 重绘帧以 `run.output` 灌进 PWA，v1/v2 前端过滤只能治标
- opencode 官方有 `serve` + TS SDK + SSE `/event`（`message.part.delta`、`permission.asked` 等），TUI 本就是其客户端；relay 尚未使用

## 方案概述（What changes）

- hostd 新增 serve 生命周期管理：`opencode serve --port <auto> --hostname 127.0.0.1` 拉起、探活（`/global/health`）、崩溃重拉、随 run 启停
- 新增 SSE 订阅：`GET /event` → 事件映射到现有 envelope（text→`run.output` stdout；tool part→`tool.call/tool.result`；`permission.asked`→`run.permission_requested`；`session.status`→状态事件）
- 发消息走 `POST /session/:id/prompt_async`（204）；审批走 `POST /permission/:id/reply`（legacy `POST /session/:id/permissions/:id` 仅 404 回退）；abort 走 `POST /session/:id/abort`
- 删除短进程路径（`opencode_submit_prompt` JSONL spawn/parse、TempOpencodeConfigHome、silent-watchdog 中与短进程相关的部分）；`RELAY_OPENCODE_MODE=tui/pty` 仍走 PTY
- server 认证：`OPENCODE_SERVER_PASSWORD` 经 env 注入，不入 git

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `hostd/src/run_manager.rs`（serve 生命周期 + 模式路由）
  - `hostd/src/` 新增 `opencode_serve.rs`（进程管理 + SSE 订阅 + 事件映射）
  - `hostd/Cargo.toml`（若需 sse-client/eventsource crate）
  - `docs/`（`RELAY_OPENCODE_MODE=serve` 说明）
- 可能影响的外部接口/使用方：
  - 无 protocol breaking：事件形状复用现有 envelope；旧 PTY/短进程消费方不受影响

## 风险与回滚

- 风险：
  - serve 二进制版本差异导致 API 漂移 → 启动时 `/global/health` + 版本探测，失败则回落短进程并打事件告警
  - SSE 断线丢事件 → 复用 spool seq + `GET /session/:id/message` 历史补拉
  - server password 泄露 → 仅 env/内存，不写盘不打日志
- 回滚方案（必须可执行）：
  - `RELAY_OPENCODE_MODE` 切回 `structured`（短进程）或 `tui`；`git revert` 本 change 提交；hostd/server 混跑兼容（未知字段忽略）

## 验证计划（必须可复现）

- 命令（验证入口见 `AI_WORKSPACE.md`；Rust workspace 用 cargo）：
  - `cargo test -p relay-hostd`
  - `cargo build -p relay-server -p relay-hostd`
  - 真机走查：serve 模式起 opencode 会话，PWA 事件视图结构化渲染、无 ANSI 刷屏；kill serve 进程观察自动重拉
- 期望结果：
  - hostd 单测全过；构建成功；PWA 无刷屏；serve 崩溃后 1 个探活周期内重拉，会话可续

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：需要；HST-023 验收条款待补（随 ws-req-change 落盘，或本 change 内以 additive 条款补）
- `requirements/CHANGELOG.md`：需要；记 HST-023 一行
- `requirements/requirements-issues.csv`：已加 HST-023（READY/TODO）
- `issues/problem-issues.csv`：不需要（PROB-001 已存在，HST-023 Notes 反向关联）
- 证据落盘（`.agentdocs/tmp/...`）：`evidence/` 下 serve 走查记录 + verify-bc 报告
