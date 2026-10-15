# Design: pwa-redesign-batch1

> Title: pwa-redesign-batch1
>
> Created: 2026-09-22T04:00:02Z

## Context

- pure-ui 换皮：Stitch 出 3 屏设计稿（会话列表/聊天区/输入框），Svelte 手工还原；逻辑层（`web/src/lib/stores/*`、`web/src/lib/blocks/*`）只读不改；不碰 `server/`、`hostd/`。约束见 proposal 非目标。

## Goals / Non-Goals

**Goals:**
- 深浅双 token（`app.css` CSS 变量 + `auto` 跟系统，首屏注入在 `web/index.html`）；4 组件表现层重写（`SessionList`/`ChatFeed`/`BlocksRenderer`/`ChatInput`，另含 `SessionDetail`/`PageShell` 连带适配，见 proposal Scope 补录）。

**Non-Goals:**
- 弹窗/启动页/设置页（第二批）；死文件删除（第二批）；Stitch 生成代码入库；任何 store/协议/回调签名改动。

## Decisions

- Stitch 只出设计（1 project + design system 深浅两套 + 3 screens），不入库生成代码，由 Svelte 手工还原，避免逻辑污染。
- `sl-*` 类名前缀隔离新样式；`.sl-dot[data-kind]` 按 `statusLabel` 词表（`running/warning/error/done/stale`）映射颜色（2026-10-15 已修复错配）。

## Risks / Trade-offs

- Stitch 偏离 → Stitch 内回退版本，不污染 git；Svelte 翻车 → `git checkout` 单文件恢复。
- e2e 选择器适配 3 个 spec（语义保留，`app.spec.ts` 两处断言略弱化，见 quality-review，已接受）。

## Migration / Rollback

- 无数据/接口迁移。回滚：`git checkout main -- web/src` 或整 change 废弃（逻辑层未动，测试即门禁）。
