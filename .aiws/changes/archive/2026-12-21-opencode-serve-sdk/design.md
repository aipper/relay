# Design: opencode-serve-sdk

> Title: hostd 托管 opencode serve，SSE 结构化事件替代短进程/PTY
>
> Created: 2026-09-20

## Context

- 背景：PWA 吃 PTY 原始帧，starship 空闲 prompt / ANSI / TUI 重绘语义丢失，前端过滤（v1/v2）只能治标。
- 现状：hostd 有短进程 structured（`opencode run --format json`）与 TUI/PTY 两条路；opencode 官方 `serve` + SSE `/event` 可给出结构化事件。
- 约束：Rust（hostd），不引入新 HTTP/SSE crate（手写客户端，只加 tokio `io-util`）；不改 server/web；口令只走 env。

## Goals / Non-Goals

**Goals:**

- hostd 托管 `serve` 常驻进程（懒启动、`/global/health` 探活、崩溃重拉、随 run 启停）。
- SSE 映射到现有包络：text→`run.output`、tool→`tool.call`/`tool.result`、`permission.asked`→`run.permission_requested`。
- 删除短进程路径；stop/abort 错误可见（stderr 诊断）；并发语义显式注释（串行化）。

**Non-Goals:**

- 不动 server 落盘/spool/ack/coalescer；不动 web；不做 pi；自动回落 PTY 下次做。

## Decisions

- 手写最小 HTTP/SSE 客户端而非引入 crate：serve API 面小（health/session/prompt_async/permission/abort/event），减少依赖面。
- 发消息主路径 `POST /session/:id/prompt_async`（204）；审批主路径 `POST /permission/:id/reply`，legacy `POST /session/:id/permissions/:id` 仅 404 回退（实测 1.18.31 确认）。
- `ApproveForSession`→`once`；`question.*` 事件忽略（已知限制）。
- 并发 prompt 串行化（`opencode_call_lock`），不恢复旧 SIGINT 中断语义，锁点注释写明。

## Risks / Trade-offs

- serve 版本 API 漂移 → 启动探测 + 404 回退链；风险低。
- SSE 断线 → generation 重连 + 历史补拉；catch-up 持锁做网络 IO（最长 ~30s，已知 warning W3，deferred）。
- 中断/停止语义变化 → W2/W4 已修（stderr 诊断 + 显式注释），单测锁定。

## Migration / Rollback

- 无数据迁移。回滚：`RELAY_OPENCODE_MODE=tui` 切回 PTY；`git revert` 本 change 提交；hostd/server 混跑兼容。
