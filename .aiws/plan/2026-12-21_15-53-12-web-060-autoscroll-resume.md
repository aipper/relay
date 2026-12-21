# Plan: web-060-autoscroll-resume

- Change: web-060-autoscroll-resume
- Req: WEB-060
- Goal: relay-backlog / web-060-autoscroll-resume
- Created: 2026-12-21T07:53:12Z
- Scope: 恢复终端输出页自动滚动与暂停后 10s 自动恢复；不改协议、server、hostd、依赖与 ChatFeed 既有滚动逻辑

## Goal

交付 WEB-060：输出页默认自动滚动；暂停或向上滚动后，从最后一次手动滚动/暂停起 10 秒无动作自动恢复到底部，恢复不弹 toast；暂停提示固定于输出区域右上角并可点击恢复。

## Scope

- write surface: `.aiws/plan/2026-12-21_15-53-12-web-060-autoscroll-resume.md`、`.aiws/changes/web-060-autoscroll-resume/`、`.aiws/core/changes/web-060-autoscroll-resume/`、`.aiws/core/goals/`、`.aiws/requirements/requirements-issues.csv`、`.aiws/requirements/CHANGELOG.md`、`web/src/lib/stores/relay-store.svelte.ts`、`web/src/lib/components/OutputView.svelte`、`web/src/lib/components/SessionDetail.svelte`、`web/src/lib/components/WorkbenchPanel.svelte`、`web/src/lib/pages/SessionsPage.svelte`、`web/tests/e2e/fixtures/app.ts`、`web/tests/e2e/workbench.spec.ts`。
- read-only inputs: `REQUIREMENTS.md` L342-L347、`web/src/lib/stores/utils.ts`（`tailLines`/`computeOutputMatches`/`renderOutputHtml`）、历史 `ccb8927^:web/src/App.svelte` 的旧自动滚动实现。
- explicit non-goals: 不改 ChatFeed 的 `autoScroll` 逻辑；不改协议/API/server/hostd；不引入依赖；不改输出搜索交互语义与消息流布局。

## Reuse

- existence: 需求不可删减（WEB-060 是需求合同 3 条真实 TODO 之一）。
- repository: 复用 `tailLines`、`computeOutputMatches`、`renderOutputHtml`（`web/src/lib/stores/utils.ts`）与历史 `App.svelte` 的 `outputAutoResumeTimer` 10s 语义。
- repository: 复用现有 `OutputView.svelte` 的暂停/继续/跳到最新/已暂停控件与 store `outputAutoScroll`/`outputIsAtBottom` 状态。
- AIWS: 已检查 `.aiws/tools` 与 skills，无自动滚动专用工具；Not applicable。
- stdlib: `setTimeout` / `clearTimeout` 足够；Not applicable: 无更合适标准库替代。
- dependency: 不新增依赖。

## Decisions

- D1：把 10s 计时器与暂停/恢复状态机放在 `RelayStore`，UI 只上报 `atBottom`；避免组件销毁/切换会话后遗留计时器，`selectThread`/`disconnect`/`#resetWsState` 统一清理。
- D2：恢复旧的 `outputDisplayText`/`outputHtml`/`outputSearchMatches` 响应式派生，否则输出页拿不到 `outputByRun` 文本，自动滚动没有可观察对象；沿用既有 `tailLines` + 搜索高亮函数。
- D3：`OutputView` 在 `outputAutoScroll` 为真时随输出增长/恢复自动滚底；用户向上滚动触发暂停并从该次滚动重新计时；已暂停 badge 移出滚动容器，固定在输出区域右上角。
- D4：自动恢复仅设置 `outputAutoScroll = true`，不调用 `setToast`；显式暂停按钮同样按 10s 空闲自动恢复。

## Acceptance

- AC1：`relay.toggleOutputAutoScroll()` 暂停后，10,000ms 内 `outputAutoScroll` 保持 false，到达 10,000ms 自动变 true，`toastText` 不变。
- AC2：暂停后 `handleOutputScroll(false)` 重置计时，原 10s 到达后仍暂停，距最后一次滚动 10s 后恢复。
- AC3：Playwright `1440：输出暂停后 10s 无操作自动恢复，手动滚动重置计时且不提示` 通过，恢复后滚动差值 ≤8px，无 `.toast`。
- AC4：`cd web && bun run test:unit` 通过；`bun run build` 成功；聚焦 Playwright（workbench/refresh-transcript/refresh-layout/refresh-mobile/refresh-contrast）与全量 Playwright 通过。
- AC5：`python3 .aiws/tools/requirements_contract.py validate` 与 `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` 通过；`aiws validate .` 通过。

## Verification order

1. unit：`cd web && bun run test:unit`
2. build：`cd web && bun run build`
3. e2e：先聚焦 `workbench.spec.ts`，再运行 focused specs 与全量 Playwright
4. ui-gate：`node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render`（记录既有 W8 SPA 壳 h1=0）
5. contract/change check；任何红项先修复再归档。

## Rollback

`git revert` 本 change 实现提交即可恢复自动滚动/恢复逻辑；无 schema 或协议迁移。

## Frontend plan

light plan（仅终端输出区域状态/交互修复，无新 section、无新路由、无新组件家族）。

4. **Tokens**：沿用 app.css 现有双主题颜色、间距与圆角 tokens；不新增颜色/字号。暂停 badge 沿用 warning 35% border / 14% surface（现有样式）。
5. **States**：自动滚动态（默认，按钮「暂停」）；暂停态（按钮「继续」、输出区域右上角「已暂停」可点击、向上滚动后显示「跳到最新」）；空闲 10s 恢复态（回到自动滚动态，无 toast）；不变式：恢复后 `scrollHeight - scrollTop - clientHeight ≤ 8px`；暂停 badge 不影响横向溢出（1440/768/390 无水平滚动）。
7. **Accessibility**：保留按钮 `type="button"` 与现有键盘/焦点语义；暂停/恢复状态以按钮文字和 badge 文本表达；对比度沿用现有 warning token。
9. **Non-goals and freeze**：不改 ChatFeed、不改详情/工作台三栏骨架与移动断点、不引入新依赖；由用户确认按 `relay-backlog` goal 顺序推进。

## Evidence

- 证据目录：`.aiws/changes/web-060-autoscroll-resume/evidence/`
- 截图：`evidence/shots/output-paused-{1440,768,390}.png`、`output-resumed-{1440,768,390}.png`
