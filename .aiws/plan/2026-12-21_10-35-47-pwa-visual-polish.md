# Plan: pwa-visual-polish

> Title: PWA 视觉优化：顶栏/概览/侧栏/详情/登录统一层级与反馈
>
> Created: 2026-12-21T02:35:47Z

## Bindings

- `Change_ID:` pwa-visual-polish
- `Req_ID:` WEB-084
- `Problem_ID:` none
- `Contract_Row:` WEB-084
- `Plan_File:` .aiws/plan/2026-12-21_10-35-47-pwa-visual-polish.md
- `Evidence_Path:` .aiws/changes/pwa-visual-polish/evidence/
- `Change_Type:` frontend-refresh

## Goal

- 参考 Kettu 的 Web 工作台层级，对 relay PWA 做一次低风险视觉优化：顶栏导航/品牌、登录页、会话概览、侧栏面板、详情容器与审批卡统一为更清晰的表面层级、间距和反馈；不改变既有信息架构、协议、store 逻辑与布局骨架。

## Non-goals

- 不新增页面、路由、section、store 字段或协议字段；不引入前端依赖或外部字体/图片。
- 不改变 1440/1024/768/390 的列宽、行高（会话行 56px）、导航切换和既有 e2e 所依赖的文本/选择器语义。
- 不做 Kettu 风格的权限审批/扩展 UI/分叉/子代理功能（另起 backend change）。

## Scope

- `web/src/app.css`
- `web/src/lib/pages/PageShell.svelte`
- `web/src/lib/pages/LoginPage.svelte`
- `web/src/lib/pages/SessionsPage.svelte`
- `web/src/lib/components/SessionList.svelte`
- `web/src/lib/components/ApprovalCard.svelte`
- `web/src/lib/components/ChatFeed.svelte`
- `REQUIREMENTS.md`
- `.aiws/requirements/`
- `.aiws/plan/`
- `.aiws/core/changes/pwa-visual-polish/`
- `.aiws/changes/pwa-visual-polish/`

## Plan

1. 冻结 light plan：只做既有组件纯样式/视觉反馈收敛（Tokens + States），不新增 section 或路由。
2. 调整 `web/src/app.css` 双主题表面/边框/阴影/圆角 tokens 与全局 focus/scrollbar 基线，保持所有既有 token 名。
3. 更新 `PageShell.svelte`：顶栏毛玻璃表面、品牌图标底托、导航胶囊化、连接徽章状态反馈；移动端隐藏无效侧栏切换按钮并确保图标可见。
4. 更新 `LoginPage.svelte`：品牌图标底托、背景氛围层、登录卡片层级与输入聚焦反馈。
5. 更新 `SessionsPage.svelte`：侧栏/详情面板统一表面与内边距；概览视觉层级（统计卡与待处理列表 hover/focus），保持 `.overview-pane`/`.stat-card`/`.pending-panel` 结构与断点不变。
6. 更新 `SessionList.svelte`：中文 tab 标签 + 搜索图标 SVG + 项目头/会话行层级/选中态/hover 反馈，保留 `data-testid` 与行高 56px。
7. 更新 `ApprovalCard.svelte` 与 `ChatFeed.svelte`：审批卡改为双主题安全色（不再硬编码浅橙色）；聊天流与快捷选项表面反馈微调。
8. 验证：1440/768/390 截图（overview/detail/approval/awaiting-input/settings）+ `ui-gate.mjs` 静态/渲染探针 + 对比度/布局/概览/侧栏/全量 e2e 与 unit/build；归档 evidence 并提交。

## Verify

- `cd web && bun run test:unit` → 期望全部通过。
- `cd web && bun run build` → 期望构建成功。
- `bunx playwright test tests/e2e/refresh-layout.spec.ts tests/e2e/refresh-overview.spec.ts tests/e2e/refresh-contrast.spec.ts tests/e2e/sidebar.spec.ts --project=desktop` → 期望全绿（布局骨架/行高/对比度不回归）。
- 1440/768/390 截图：overview/detail/approval/awaiting-input/settings；人工对照 Frontend plan。
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render` → 运行并记录结论；不适用项在 evidence 说明。
- `python3 .aiws/tools/requirements_contract.py validate` → 期望 `OK: contract validated`。
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → 期望退出码 0。

## Risks & Rollback

- 风险：对比度门禁（五态 × 明暗）和布局精确尺寸（侧栏 400px、行高 56px、composer 首屏）可能因边距/颜色变化回归；所有改动后跑对比度与布局 e2e。
- 风险：暗色审批卡从硬编码浅橙改为 color-mix 后需在暗色下检查文字对比度。
- 回滚：`git revert` 本 change 提交即可恢复纯样式与文案调整；无数据/协议/依赖迁移。

## Evidence

- `.aiws/changes/pwa-visual-polish/evidence/verify-2026-12-21.md`
- `.aiws/changes/pwa-visual-polish/evidence/shots/`（21 张：1440 五态明暗 + 768/390 五态 + login）
- `.aiws/changes/pwa-visual-polish/review/spec-review.md`
- `.aiws/changes/pwa-visual-polish/review/quality-review.md`

## Frontend plan

light plan：仅 restyle/视觉反馈收敛，不新增 section、路由或交互语义。

**4. Tokens**
- 沿用 `web/src/app.css` 冻结 token 名，双主题（light | dark）：
  - 表面：`--bg` #edf3ef | #0b1310；`--surface` #ffffff | #101a15；`--surface-2` #e6efe9 | #17251e；`--border` rgba(20,38,28,0.09) | rgba(255,255,255,0.08)。
  - 品牌/状态沿用：`--accent` #20744a | #217a4f；`--accent-bright` #1a7a48 | #86d3aa；`--text` #14201a | #e9f2ec；`--text-dim` #596b60 | #9eb3a6；`--danger` #c64f43 | #cf5f53；`--warning` #9a6a16 | #d9a441。
  - 阴影/圆角/间距：`--shadow-sm` 低对比双层阴影；`--radius-lg` 16px、`--radius-md` 12px、`--radius-sm` 9px；间距 4px 基数；按钮 10px 圆角。
  - 字体：系统无衬线栈 + 现有等宽栈；标题 700，正文 13/14px，meta 11/12px。无外链字体。

**5. States**
- hover：`.top-nav-btn:hover` 背景 `--surface-2`、高度 30px 不变；`.sl-row:hover` 边框 `color-mix(in srgb, var(--accent) 45%, var(--border))`、高度 56px 不变；`.pending-item:hover` 背景 `--surface-2`、高度 56px 不变；`.approval-card` 按钮保持既有高度与居中（±1px）。
- focus：所有交互节点保留/统一 `:focus-visible` 2px `var(--accent)` outline，offset 2px；顶栏导航按钮 focus 不被 sticky 顶栏遮挡（padding 内可见）。
- disabled：保持 `opacity: .55; cursor: not-allowed; transform: none`，尺寸不位移。
- loading/empty/error/success：沿用既有页面状态；概览无 pending 时仅保留统计四卡，不新增文案；错误色 `--danger`、成功色 `--accent-bright` 不变。
- 审批卡：背景由浅橙硬编码改为 `color-mix(in srgb, var(--warning) 14%, var(--surface))` 双主题自适应；主/拒绝按钮复用既有 primary/outline 样式。

**6. Breakpoints**
- 1440/1024：双列骨架不变（400px / clamp(300px,30vw,360px)）；顶栏导航胶囊可见；底栏隐藏；概览为右栏面板。
- 768：双列 280px；bottom nav 可见；topbar-nav 隐藏；侧栏切换按钮隐藏。
- 390：单列概览/详情切换；bottom nav 可见；页面左右 padding 不变（main 宽 ≥360）；无横向溢出；输入区 16px 防缩放。

**7. Accessibility**
- 文字对比度维持 ≥4.5（正文/meta/状态胶囊，五态 × 明暗跑 `refresh-contrast`）；信息不只靠颜色（状态保留文字+形状）。
- 键盘路径不变：Tab 顺序为 brand → topbar nav（桌面）→ 内容；移动端 bottom nav 可 Tab；focus ring 2px accent；审批 Esc/初始焦点行为不变。
- 图标保持 `aria-hidden` 或按钮 `aria-label`；无新增图片，故无 alt 变更；`prefers-reduced-motion` 全局分支保留。

**8. Assets**
无图片、无外链字体、无新依赖；图标全部复用现有内联 SVG/CSS 形状；品牌图标使用现有 check-house 内联 SVG 加 token 底托。

**9. Non-goals + freeze**
非目标：不改布局骨架/双列宽度/行高/审批语义/路由/store/协议；不引入 Kettu 代码或新组件库；不新增页面 section。
light plan 冻结：确认人：用户（本轮「我们的界面也需要优化一下」授权视觉优化；冲突处以本段为准，改样式范围前先修订并重新冻结）。
