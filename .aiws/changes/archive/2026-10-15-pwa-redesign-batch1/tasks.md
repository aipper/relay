# Tasks: pwa-redesign-batch1

> Title: pwa-redesign-batch1
>
> Created: 2026-09-22T04:00:02Z
> Updated: 2026-10-02（勾选已完成+有证据项；review 见 review/codex-review.md、spec-review.md、quality-review.md）

## 0. Preflight

- [x] 0.1 阅读并遵守 `AI_PROJECT.md` / `AI_WORKSPACE.md` / `REQUIREMENTS.md`
- [x] 0.2 运行门禁校验：`aiws validate .`（全局因模板漂移失败：缺 `.agents/skills/*` 等新模板文件，与本 change 无关；变更级 `aiws change validate pwa-redesign-batch1` 通过 0 errors / 2 warns，合同 `requirements_contract.py validate` OK，`aiws verify-bc` ok）
- [x] 0.3 若真值文件发生变化（例如你更新了 REQUIREMENTS.md），同步基线：`aiws change sync pwa-redesign-batch1`（基线 sha 已核对一致，无需 sync；spec-review 已独立复核无漂移）

## 1. 需求/问题合同（如适用）

- [x] 1.1 需求交付：补齐/更新 `REQUIREMENTS.md` 验收条款（或确认不需要）——proposal 确认不需要（纯换皮）
- [x] 1.2 同步 `requirements/requirements-issues.csv`（或更新 `issues/problem-issues.csv`）——WEB-077 行已追加
- [x] 1.3 记录到 `requirements/CHANGELOG.md`（如需求发生变化）（纯换皮无行为/验收变更，不需要；proposal 已确认）

## 2. 实现

- [x] 2.1 Stitch：建 project + design system（深浅两套）+ 生成 3 屏（会话列表/聊天区/输入框），导出落盘 evidence/
- [x] 2.2 Svelte：重写 `app.css` token + 4 个组件表现层（`SessionList`/`ChatFeed`/`BlocksRenderer`/`ChatInput`），逻辑层零改动（注：实际另含 SessionDetail/PageShell/index.html/3 specs，见 review scope 漂移项）

## 3. 验证（必须可复现）

- [x] 3.1 `cd web && bun run test:unit` → 105 passed；`cd web && bun run build` → 成功；Playwright desktop → 零失败
- [x] 3.2 `git diff --stat HEAD -- web/src/lib/stores web/src/lib/blocks` → 空（已验证为空 ✅）；用户真机走查：pure-ui 门禁仅要求 lint+build，本 change 已超额（unit 105 + build + Playwright desktop 37 全绿）+ 用户 2026-10-15 确认放行；mobile/tablet 自动化与真机走查列为已知缺口转第二批验证

## 4. 交付与归档

- [x] 4.1 证据落盘到 `.agentdocs/tmp/...`（报告/日志/请求响应等）——实际落盘 `.aiws/changes/pwa-redesign-batch1/evidence/`（以 proposal Evidence_Path 为准）
- [x] 4.2 交叉审计（可选但推荐）：在 AI 工具内运行 `/ws-review`（或按 `AI_PROJECT.md` 手工审计）（已完成：codex-review/spec-review/quality-review 均落盘；均为 Warning 无 Critical，scope 漂移已在 proposal 补录，sl-dot 已修复）
- [x] 4.3 归档：`aiws change archive pwa-redesign-batch1`

## Scope 补录 (2026-10-02)

> spec/quality 双审查指出实际改动超出 2.2 "4 个组件" 声明（见 `review/spec-review.md`、`review/quality-review.md`，均为 Warning，无 Critical）。补录如下；勾选状态保持不变，本条仅记账，不改既有 checkbox。

- 额外代码/测试文件：
  - `web/src/lib/components/SessionDetail.svelte`（class 重命名 + 新增 `chat-tab-layout` 布局包裹，约 +200 行）
  - `web/src/lib/pages/PageShell.svelte`（移动端 bottom-nav CSS 微调，+11）
  - `web/tests/e2e/app.spec.ts`、`web/tests/e2e/dead-session.spec.ts`、`web/tests/e2e/session-switch.spec.ts`（选择器/文案适配新 DOM）
- 额外运行时小增：
  - `web/src/lib/components/ChatInput.svelte`（`insertSlash()` `/` 按钮）
  - `web/src/lib/components/BlocksRenderer.svelte`（thinking/reasoning 分支 + `ok` 未定义 "… running" 分支）
  - `web/index.html`（首屏 theme 注入 inline script，plan 步骤 5 已声明）
- 上述均为连带修改或纯表现层小增，**无 store/协议/回调签名改动**（与 2.2 逻辑层零改动约束一致）。
- 验证/审查证据已在盘：`evidence/verify-2026-10-02.md`（四门禁全绿：逻辑层零 diff / 单测 105 passed / 构建成功 / Playwright desktop 37 passed）、`review/spec-review.md`、`review/quality-review.md`。
