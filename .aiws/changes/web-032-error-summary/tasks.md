# Tasks: web-032-error-summary

- [ ] t01-design — 复核 WEB-032 范围与数据来源（RunRow.last_stderr / 输出派生 / 最小 server 增量），写 light Frontend plan 与决策 D1–D3
- [ ] t02-implementation — 实现错误判定统一、错误摘要数据填充与 SessionDetail 摘要 UI
- [ ] t03-verify — 单测、构建、聚焦/全量 Playwright 与 1440/768/390 + 明暗截图证据
- [ ] t04-review — spec/quality review、需求合同与 CHANGELOG 更新、`ws_change_check.py --strict`
- [ ] t05-landing — commit、ff 合并、push、续跑、归档、goal candidate completed

## Verification expectation

- `cd web && bun run test:unit`
- `cd web && bun run build`
- `cd web && bunx playwright test tests/e2e/<target>.spec.ts --project=desktop --reporter=line`
- `cd web && bunx playwright test --reporter=line`
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render`
- `python3 .aiws/tools/requirements_contract.py validate`
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`
- `aiws validate .`
