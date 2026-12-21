# Change Proposal: pwa-workbench-layout

> Title: PWA 工作台式详情改版：右侧文件/Diff/终端/待办面板
>
> Created: 2026-12-21T03:08:18Z

## Bindings

- `Change_ID:` pwa-workbench-layout
- `Req_ID:` WEB-085
- `Problem_ID:` none
- `Contract_Row:` WEB-085
- `Plan_File:` .aiws/plan/2026-12-21_11-08-18-pwa-workbench-layout.md
- `Evidence_Path:` .aiws/changes/pwa-workbench-layout/evidence/
- `Change_Type:` frontend-redesign

## 目标与非目标

**目标：**
- 参考 Kettu Web 工作台，将详情页升级为「对话 + 可折叠工作台」：桌面 ≥1280 显示右侧 360px 工作台，提供 文件 / Diff / 终端 / 待办 四个工具视图；<1280 以右侧抽屉打开，默认不挤压既有布局。
- 复用现有 store/协议能力（文件读取/搜索、Git 状态/Diff、OutputView、TodoPanel），补全空态、错误态、键盘关闭与焦点管理；保持既有视觉 tokens 与 e2e 语义。

**非目标：**
- 不新增 RPC/协议/后端；不实现 Kettu 的 Pi 权限门禁、扩展 UI、Fork/子代理；不做真实可写终端（终端视图复用 OutputView）。
- 不改变概览、侧栏宽度、会话行 56px、顶栏/底栏导航、store 逻辑与依赖。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = WEB-085（PWA 工作台式详情改版）
- 问题修复：`Problem_ID` = none

依据 `AI_WORKSPACE.md` 与 `REQUIREMENTS.md`；用户选择「工作台式改版」方向并提供 Kettu 参考。

## 现状与问题

- 详情页当前只有单列对话；文件/Diff 能力藏在左侧栏「文件」tab，切换后会离开会话列表；终端输出（OutputView）与待办（TodoPanel）没有统一入口，且 `<details>` 待办条占用对话区垂直空间。
- 用户需要在一个屏幕内并排看对话与工具结果，同时不破坏 1024/768/390 既有布局与移动端首屏输入区。

## 方案概述（What changes）

- 新增 `WorkbenchPanel.svelte`：tabs 文件/Diff/终端/待办，视觉统一、独立滚动、空态/错误态/loading 禁用态明确；复用既有 props/actions。
- `SessionDetail.svelte`：包 `.detail-workspace` 网格 + `.chat-pane` + 右侧 `.workbench-pane`；头部新增「工作台」开关；≥1280 默认展开（localStorage 记忆偏好），<1280 抽屉 + 遮罩，Esc/遮罩/关闭按钮关闭并归还焦点；原 `<details>` 待办移入工作台。
- `SessionsPage.svelte`：向 SessionDetail 传递文件/Git/终端/待办 props 与 actions（已有 store 状态直接透传）。
- `ChatFeed.svelte` / `app.css`：工作台面板样式、窄面板溢出防护与焦点基线。
- 需求合同：新增 WEB-085（CSV/REQUIREMENTS/CHANGELOG），新增 `workbench.spec.ts`。

## 影响范围（Scope）

- `web/src/lib/components/WorkbenchPanel.svelte`（新增）、`SessionDetail.svelte`、`SessionsPage.svelte`、`ChatFeed.svelte`、`TodoPanel.svelte`、`OutputView.svelte`、`web/src/app.css`、`web/tests/e2e/workbench.spec.ts`；需求与 AIWS 文档。
- 外部接口/使用方：仅 Web 前端；无协议/数据模型变更；保留侧栏「文件」tab 与既有选择器。

## 风险与回滚

- 风险：1440 三栏挤压对话区/移动端抽屉溢出 → 断点默认关闭 + 布局/mobile e2e + 截图验证；对比度 → 沿用 tokens 跑 refresh-contrast；OutputView 在面板内溢出 → 面板 `min-width:0` + 滚动容器。
- 回滚：`git revert` 本 change 提交恢复单列详情；无数据/协议/依赖迁移。

## 验证计划（必须可复现）

- `cd web && bun run test:unit && bun run build` → 期望全绿/构建成功。
- `cd web && bunx playwright test tests/e2e/workbench.spec.ts tests/e2e/refresh-layout.spec.ts tests/e2e/refresh-overview.spec.ts tests/e2e/refresh-contrast.spec.ts tests/e2e/refresh-mobile.spec.ts tests/e2e/sidebar.spec.ts --project=desktop` → 期望全绿。
- 全量 Playwright + 1440/1024/768/390 截图（detail 工作台展开/收起、四 tab）。
- `python3 .aiws/tools/requirements_contract.py validate`、`python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → 期望通过。

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：需要（新增 WEB-085）
- `.aiws/requirements/CHANGELOG.md`：需要
- `.aiws/requirements/requirements-issues.csv`：需要（新增 WEB-085）
- 证据落盘：`.aiws/changes/pwa-workbench-layout/evidence/verify-2026-12-21.md`
