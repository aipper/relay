# Tasks: web-074-structured-todo

- [x] t01-design — 复核 WEB-074 范围与 legacy OpenCode `/session/:id/todo` + `todo.updated` 契约，冻结 D1–D4 与 light Frontend plan
- [x] t02-implementation — 实现 hostd 结构化 todo 采集/run.todo、server 持久化与 RunRow additive、前端优先展示/自动刷新/文本回落
- [x] t03-verify — hostd/server/unit/build/聚焦+全量 Playwright/ui-gate 与 1440/768/390 明暗截图证据
- [x] t04-review — spec/quality review、WEB-074 合同与 CHANGELOG 更新、`ws_change_check.py --strict`
- [x] t05-landing — commit、ff 合并、push、归档、goal candidate completed

## Verification expectation

- `cargo test -p relay-hostd`
- `cargo test -p relay-server`
- `cd web && bun run test:unit`
- `cd web && bun run build`
- `cd web && bunx playwright test tests/e2e/structured-todo.spec.ts --project=desktop --reporter=line`
- `cd web && bunx playwright test --reporter=line`
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render`
- `python3 .aiws/tools/requirements_contract.py validate`
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`
- `aiws validate .`
