---
title: 'Plan: pwa-prompt-filter-v2'
created: '2026-09-21T06:36:36.756Z'
updated: '2026-09-21T06:36:36.756Z'
summary: >-
  - ChangeID: pwa-prompt-filter-v2 - ProblemID: PROB-001 - ContractRow: ProblemID=PROB-001 - PlanFile:
  .aiws/plan/2026-09-2011-40-00-pwa-prompt-filter-v2.md - EvidencePath: .aiws/changes/pwa-prompt-f...
tags:
  - seed:plan
---
# Plan: pwa-prompt-filter-v2

_Source: `.aiws/plan/2026-09-20_11-40-00-pwa-prompt-filter-v2.md`_

# Plan: pwa-prompt-filter-v2

## Bindings

- Change_ID: pwa-prompt-filter-v2
- Problem_ID: PROB-001
- Contract_Row: Problem_ID=PROB-001
- Plan_File: .aiws/plan/2026-09-20_11-40-00-pwa-prompt-filter-v2.md
- Evidence_Path: .aiws/changes/pwa-prompt-filter-v2/evidence/
- Change_Type: frontend-logic

## Goal

- PWA 事件视图不再显示 starship 空闲 prompt 行（含行中 `relay-run-<uuid>` 形态）

## Non-goals

- 不改 hostd/server 口径；不动终端视图；不改 REQUIREMENTS（PROB-001 条款已覆盖）

## Scope

- `web/src/lib/stores/utils.ts`（isPromptLike v2 规则）
- `web/src/lib/stores/clean-terminal.test.ts`（+4 用例）
- `.aiws/changes/pwa-prompt-filter-v2/`（proposal/tasks/design/review/evidence）

## Plan（4 步，均已执行完毕，命令与期望见 Verify）

- Step 1：读 `web/src/lib/stores/utils.ts`（isPromptLike/stripPromptOnlyLines）与事件链路
  `web/src/lib/stores/relay-store.svelte.ts`（line 415 live 路径经 appendTerminalChunk 去 ANSI），确认规则缺口在行首锚定
- Step 2：改 `web/src/lib/stores/utils.ts`（isPromptLike 新增 v2 中段规则），补
  `web/src/lib/stores/clean-terminal.test.ts`（+4 用例），跑 `cd web && bun run test:unit` 至 100 通过
- Step 3：跑 `cd web && bun run build`（期望成功）+ ground-truth probe（真实 prompt 行判 true、纯引用行判 false）
- Step 4：spec-review + quality-review 双审查落盘（均无 Blocker），证据入
  `.aiws/changes/pwa-prompt-filter-v2/evidence/verify.md`，跑 `aiws change validate pwa-prompt-filter-v2`（期望 ok）

## Verify（可复制命令 + 期望）

```bash
cd web && bun run test:unit
# 期望：5 文件 100 通过（含新增 4）

cd web && bun run build
# 期望：构建成功
```

## Risks & Rollback

- 风险：含时间戳且引用 relay-run-uuid 的正常日志行可能被误滤；残余风险低
 （isImportantRunOutput 整帧保护）。
- 回滚：`git revert` 本 change 提交并重跑 `cd web && bun run build`。

## Evidence

- .aiws/changes/pwa-prompt-filter-v2/evidence/verify.md
- .aiws/changes/pwa-prompt-filter-v2/review/spec-review.md
- .aiws/changes/pwa-prompt-filter-v2/review/quality-review.md

## 背景

v1（dc306d8）把 `relay-run-` 判定收紧为行首锚定，但真实 starship 空闲 prompt 行把
`relay-run-<uuid>` 放行中、字形也在行中 → isPromptLike 漏判，用户聊天框继续刷屏。
web/dist 已含 v1（构建产物确认），排除部署因素，缺口在规则本身。
