# Design: pwa-clean-terminal

> Title: pwa-clean-terminal
>
> Created: 2026-09-18T03:40:49Z

## Context

- PWA 会话视图直接渲染 PTY 原始 chunk（opencode TUI 全屏重绘 + 空闲 shell prompt 心跳），经 `sanitize→append→truncate` 即显示。约束：frontend-only，不动 `server/`/`hostd/`/落盘；验证以 `AI_WORKSPACE.md` 入口为准；服务不重启、会话不清理。

## Goals / Non-Goals

**Goals:**
- 终端视图：`\r\n`=换行、孤立`\r`=本行重绘；尾部连续重复 prompt 折叠；观感接近 opencode TUI
- 事件视图：默认隐藏非重要 `run.output`（WEB-061 structured-first）

**Non-Goals:**
- 不做完整 xterm 仿真；不做视觉重设计；不改传输/落盘/schema

## Decisions

- 复用现有 `sanitize + applyTerminalEdits + truncateTail` 管道而非引入 xterm：改动面最小，单测可锁定
- 新增 `appendTerminalChunk` 唯一入口统一 4 处调用点（flush/backfill/envToMessage），避免 sanitize 先吃 `\r` 导致语义丢失
- `reduce.ts` 用可选 `includeOutputInEvents`（缺省旧语义），调用方显式传 `false`——避免改所有历史调用
- prompt 折叠用启发式 `isPromptLike`（已知漏检风险，见 Concerns，样本驱动补规则）

## Risks / Trade-offs

- 过度过滤洗正常输出 → 单测锁定正常用例后合入
- 启发式 prompt 可能漏折叠极端自定义 prompt → 可接受，加样本补规则
- `\x1b7/8` 等残留与旧实现 parity，非回归

## Migration / Rollback

- 无数据/接口迁移
- 回滚：`git checkout change/pwa-clean-terminal -- web/`；整支放弃则回 main
