# Tasks: web-074-structured-todo

- [ ] t01-design — 调研 OpenCode structured todo 的真实来源与字段（hostd/opencode event/API），冻结 D1–D3 与 plan
- [ ] t02-implementation — 实现结构化 todo 数据链路（按需 hostd/server additive）与前端优先展示/自动刷新/文本回落
- [ ] t03-verify — 单测、构建、聚焦/全量 Playwright、ui-gate 与 1440/768/390 截图证据
- [ ] t04-review — spec/quality review、WEB-074 合同与 CHANGELOG 更新、`ws_change_check.py --strict`
- [ ] t05-landing — commit、ff 合并、push、归档、goal candidate completed

## Verification expectation

- `cd web && bun run test:unit`
- `cd web && bun run build`
- `cd web && bunx playwright test tests/e2e/<target>.spec.ts --project=desktop --reporter=line`
- `cd web && bunx playwright test --reporter=line`
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render`
- `python3 .aiws/tools/requirements_contract.py validate`
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`
- `aiws validate .`
