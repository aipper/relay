# Quality Review: pwa-paper-redesign

- [x] Tokens 单一来源：颜色/圆角/间距/字体均走 `:root` 与 `[data-theme="dark"]` 变量；组件仅追加少量布局/定位覆盖，无硬编码重复调色板；R1 通过。
- [x] 对比度与状态：`a.skip-link` 独立高对比规则；移除全局 button/input color/background transition，避免主题切换审计读到中间色；双主题 `refresh-contrast` 通过；状态不仅靠颜色（文字/位置/aria）。
- [x] 动效与可访问性：仅保留 opacity/transform 过渡与输入 border/box-shadow；`prefers-reduced-motion` 生效；focus-visible 2px accent ring；既有 aria-label、alt、键盘路径与 skip link 保留；ui-gate W1–W7/A1/S1–S6/C1–C4/R1–R5 全通过。
- [x] 响应式边界：共享画布用发丝线代替卡片嵌套；768 的 2×2 统计卡独立媒体查询避免竖线错位；390 恢复桌面覆盖下的 `.sl-tab` 14px / `.wb-label` 12px 与 40px 抽屉控件；scroll-to-latest 172px 避开 composer；`refresh-mobile`/`refresh-layout` 通过。
- [x] 聊天流排版：用户气泡 `flex-basis:auto; width:fit-content; max-width:82%`（390 88%）与右 padding 32px 为复制按钮留位；助手气泡 `white-space:normal`；`<p>` margin 重置消除多余高度；明暗/三视口截图确认无遮挡。
- [x] 工作台/审批一致性：`WorkbenchPanel` 保持 360px 与既有 tab 语义/testid；`ApprovalModal` `.meta-pill` 去背景/圆角改 mono，避免纸面方向下的胶囊残留；`TodoPanel` 结构化待办与本地补充展示未被破坏。
- [x] 依赖与资产：仅新增 `@fontsource-variable/geist@5.3.1`、`@fontsource-variable/geist-mono@5.3.1`，字体 woff2 本地打包、无外链请求；无图片资源与第三方 UI 库。
- [x] 测试与产物卫生：侧栏宽度断言限定在新值范围（1440 318–322、1024 286–290、768 278–282）；临时 `_shots.spec.ts`/`_debug.spec.ts` 已删除；Playwright 产物已清理，evidence 仅保留最终截图。
- [x] 工作区与证据链：diff 限定在 plan Scope（`web/src`、`web/tests/e2e`、`web/index.html`、`web/package.json`、`web/bun.lock`、`.aiws` 合同/计划/change 文档、`ui-version.json`）；`requirements_contract.py`、`ws_change_check.py --strict --check-evidence --check-scope`、`aiws validate .` 均通过。
