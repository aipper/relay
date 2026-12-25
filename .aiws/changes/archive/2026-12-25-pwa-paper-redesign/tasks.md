# Tasks: pwa-paper-redesign

- [x] t01-plan — 复核当前 UI 基线并冻结 D1–D5 与九字段 Frontend plan
- [x] t02-tokens — 自托管 Geist + `app.css` 明暗 tokens + 全局基础控件
- [x] t03-shell — PageShell/登录/概览/侧栏/设置/启动页视觉重构
- [x] t04-detail — 详情/聊天流/输入框/工作台/审批/上下文/待办组件精修
- [x] t05-mobile — 390 H5 字号、底栏、composer 与抽屉触控精修
- [x] t06-verify — unit/build/聚焦+全量 Playwright/ui-gate/明暗截图
- [x] t07-review — evidence/spec/quality/合同/CHANGELOG/change 校验
- [x] t08-landing — 提交、刷新版本号并交付截图

## Verification expectation

- `cd web && bun run test:unit`
- `cd web && bun run build`
- `cd web && bunx playwright test tests/e2e/refresh-layout.spec.ts tests/e2e/workbench.spec.ts tests/e2e/refresh-overview.spec.ts tests/e2e/refresh-contrast.spec.ts tests/e2e/refresh-mobile.spec.ts --project=desktop --reporter=line`
- `cd web && bunx playwright test --reporter=line`
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render`
- `python3 .aiws/tools/requirements_contract.py validate`
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`
- `aiws validate .`
