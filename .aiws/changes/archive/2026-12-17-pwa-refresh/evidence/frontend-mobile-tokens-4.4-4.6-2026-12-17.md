# 4.4–4.6 移动端与 tab 条 / token 动效 / web 门禁验证记录 — 2026-12-17

## 4.4 移动端与 tab 条（卡 8/9）

- **无单 tab tab 条**：删除 `SessionDetail.svelte` 的 `.detail-tabs role=tablist`（唯一「事件」tab + 刷新按钮）及其 CSS；「刷新」按钮移入常驻 `.context-bar`（`button.ctx-refresh`，`disabled={!selectedRunId || !token}`，保留 `onRefreshMessages`）。
- **390 详情上下文常驻**：`.context-bar` 在 ≤767 保留 host 在线点 / host_id / cwd / run / tool / 模型下拉 / `.ctx-bar` 上下文计量；移动端让 `.ctx-bar` `flex:1 1 auto` 与模型下拉同排换行，390 实测无横向溢出。
- **底部弹层/抽屉安全区**：`.sl-menu.sheet` 增加 `max-height: calc(100dvh - 24px); overflow-y: auto; overscroll-behavior: contain`，保留 `padding-bottom: calc(12px + env(safe-area-inset-bottom, 0px))`、底部贴齐 `innerHeight`、`role=dialog aria-modal=true`、初始焦点 `Cancel`、Esc 关闭并把焦点归还触发按钮（既有 projects.spec 覆盖，新增 390 显式几何断言）。
- **移动端返回栈与死会话**：`dead-session.spec.ts` 适配移动端「侧栏让位详情」：当详情打开、`.sl-row[data-stale="1"]` 不可见时先点 `返回` 回到列表，再选中 stale 行验证 dead banner 与一键新建；桌面逻辑不变。
- **新增 e2e**：`refresh-mobile.spec.ts` 2 例（desktop 项目内显式 390×844 视口）：①详情上下文条 + 无「事件」tab + 刷新收进上下文条 + 返回概览；②底部弹层安全区/视口内 + dialog/aria-modal + Cancel 初始焦点 + Esc 关闭焦点归还。

## 4.5 token 收敛与动效

- 全仓 transition 收敛为**仅 `opacity` / `transform`**（其余 `border-color` / `background(-color)` / `box-shadow` / `color` / `filter` / `width` 过渡全部删除）：涉及 app.css、PageShell、SessionList、SessionDetail、BlocksRenderer、ChatFeed、TaskBar（TaskBoard）、LaunchPage、LoginPage、SettingsPage、NavBar、SessionSelector、SessionsPage；保留项统一使用 `var(--t-fast, 120ms)`（NavBar 用 120ms）。
- 全仓无 `@keyframes`/`animation:` 定义（仅 reduced-motion 关闭规则）。
- `app.css` 删除已由 BlocksRenderer 拥有的重复全局 `.chat-row` / `.chat-bubble` / `.chat-system` / `.chat-ts` / `.tool-card*` / `.tool-json` 死样式，避免与 scoped 样式双重来源。
- `prefers-reduced-motion: reduce` 扩展为 `*, *::before, *::after` 全量关闭 `animation: none !important`、`transition: none !important`、`scroll-behavior: auto !important`。
- **新增 e2e**：`refresh-motion.spec.ts` 1 例：`emulateMedia({ reducedMotion: 'reduce' })` 下 `.sl-project-more` 与全局 `button` 的 `transitionDuration` 全部 `0s`、`animationName` 为 `none`。

## 4.6 web 单测与构建门禁

- `cd web && bun run test:unit`：6 files / **115 passed**。
- `cd web && node node_modules/vite/bin/vite.js build`：成功；`dist/assets/index-iEfFdhsW.css` 93.86 kB（gzip 13.47 kB），`index-CMONWNyI.js` 462.02 kB（gzip 90.78 kB，map 885.28 kB）；PWA generateSW precache 5 entries / 544.21 KiB；仅有既有 LaunchPage/ApprovalModal a11y 与 SessionDetail 未用输出 props 告警。
- `cd web && ./node_modules/.bin/playwright test --project=desktop`：**62 passed**（2.3m；含 4.3 的 3 例 + 4.4 的 2 例 + 4.5 的 1 例新增）。
- 定向 mobile：`dead-session.spec.ts` 4 passed（此前唯一遗留 mobile 失败已修复）；`model-switch` 已由 4.3 上下文条修复。
- `python3 .aiws/tools/requirements_contract.py validate`：OK。
