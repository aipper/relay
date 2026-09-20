# Spec/Gate Review — pwa-same-origin-default

- Change_ID: `pwa-same-origin-default`
- Branch: `change/pwa-same-origin-default`
- Req_ID: WEB-065 (`web.login.same_origin_default`)
- Problem_ID: PROB-001（排查关联，非阻塞）
- Reviewer track: spec/gate only（不含代码质量，见并行 quality track）
- Reviewed: 2026-09-20（引用既有证据，未重跑构建/测试）
- Verdict: **CONDITIONAL PASS** — 无 Critical，可进入 finish gate；Warning 项需在 finish 前确认（尤其 W3 状态翻转）

## 真值约束（已读）

- `AI_PROJECT.md`（优先级最高）：§3 产物与证据落盘；§3.1 变更归因二选一（需求交付 Req_ID / 问题修复 Problem_ID，阻塞关系需双向 Notes 引用）；§5.1 Verification Tier（frontend-logic 需 Playwright + 后端）。
- `REQUIREMENTS.md`：web 构建/测试入口（`cd web && bun run build`，vitest 单测）；无 WEB-065 行内条款（proposal 声明不需要改 REQUIREMENTS.md，成立——验收落在 csv 合同行）。
- `AI_WORKSPACE.md`：`playwright_test_cmd` / `start_cmd` / `health_check` 已配置；`environment: test`。

## 绑定一致性（proposal ↔ tasks ↔ csv ↔ evidence）

- Change_ID `pwa-same-origin-default` 在 proposal/tasks/`.ws-change.json`/分支名四处一致。[Info/SPEC] OK。
- Req_ID WEB-065：proposal §变更归因 = tasks §1.2（隐含）= csv 新增行 `WEB-065,web.login.same_origin_default,UPDATE,...` = evidence/verify.md 标题。一致。[Info/SPEC] OK。
- Problem_ID PROB-001：proposal 声明“排查关联”，csv WEB-065 Notes 写“关联 PROB-001 排查（.aiws/issues/problem-issues.csv）”。单向引用；PROB-001 行 Notes 仍只引 WEB-061，未回引 WEB-065。[Info/SPEC] 可接受——proposal 自述为排查关联而非“问题阻塞需求交付”，不触发 AI_PROJECT §3.1 双向引用强制条款；若 gate 要求严格对称，可在 PROB-001 Notes 补一句回引（可选）。

## 变更范围审计（git diff --stat HEAD）

- 跟踪文件变更仅 3 个：`web/src/lib/stores/utils.ts`（-5/+2，同源默认）、`web/src/lib/stores/utils.test.ts`（+40，5 个同源用例）、`.aiws/requirements/requirements-issues.csv`（+1 行 WEB-065）。无 server/hostd/cli/docs 改动，无越界目录。[Info/GATE] OK。
- 未跟踪新增：`.aiws/changes/pwa-same-origin-default/`（本 change 工件，预期内）、`.aiws/journal/2026-09-20.jsonl`、`.omo/run-continuation/ses_*.json`。[Info/GATE] finish/commit 时注意不要把 journal 与 .omo 噪音文件带入提交；仅提交 3 个跟踪文件 + change 工件。

## 归因有效性

- WEB-065 行语义（“PWA fetch 地址默认与访问地址同源…ws/wss 跟随同源”）与 diff 行为（`return window.location.origin`，`toWsBase` 不变跟随）一致；验收列“`cd web && bun run test:unit` 全绿 + `bun run build`”与 proposal 验证计划一致。[Info/SPEC] 归因有效。
- 消费者链确认：`relay-store.svelte.ts` 以 `inferDefaultApiBaseUrl()` 初始化 `defaultApiBaseUrl/apiBaseUrl`，并从 `localStorage relay.baseUrl/relay.useCustomServer` 恢复已自定义值——“已自定义用户不受影响”有代码落点。[Info/SPEC] OK。

## 验证可复现性（引用既有证据，未重跑）

- 证据路径存在：`.aiws/changes/pwa-same-origin-default/evidence/verify.md`。[Info/GATE] OK。
- 引证结果：`cd web && bun run test:unit` → 5 files / 105 passed（含 5 个新增同源用例：:28080 任意端口、:8787 同源、https+wss 推导、http→ws 推导、localStorage 不触碰）；`cd web && bun run build` → 成功（2.51s，PWA precache 5 entries）。命令均为 REQUIREMENTS/AI_WORKSPACE 标准入口，可复现。[Info/GATE] OK。

## Findings

- [Warning/SPEC] W1 — proposal §方案概述/§影响范围写“更新 LoginForm 相关文案/注释”，tasks 2.2 写“LoginForm 文案/注释与行为对齐”，但 verify.md 结论为“LoginForm 已是‘当前页面（同源）’，与新行为一致，无需改动”，且 diff 无 LoginForm 文件。计划 vs 实际存在文字不一致。实质无害（LoginForm.svelte 第 26 行确为“当前页面（同源）”，行为与文案一致即目标达成），但建议 finish 前将 tasks 2.2 勾选并备注“已确认一致、无需改动”，消除计划-实际漂移。
- [Warning/GATE] W2 — WEB-065 行状态仍为 `READY,TODO`（Spec/Impl 状态机末列 TODO）。proposal 写“状态 TODO→DONE 随交付更新”。finish gate 前必须把该行翻到 DONE（或按合同状态机执行），否则门禁校验可能判未交付。
- [Warning/GATE] W3 — Verification Tier 缺口：按 AI_PROJECT §5.1 字面，本改动触及 API 调用默认地址，偏向 `frontend-logic`（要求 Playwright + 后端验证），但验证计划与证据仅含 `test:unit` + `build`。鉴于改动为纯函数默认值（无交互流程、无 UI 跳转、无后端依赖），unit 锁定 + build 通过可作为 gate 豁免理由，但需在 finish 记录中显式声明豁免依据；若 gate 从严，则需补跑 `playwright_test_cmd`（AI_WORKSPACE 已配置）。
- [Warning/SPEC] W4 — 合同路径漂移：AI_PROJECT §1 优先级列写 `requirements/requirements-issues.csv`，实际文件与本次改动均为 `.aiws/requirements/requirements-issues.csv`。本次 change 内自洽（proposal/csv/evidence 均用 `.aiws/` 路径），不阻断；但真值文件路径名与仓库实际不一致，建议后续由真值维护人对齐（不在本 change 范围内改）。
- [Info/SPEC] I1 — SSR 回退 `http://127.0.0.1:8787` 保留（`typeof window === "undefined" || !window.location?.origin`），与旧 guard 风格延续；反向代理场景风险已在 proposal §风险声明（用户可手动改），回滚路径（`git revert` + 手动填 :8787）可执行。
- [Info/GATE] I2 — 无 secrets、无 API 变更（csv 行 `no api change` 与实际一致）、事件类型稳定 API 未触及。

## Gate 结论

- SPEC 归因：通过（WEB-065 有效，PROB-001 排查关联成立且无需双向引用）。
- 范围门禁：通过（3 文件，无越界；注意 untracked 噪音勿入提交）。
- 证据门禁：通过（verify.md 存在，105 passed + build 成功可引证）。
- 放行条件：finish 前处理 W2（WEB-065→DONE）；W1/W3 在 finish 记录中书面确认即可。
