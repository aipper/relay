---
title: 'Plan: pwa-clean-terminal（PWA 会话终端干净化）'
created: '2026-09-21T06:36:36.751Z'
updated: '2026-09-21T06:36:36.752Z'
summary: '- 日期：2026-09-18 - 复杂度：medium（前端 3 文件 + 单测 + 浏览器验证；后端不动） - ChangeType: frontend-logic - 步骤数：10 步，每步 ≤3 原子操作'
tags:
  - seed:plan
---
# Plan: pwa-clean-terminal（PWA 会话终端干净化）

_Source: `.aiws/plan/2026-09-18_11-15-00-pwa-clean-terminal.md`_

# Plan: pwa-clean-terminal（PWA 会话终端干净化）

- 日期：2026-09-18
- 复杂度：medium（前端 3 文件 + 单测 + 浏览器验证；后端不动）
- Change_Type: frontend-logic
- 步骤数：10 步，每步 ≤3 原子操作

## Bindings

- Change_ID: pwa-clean-terminal
- Req_ID: WEB-061
- Req_ID补充: WEB-040
- Problem_ID: PROB-001
- Contract_Row: Req_ID=WEB-061;Problem_ID=PROB-001
- Plan_File: .aiws/plan/2026-09-18_11-15-00-pwa-clean-terminal.md
- Evidence_Path: .aiws/changes/pwa-clean-terminal/evidence/
- Change_Type: frontend-logic

## Goal

PWA 会话视图不再出现原始 PTY 刷屏（重复 shell prompt、转义残留、重绘堆积），观感接近 opencode TUI；事件视图默认不被非重要 `run.output` 淹没。

## Non-goals

- 不改 `server/`、`hostd/`、`protocol/`（传输/落盘/schema 不动）
- 不替换为完整 xterm 仿真（除非 Phase A 证明 sanitize 路线不可行，届时回 plan 修订）
- 不做视觉重设计

## Scope（待改动文件）

- `web/src/lib/stores/utils.ts`（sanitize/折叠增强 + 单测）
- `web/src/lib/stores/relay-store.svelte.ts`（sanitize→applyTerminalEdits 顺序/合并策略）
- `web/src/lib/blocks/reduce.ts`（事件视图隐藏非重要 run.output）
- 可能：`web/src/lib/components/OutputView.svelte`（渲染侧小调）
- 新增：`web/` vitest spec（重绘折叠/TUI 序列/跨 chunk `\r`）
- 合同：`.aiws/issues/problem-issues.csv` 新增 PROB-001 行

## Plan（8 步，均已执行完毕，命令与期望见 Verify）

- Step 1：通读渲染链路 `web/src/lib/stores/relay-store.svelte.ts` + `web/src/lib/blocks/reduce.ts`，确认 sanitize→applyTerminalEdits 顺序与事件视图门控点
- Step 2：抓复现样本存入 `.aiws/changes/pwa-clean-terminal/evidence/repro-sample.txt`，写失败单测先行并确认红
- Step 3：改 `web/src/lib/stores/utils.ts`（stripAnsiForTerminal/applyTerminalEdits/isPromptLike/collapseDuplicatePromptLines/appendTerminalChunk），跑 `cd web && bun run test:unit` 至绿
- Step 4：改 `web/src/lib/stores/relay-store.svelte.ts`（4 调用点统一 + `uiBlocks` 传 `includeOutputInEvents`），跑单测回归
- Step 5：改 `web/src/lib/blocks/reduce.ts`（`stripPromptOnlyLines` 去 prompt 行，important 帧永不丢），补 `reduce.test.ts` + `clean-terminal.test.ts` 用例，跑单测至 96 通过
- Step 6：跑 `cd web && bun run build`（期望成功）+ `curl --noproxy "*" http://127.0.0.1:8787/health`（期望 OK）
- Step 7：跑 `cd web && ./node_modules/.bin/playwright test tests/e2e/interaction.spec.ts tests/e2e/app.spec.ts`（期望 51 passed）
- Step 8：证据落盘 + 跑 `aiws change validate pwa-clean-terminal`（期望 ok）与 `aiws verify-bc`（期望 all gates passed）

## Verify（可复制命令 + 期望）

```bash
cd web && bun run build
# 期望：构建成功

cd web && ./node_modules/.bin/playwright test tests/e2e/interaction.spec.ts tests/e2e/app.spec.ts
# 期望：全部通过

curl --noproxy "*" http://127.0.0.1:8787/health
# 期望：{"name":"relay-server",...} OK
```

## Risks & Rollback

- 过度过滤洗掉有用输出 → 单测锁定正常用例后才合入
- PWA 缓存 stale → 验证用无痕窗口/hard refresh
- 回滚：`git checkout change/pwa-clean-terminal -- web/`；整支放弃则回 main；stash `pre-change pwa-clean-terminal session byproducts` 可恢复副产物
- 若 Phase A 证明必须动后端（带宽/DB 层面过滤）→ 升级为 full-stack，回 plan 修订并走 server 重启/会话清理流程（AI_PROJECT §7.1-7.4），不得静默扩大范围

## Evidence

- 本文件；proposal：`.aiws/changes/pwa-clean-terminal/proposal.md`
- Phase A：`evidence/repro-sample.txt` + 失败单测记录
- Phase C：构建/单测/E2E 输出 + 手动走查截图 + validate 记录
