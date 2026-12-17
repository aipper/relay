---
title: Intake — opencode 走 serve + SDK 结构化（frozen）
created: '2026-09-21T06:36:36.761Z'
updated: '2026-09-21T06:36:36.761Z'
summary: '- ChangeID: - ReqID: HST-023（后补合同行） / Problem_ID: PROB-001（PWA 空闲 prompt 刷屏根因级修复） - Ready for ws-plan: yes'
tags:
  - seed:plan
---
# Intake — opencode 走 serve + SDK 结构化（frozen）

_Source: `.aiws/plan/2026-09-20_14-40-23-opencode-serve-sdk.intake.md`_

# Intake — opencode 走 serve + SDK 结构化（frozen）

- Change_ID: `opencode-serve-sdk`
- Req_ID: HST-023（后补合同行） / Problem_ID: PROB-001（PWA 空闲 prompt 刷屏根因级修复）
- Ready for ws-plan: yes

## Deep Interview（摘要）

- Why：PWA 吃 PTY 原始帧导致 starship 空闲 prompt/ANSI/重绘语义丢失；结构化事件可让整层解析消失。
- 非目标：不动 server/web；不动 pi；自动回落 Nice 下次做。
- 假设：host 机有 opencode 二进制；serve 默认 127.0.0.1:4096 可用；口令只走 env。
- 风险：serve 崩溃/重连、事件形状漂移、并发语义变化、中断语义变化。

## Frozen Decisions

- D1：serve 由 hostd 托管（hostd 拉起/探活/重拉，随 run 启停）。
- D2：替代掉逐 prompt 短进程路径（不保留双跑）。
- D3：serve 不可用自动回落 PTY = Nice，本次不做（TUI fallback 仅 `RELAY_OPENCODE_MODE=tui` 手动开）。
- RQ1 澄清：serve 是无头 API；opencode TUI 本是其客户端（可 attach）；relay PTY 保留作 fallback。
- Codebase Known：模式选择是 host 全局 env 唯一开关（默认 Structured，仅 `tui`/`pty` 走 TUI；CLI/PWA 不传 mode；opencode 无自动回落）；实测 dev hostd env 含 `RELAY_OPENCODE_MODE=tui` 即当时走 PTY 的原因。

## Error States / Rollback（摘要）

- serve 起不来/崩溃 → run.error + 按模式开关回退指引；不污染 spool。
- 回滚：`RELAY_OPENCODE_MODE=tui` 切回 PTY；serve 相关代码整体 revert 不影响旧短进程删除点之外的逻辑。
