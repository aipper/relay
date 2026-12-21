# Handoff Evidence: web-060-autoscroll-resume

> 本文件为本 change 的完成证据（缺失=未完成）。计划：`.aiws/plan/2026-12-21_15-53-12-web-060-autoscroll-resume.md`。

## Status

DONE（实现 + 验证全过；goal `relay-backlog` candidate `web-060-autoscroll-resume`）

## Completed

- [x] `web/src/lib/stores/relay-store.svelte.ts`：恢复 `outputDisplayText`/`outputLines`/`outputSearchMatches`/`outputHtml` 派生；10s 自动恢复计时器与 `handleOutputScroll(atBottom)`/`toggleOutputAutoScroll`/`resumeOutputAutoScroll`/`jumpToLatest` 状态机；会话切换/断开/重置清理计时器。
- [x] `web/src/lib/components/OutputView.svelte`：自动滚底、滚动位置上报、搜索当前命中滚动；`.output-feed-wrap` + 固定右上角 `paused-badge`；局部 `const el` 规避 Svelte 5 legacy `mutate` 循环。
- [x] `web/src/lib/pages/SessionsPage.svelte`、`web/src/lib/components/SessionDetail.svelte`、`web/src/lib/components/WorkbenchPanel.svelte`：`onOutputScroll(atBottom)` 透传。
- [x] `web/tests/e2e/fixtures/app.ts`：`?e2e_output=long` 240 行输出；`web/tests/e2e/workbench.spec.ts`：10s 自动恢复/手动滚动重置计时/无 toast 用例。
- [x] 需求合同与 CHANGELOG：WEB-060 TODO→DONE；plan/proposal/tasks/evidence/review。

## Files Changed

| 文件 | 变更 |
|---|---|
| `web/src/lib/stores/relay-store.svelte.ts` | 输出派生恢复 + 10s 计时器/滚动状态机 + 生命周期清理 |
| `web/src/lib/components/OutputView.svelte` | 自动滚底、滚动上报、搜索定位、暂停 badge 固定右上角 |
| `web/src/lib/pages/SessionsPage.svelte` | `onOutputScroll(atBottom)` 透传 |
| `web/src/lib/components/SessionDetail.svelte` | prop 签名与透传 |
| `web/src/lib/components/WorkbenchPanel.svelte` | prop 签名与透传 |
| `web/tests/e2e/fixtures/app.ts` | `?e2e_output=long` 输出种子 |
| `web/tests/e2e/workbench.spec.ts` | 新增 10s 自动恢复 e2e（第 1 条），保留既有 5 条 |
| `.aiws/requirements/requirements-issues.csv` | WEB-060 Impl_Status DONE（仅 1 行变化，保持 CRLF） |
| `.aiws/requirements/CHANGELOG.md` | WEB-060 完成条目 |
| `.aiws/plan/2026-12-21_15-53-12-web-060-autoscroll-resume.md` | 计划 + light Frontend plan |
| `.aiws/changes/web-060-autoscroll-resume/` | proposal/tasks/evidence/review/handoff/shots/.ws-change.json |

未改动：`server/`、`hostd/`、`protocol/`、`docs/`、ChatFeed、依赖清单、其他运行会话。

## Verification

- `cd web && bun run test:unit` → **9 files / 146 passed**
- `cd web && bun run build` → 成功
- 聚焦 Playwright workbench → **6 passed (32.2s)**
- 聚焦回归 workbench/refresh-transcript/refresh-layout/refresh-mobile/refresh-contrast → **16 passed (59.8s)**
- 全量 Playwright → **217 passed, 80 skipped, 0 failed (10.3m)**
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render` → 26 pass / 1 fail（既有 W8 SPA 壳 h1=0）；P1/P2/P3 PASS
- `python3 .aiws/tools/requirements_contract.py validate` → OK
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → exit 0
- `git -c core.whitespace=cr-at-eol diff --check` → 通过

## Artifacts

- `evidence/verify-2026-12-21.md` — 验证报告
- `evidence/shots/output-{paused,resumed}-{1440,768,390}.png` — 6 张截图
- `review/spec-review.md`、`review/quality-review.md` — 评审记录
- 本文件 `handoff-evidence.md` — 完成证据

## Concerns

1. `outputByRun` 在 mock `run.subscribe` 重放时可能累积重复输出，默认 400 行 tail 会从第 82 行开始显示；这是既有测试 mock 重放行为，不影响 10s 自动恢复语义，e2e 已按实际 tail 断言 240 行与贴底差值。
2. `ui-gate` 的 `W8 h1=0` 为 Vite SPA 壳既有已知项，需由 Playwright 渲染态门禁代偿（既有记录一致）。
3. 自动恢复只在 store 内 `setTimeout(10_000)`；切换会话/断开连接已清理，未引入后台 daemon 或持久化计时。
