# Tasks: pwa-prompt-filter-v2

> Title: 事件视图prompt过滤v2：命中行中relay-run形态
>
> Created: 2026-09-20T03:32:52Z

## 0. Preflight

- [x] 0.1 阅读并遵守 `AI_PROJECT.md` / `AI_WORKSPACE.md` / `REQUIREMENTS.md`
- [x] 0.2 运行门禁校验（workspace 级 validate 有既有 skills 漂移缺失，与本 change 无关；change 级 validate 通过）
- [x] 0.3 真值文件未变，无需 sync 基线

## 1. 需求/问题合同（如适用）

- [x] 1.1 确认不需要改 REQUIREMENTS.md（PROB-001/WEB-061 条款已覆盖）
- [x] 1.2 确认不需要动 requirements-issues.csv / problem-issues.csv（PROB-001 行已存在）
- [x] 1.3 CHANGELOG 不需要

## 2. 实现

- [x] 2.1 `web/src/lib/stores/utils.ts`：isPromptLike 新增“行中 relay-run-uuid + 字形/时间”判定
- [x] 2.2 `web/src/lib/stores/clean-terminal.test.ts`：补真实 prompt 行被滤 + 纯引用行保留用例（v2 描述 4 用例）

## 3. 验证（必须可复现）

- [x] 3.1 `cd web && bun run test:unit`——5 文件 100 通过（含新增 4）
- [x] 3.2 `cd web && bun run build`——成功（2.57s，precache 5 entries）；证据见 evidence/verify.md（含 ground-truth probe 结论）

## 4. 交付与归档

- [x] 4.1 证据落盘到 `.aiws/changes/pwa-prompt-filter-v2/evidence/verify.md`
- [x] 4.2 交叉审计：spec-review.md + quality-review.md（均无 Blocker/Critical）
- [x] 4.3 归档：`aiws change archive pwa-prompt-filter-v2`（finish 前执行）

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

- 不改 hostd/server 口径；不改终端视图逻辑；不新增需求验收

## Scope

- `web/src/lib/stores/utils.ts`（isPromptLike v2 规则 +2 行）
- `web/src/lib/stores/clean-terminal.test.ts`（+4 用例）
- `.aiws/changes/pwa-prompt-filter-v2/`（proposal/tasks/design/review/evidence）

## Plan

- 2.1/2.2 已完成（subagent 实现，见上）；3.1/3.2 已完成（见 Verify）

## Verify

- `cd web && bun run test:unit` → 预期 5 文件 100 通过（含新增 4），实际全过
- `cd web && bun run build` → 预期成功，实际成功（2.57s，precache 5 entries）
- ground-truth probe 结论见 evidence/verify.md：真实 prompt 行判 true、纯引用行判 false

## Risks & Rollback

- 风险：含时间戳且引用 relay-run-uuid 的正常日志行可能被误滤；残余风险低（isImportantRunOutput 整帧保护）
- 回滚：`git revert` 本 change 提交并重跑 `cd web && bun run build`

## Evidence

- .aiws/changes/pwa-prompt-filter-v2/evidence/verify.md
- .aiws/changes/pwa-prompt-filter-v2/review/spec-review.md
- .aiws/changes/pwa-prompt-filter-v2/review/quality-review.md
