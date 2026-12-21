# Change Proposal: web-060-autoscroll-resume

> Title: 输出暂停后 10s 自动恢复（WEB-060）
>
> Created: 2026-12-21T07:45:18Z

## Bindings

- `Change_ID:` web-060-autoscroll-resume
- `Req_ID:` WEB-060
- `Problem_ID:` none
- `Contract_Row:` WEB-060
- `Plan_File:` .aiws/plan/2026-12-21_15-53-12-web-060-autoscroll-resume.md
- `Evidence_Path:` .aiws/changes/web-060-autoscroll-resume/evidence/
- `Change_Type:` frontend-behavior-fix
- `Goal:` relay-backlog / web-060-autoscroll-resume

## 目标与非目标

**目标：**
- 输出页默认自动滚动；暂停后从最后一次手动滚动/暂停起 10 秒无动作自动恢复到底部，即使暂停由「暂停」按钮触发。
- 自动恢复不弹 toast；暂停提示固定在输出区域右上角并可点击恢复；「跳到最新」恢复自动滚动。

**非目标：**
- 不改 ChatFeed 的对话流滚动逻辑；不改协议/API/server/hostd；不引入依赖；不改输出搜索交互与缓冲策略。

## 需求依据

`REQUIREMENTS.md` L342-L347 / `.aiws/requirements/requirements-issues.csv` WEB-060（此前 3 条真实 TODO 之一）。

## 现状与问题

- `relay-store.svelte.ts` 仅有 `outputAutoScroll`/`outputIsAtBottom` 布尔状态；`handleOutputScroll()` 为空；`toggleOutputAutoScroll`/`resumeOutputAutoScroll`/`jumpToLatest` 只改布尔值，没有 10s 计时器。
- `OutputView.svelte` 使用 `outputDisplayText`/`outputHtml`/`outputSearchMatches` 但 store 未定义响应式派生（只保留 `outputHtml` 空 state），输出文本与搜索高亮未接通；组件也没有自动滚动到底部的逻辑。
- 暂停 badge 原在 `.output-feed` 滚动容器内部，用户向上滚动后 badge 会随内容滚出可视区域，不符合「输出区域右上角」。

## 方案概述

- `RelayStore`：新增 `outputDisplayText`（`tailLines(selectedOutput, outputBufferLines)`）、`outputLines`、`outputSearchMatches`（`computeOutputMatches`）、`outputHtml`（`renderOutputHtml`）派生；接入 `computeOutputMatches`/`renderOutputHtml`。
- `RelayStore`：新增 `#outputAutoResumeTimer` 与 `#scheduleOutputAutoResume`/`#clearOutputAutoResumeTimer`/`#pauseOutputAutoScroll`；`handleOutputScroll(atBottom)` 根据位置暂停或重置 10s 计时；`toggleOutputAutoScroll` 切换暂停/恢复；`resumeOutputAutoScroll`/`jumpToLatest` 清理计时器并恢复；`selectThread`/`disconnect`/`#resetWsState` 清理计时器并重置输出滚动状态。
- `OutputView.svelte`：绑定输出容器滚动事件，计算 `atBottom = scrollHeight - scrollTop - clientHeight <= 8` 上报；`outputAutoScroll` 为真时随输出/恢复自动滚到底部；搜索匹配时滚动当前 mark；`.output-feed-wrap` 包裹滚动容器，`paused-badge` 固定在右上角。
- `SessionsPage`/`SessionDetail`/`WorkbenchPanel`：透传 `onOutputScroll(atBottom)` 签名。
- 测试：e2e mock 新增 `?e2e_output=long`（240 行输出）；`workbench.spec.ts` 新增「1440：输出暂停后 10s 无操作自动恢复，手动滚动重置计时且不提示」；保留 H5 390 回归。

## 影响范围

- `web/src/lib/stores/relay-store.svelte.ts`、`web/src/lib/components/{OutputView,SessionDetail,WorkbenchPanel}.svelte`、`web/src/lib/pages/SessionsPage.svelte`
- `web/tests/e2e/fixtures/app.ts`、`web/tests/e2e/workbench.spec.ts`
- 需求合同 WEB-060 状态、CHANGELOG、AIWS plan/change/evidence/review/handoff。

## 风险与回滚

- 风险：Svelte 5 legacy `$:` 中对响应式 `outputFeedEl` 的属性赋值会触发 `mutate` 循环 → 实现中改为局部 `const el` 引用；e2e 已覆盖点击进入终端 tab 不卡死。
- 风险：10s 计时器在切换会话/断开连接后残留 → 统一在 `selectThread`/`disconnect`/`#resetWsState` 清理。
- 回滚：`git revert` 实现提交即可；无数据迁移。

## 验证计划

- `cd web && bun run test:unit`（基线 146 passed）
- `cd web && bun run build`
- 聚焦 Playwright：`workbench.spec.ts` 6 条；再跑 workbench/refresh-transcript/refresh-layout/refresh-mobile/refresh-contrast
- 全量 Playwright（desktop/tablet/mobile）
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render`（记录既有 W8 SPA h1=0）
- 1440/768/390 暂停与恢复截图；`requirements_contract.py validate`、`ws_change_check.py --strict --check-evidence --check-scope`、`aiws validate .`。

## 真值文件/合同更新清单

- `.aiws/requirements/requirements-issues.csv`：WEB-060 Impl_Status TODO → DONE，更新 Tests/Evidence/Updated_At/Notes
- `.aiws/requirements/CHANGELOG.md`：记录 WEB-060 完成
