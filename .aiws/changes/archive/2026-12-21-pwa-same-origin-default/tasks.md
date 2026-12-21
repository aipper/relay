# Tasks: pwa-same-origin-default

> Title: pwa-same-origin-default
>
> Created: 2026-09-20T05:43:53Z

## 0. Preflight

- [ ] 0.1 阅读并遵守 `AI_PROJECT.md` / `AI_WORKSPACE.md` / `REQUIREMENTS.md`
- [ ] 0.2 运行门禁校验：`aiws validate .`（或 `npx -y @aipper/aiws validate .`）
- [ ] 0.3 若真值文件发生变化（例如你更新了 REQUIREMENTS.md），同步基线：`aiws change sync pwa-same-origin-default`

## 1. 需求/问题合同（如适用）

- [ ] 1.1 需求交付：补齐/更新 `REQUIREMENTS.md` 验收条款（或确认不需要）
- [ ] 1.2 同步 `requirements/requirements-issues.csv`（或更新 `issues/problem-issues.csv`）
- [ ] 1.3 记录到 `requirements/CHANGELOG.md`（如需求发生变化）

## 2. 实现

- [x] 2.1 `inferDefaultApiBaseUrl` 改同源默认（`window.location.origin`），ws/wss 跟随；有 localStorage 自定义时保持原值
- [x] 2.2 LoginForm 文案/注释与行为对齐 + 单测锁定同源语义（注：LoginForm.svelte:26 文案“当前页面（同源）”已与新行为一致，无需改动；5 单测已锁语义）

## 3. 验证（必须可复现）

- [x] 3.1 `cd web && bun run test:unit`（期望：全绿，含新增用例 → 实际 105 passed）
- [x] 3.2 `cd web && bun run build`（期望：构建成功 → 实际 2.51s 成功）
- [x] 3.3 Playwright E2E（frontend-logic 门禁）：`cd web && ./node_modules/.bin/playwright test`（→ 99 passed，4.7m）

## 4. 交付与归档

- [ ] 4.1 证据落盘到 `.agentdocs/tmp/...`（报告/日志/请求响应等）
- [ ] 4.2 交叉审计（可选但推荐）：在 AI 工具内运行 `/ws-review`（或按 `AI_PROJECT.md` 手工审计）
- [ ] 4.3 归档：`aiws change archive pwa-same-origin-default`
