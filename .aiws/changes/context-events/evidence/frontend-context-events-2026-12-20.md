# Frontend Evidence — context-events（WEB-083，2026-12-20）

## 交付对照

| WEB-083 验收点 | 实现 / 证据 |
| --- | --- |
| 删除假仪表 | `web/src/lib/components/SessionDetail.svelte` 删除 `uiBlocks.length` 驱动的 `.ctx-bar/.ctx-count` 假仪表与相关样式，改为 `<ContextMeter snapshot={contextSnapshot} fallbackReason={contextFallbackReason} model={selectedRun.model ?? ""} />`；`SessionsPage.svelte` 传入 store 派生的 `selectedThreadContext`（runId/snapshot/fallbackReason）。 |
| context helper/types | `web/src/lib/context.ts`：四态 strict 解析 `parseContextSnapshot`（report 必填 used/window、estimate 必填 used/可选 window、percentage percent 不截断、unknown closed-set reason 且剥离数值）、`parseCompactionData`（trigger + 仅存在可选字段）、`formatCompactTokens`（12.3k/128k）、`formatPercent`/`formatDerivedPercent`（百分比文本如实保留，如 `128.5%`，绝不截断/四舍五入到 100）、`contextSeverity`、`contextUnknownMeta`（待上报/未知 + 中文原因）、`compactionTriggerLabel`（自动/provider 命令/Relay 命令）、`resolveThreadContext`（按 Run 聚合；`run.context_cleared` 与 `run.compaction` 立即清旧值，compaction 置 unknown after_compaction；unknown 不继承旧 Run）、`contextSummaryLine`。 |
| store 映射与去重 | `web/src/lib/stores/relay-store.svelte.ts`：`#envToMessage` 映射 `run.context`/`run.compaction`（保留 run_id/seq/data）；WS flush 对任意 Run 的 context/compaction/context_cleared 记录到 `contextLiveByRun` 并按 key/seq 去重，其他 Run 新事件不丢；新增 `selectedThreadContextRunId`（Thread `active_run_id` → `latest_run_id` → `current_run.id` → runs 时间最新，否则 selectedRunId）与 `selectedThreadContext`（合并当前线程历史消息 + 该 Run 新 live 事件，过滤已持久化 seq，再交给 `resolveThreadContext`）；`#resetWsState` 清空 live 上下文，断线重连不从本地推断。`blocks/types.ts`/`blocks/reduce.ts` 既有通用 MarkdownBlock 路径保留 `kind/run_id/data/seq`、系统块顺序与增量缓存；新增 reduce 单测验证 context/compaction/clear 顺序、run_id/data 保留与增量尾部追加引用稳定。 |
| 真实上下文仪表 | `web/src/lib/components/ContextMeter.svelte`：根 `data-testid="context-meter" data-state=report|estimate|percentage|unknown data-kind=ok|warn|high|unknown role=group aria-label="上下文使用量"`；report 显示 `已用 used / window` + 派生百分比 + progressbar + 可选自动压缩阈值/分类明细/另有 N 类未列出；estimate 带“估算”徽标，仅存在 window 时显示 `/ window` 与派生比例（无 window 不伪造百分比/progressbar）；percentage 文本原样（>100 文本不截断，bar 视觉 width=min(percent,100)%，aria-valuenow 保留原值且 aria-valuemax=max(100,percent) + aria-valuetext）；unknown `role="status" aria-live="polite"` 显示待上报/未知+原因，不渲染 used/window/percent/progressbar，不沿用旧数值；分类用原生 details/summary + 列表。 |
| 时间线 compaction/context 系统块 | `web/src/lib/components/BlocksRenderer.svelte`：新增 `run.compaction` 行 `data-testid="run-compaction-row"`（分隔线 + “上下文已压缩” + 触发本地化 + 仅存在时显示压缩前/压缩后/覆盖 N 轮，缺失绝不显示 0；aria-label/可读文本）；新增 `run.context` 历史快照行 `data-testid="context-snapshot-row"`（显示四态摘要，旧 Run 事件保留）；既有 `run.context_cleared` 分界保留。 |
| 样式/响应式/可访问性 | `ContextMeter.svelte` 仅用既有 app.css tokens/color-mix，无 hex/新依赖/外链资源/图表库；1440/768/390 下 flex-wrap、明细 details 在 ≤1023 转静态面板、≤767 全宽 + 44px 触控目标/coarse pointer 44px；focus-visible 2px；无动画（reduced-motion 无需额外处理）；文字+徽标非仅颜色；progressbar/status/details 语义齐全；旧 `session-fork`/`refresh-*` 回归全绿。 |
| fixture/vitest/e2e | `web/tests/e2e/fixtures/app.ts` 新增 `?e2e_context=` 场景（report/estimate/estimate_nowindow/percentage 128.5/unknown_unsupported/model_changed/compaction/compaction_min）与 WS 发射 helper，复用既有 `__e2eEmitAppMessage` 支持实时/重复 seq/model_changed/100%+；`web/src/lib/context.test.ts` 6 项 + `blocks/reduce.test.ts` 新增 1 项（共 21），vitest 9 files/146 tests；`web/tests/e2e/context-events.spec.ts` desktop 语义用例 6 + 三视口 audit 用例 1（每个 project：report/estimate/estimate_nowindow/percentage/unknown/compaction + clear，dark/light 文字对比度 ≥4.5、图形对比度 ≥3、无横向溢出、percentage 文本不截断、unknown 非 alert 无 progressbar 无旧数值、移动/平板触控 ≥44px、details 不遮挡 composer、截图）。适配旧假仪表选择器（`refresh-transcript`/`refresh-mobile`）与 `thread-model` clear toast 严格选择器。`vite-plugin-e2e-mock.ts`/`tests/mocks/relay-mock-server.ts` 未被 Playwright 使用（Playwright 由 `fixtures/app.ts` 拦截路由），无需修改。 |

## 截图与探针

- `evidence/shots/` 30 张：desktop/tablet/mobile × report(dark+light)、estimate(dark+light)、estimate_nowindow(dark)、percentage(dark+light)、unknown_unsupported(dark)、compaction(dark)、clear(dark)；1440×960、768×1024、390×844。
- `ui-gate.mjs` 不适用说明：该脚本面向独立 HTML/CSS 交付物；本变更是既有 Svelte PWA 组件与 app.css 设计 token 体系，未新增独立页面/hex/依赖，按冻结 Frontend plan 以 Playwright DOM/对比度/A11y 探针 + 三视口截图替代验收。

## 测试结果

- `cd web && node node_modules/vitest/vitest.mjs run`：**9 files / 146 tests passed**。
- `cd web && node node_modules/vite/bin/vite.js build`：成功（PWA injectManifest，precache 13 entries / 711.41 KiB）。
- `cd web && node node_modules/@playwright/test/cli.js test`：**211 passed / 68 skipped / 0 failed**（desktop/tablet/mobile，约 9.5m）；其中 `context-events.spec.ts` 9 passed / 12 skipped（非 desktop 语义用例跳过，三视口 audit 全跑）。
