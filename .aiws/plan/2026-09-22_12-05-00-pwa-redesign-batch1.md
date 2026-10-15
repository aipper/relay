# Plan: pwa-redesign-batch1（第一批：会话+聊天+输入框）

## Bindings

- `Change_ID:` pwa-redesign-batch1
- `Req_ID:` WEB-077
- `Problem_ID:` none
- `Contract_Row:` WEB-077
- `Plan_File:` .aiws/plan/2026-09-22_12-05-00-pwa-redesign-batch1.md
- `Evidence_Path:` .aiws/changes/pwa-redesign-batch1/evidence/
- `Change_Type:` pure-ui

## Goal

Stitch 出 3 屏设计稿（会话列表/聊天区/输入框）+ design system；Svelte 手工还原，逻辑层零改动；测试全绿 + 真机验收。

## Non-goals

弹窗/启动页/设置页（第二批）；死文件删除（第二批）；Stitch 代码入库；`server/`/`hostd/`；逻辑层任何改动。

## Scope

- 改：`web/src/app.css`、`web/src/lib/components/SessionList.svelte`、`ChatFeed.svelte`、`BlocksRenderer.svelte`、`ChatInput.svelte`。
- 读：`web/src/lib/stores/relay-store.svelte.ts`、`web/src/lib/blocks/types.ts`。
- Stitch 侧：1 project + 1 design system + 3 screens。

## Plan（每步 ≤3 原子操作）

1. 建 Stitch `project`（`stitch_create_project`）→ 记下 `projectId`。
2. 建 design system（`stitch_create_design_system`：深绿暗色 + 浅色，圆角 sm–2xl，字体栈）→ `stitch_update_design_system` 生效。
3. 生成会话列表屏（`stitch_generate_screen_from_text`：分组列表 + 状态徽标 + 搜索工具条）。
4. 生成聊天区屏（气泡三层底色 + 工具卡 + thinking 懒加载位）与输入框屏（textarea + `/`命令 + `#`提示 + 发送守卫位）。
5. 写 `web/src/app.css` token（CSS 变量深浅两套 + `auto` 跟系统首屏注入脚本）。
6. 按稿重写 `SessionList.svelte`（仅模板+样式，store 字段原样）。
7. 按稿重写 `ChatFeed.svelte` + `BlocksRenderer.svelte` + `ChatInput.svelte`（仅模板+样式，回调签名不变）。
8. 跑验证：`cd web && bun run test:unit`、`cd web && bun run build`、Playwright desktop；落盘 evidence。

## Submodules

无 `.gitmodules`，不适用。

## Verify

- `cd web && bun run test:unit` → `Tests 105 passed`。
- `cd web && bun run build` → `✓ built`。
- Playwright desktop 全量 → 零失败。
- `git diff --stat HEAD -- web/src/lib/stores web/src/lib/blocks` → 空（逻辑层零改动）。
- 用户手机装机走查 → 肉眼验收通过。

期望结果：以上五项全部通过（单测 105 passed、构建成功、Playwright desktop 37 passed、逻辑层零 diff、真机走查通过），即视为验证通过。

## Risks & Rollback

- 引用 intake `Error States`：Stitch 偏离则 Stitch 内回退；Svelte 翻车则 `git checkout` 单文件恢复。
- 回滚：`git checkout main -- web/src`（逻辑层未动，测试即门禁）。

## Evidence

- 本文件；`.aiws/changes/pwa-redesign-batch1/proposal.md`；tasks；evidence/（Stitch 导出 + verify 报告）。
- intake：`.aiws/plan/2026-09-22_11-35-00-pwa-stitch-redesign.intake.md`。

[workflow-state:plan:in_progress]
