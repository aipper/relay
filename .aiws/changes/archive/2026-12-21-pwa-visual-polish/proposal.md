# Change Proposal: pwa-visual-polish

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

## 目标与非目标

**目标：**
- 参考 Kettu Web 工作台的清晰表面层级，对 relay PWA 做低风险视觉优化：顶栏/登录/概览/侧栏/详情容器/审批卡统一表面、边框、阴影、间距与 hover/focus 反馈。
- 保持既有布局骨架、断点、行高/侧栏宽度、路由、store 与协议完全不变，并让五态对比度与 e2e 全绿。

**非目标：**
- 不新增页面/路由/section/前端依赖/协议字段；不改 store 逻辑。
- 不实现 Kettu 的 Pi 权限门禁、扩展 UI、Fork/子代理或 Web 桌面工作台功能。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = WEB-084（PWA 视觉优化）
- 问题修复：`Problem_ID` = none

依据 `AI_WORKSPACE.md` 的工作流与 `REQUIREMENTS.md` 的 WEB-084；本 change 只做前端 light refresh。

## 现状与问题

- 现有 PWA 功能完备，但视觉层级偏平：顶栏与侧栏/概览缺少表面区分，移动端顶栏存在一个不可用的空白侧栏切换按钮，登录页缺少品牌底托与层级，审批卡硬编码浅橙渐变在暗色主题下不自适应。
- 侧栏 tab 仍为英文 `Sessions / Files`，与中文界面不一致；概览与详情容器缺少统一的卡片化边界。

## 方案概述（What changes）

- `web/src/app.css`：微调双主题表面/边框/阴影/圆角 tokens，增加 scrollbar/focus 全局基线，保持既有 token 名与对比度。
- `PageShell.svelte`：顶栏毛玻璃+品牌图标底托+导航胶囊化+连接徽章反馈；≤1024 隐藏侧栏切换按钮并保证桌面图标可见。
- `LoginPage.svelte`：品牌图标底托、背景氛围与卡片层级优化。
- `SessionsPage.svelte`：侧栏与详情统一面板表面与内边距；概览统计卡/待处理列表视觉层级与 hover 反馈；结构与断点不变。
- `SessionList.svelte`：中文 tab 标签（保留 data-testid）、搜索图标 SVG、项目头/行/选中态样式细化；行高仍 56px。
- `ApprovalCard.svelte` / `ChatFeed.svelte`：审批卡双主题安全色；聊天流表面与快捷选项反馈微调。
- 需求合同：新增 WEB-084 并更新 REQUIREMENTS.md / CHANGELOG。

## 影响范围（Scope）

- 影响的服务/模块/目录：`web/src/app.css`、`web/src/lib/pages/{PageShell,LoginPage,SessionsPage}.svelte`、`web/src/lib/components/{SessionList,ApprovalCard,ChatFeed}.svelte`、`REQUIREMENTS.md`、`.aiws/requirements/`、`.aiws/plan/`、`.aiws/changes/pwa-visual-polish/`。
- 可能影响的外部接口/使用方：仅 Web 表现层；无 API/协议/数据模型变更；既有 e2e 选择器与语义保持。

## 风险与回滚

- 风险：对比度门禁与精确布局尺寸（侧栏 400px/行高 56px/composer 首屏）可能回归；通过 `refresh-contrast`、`refresh-layout`、`refresh-overview` 与截图逐项验证；暗色审批卡需跑五态对比度。
- 回滚方案：`git revert` 本 change 提交即可恢复原样式与文案；无数据/协议/依赖迁移。

## 验证计划（必须可复现）

- `cd web && bun run test:unit && bun run build` → 期望全绿且构建成功。
- `cd web && bunx playwright test tests/e2e/refresh-layout.spec.ts tests/e2e/refresh-overview.spec.ts tests/e2e/refresh-contrast.spec.ts tests/e2e/sidebar.spec.ts --project=desktop` → 期望全绿。
- 1440/768/390 截图：overview/detail/approval/awaiting-input/settings；`node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render` 运行记录。
- `python3 .aiws/tools/requirements_contract.py validate`、`python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → 期望通过。

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：需要（新增 WEB-084 条款）
- `requirements/CHANGELOG.md`：需要
- `requirements/requirements-issues.csv`：需要（新增 WEB-084）
- 证据落盘：`.aiws/changes/pwa-visual-polish/evidence/verify-2026-12-21.md`
