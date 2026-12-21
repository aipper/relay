# Change Proposal: h5-typography-polish

> Title: H5 字号层级统一与可读性优化
>
> Created: 2026-12-21T05:38:43Z

## Bindings

- `Change_ID:` h5-typography-polish
- `Req_ID:` WEB-086
- `Problem_ID:` none
- `Contract_Row:` WEB-086
- `Plan_File:` .aiws/plan/2026-12-21_13-38-43-h5-typography-polish.md
- `Evidence_Path:` .aiws/changes/h5-typography-polish/evidence/
- `Change_Type:` frontend-restyle

## 目标与非目标

**目标：**
- 统一 H5（390×844，≤767px）字号层级：概览统计卡 2×2 网格与 12/24px 字号，会话行 14/12px，详情标题 16px、按钮/上下文 12-13px、事件元信息 12px、composer 16px、工作台抽屉 13-15px。
- 修复 H5 对话区「↓ 最新」悬浮按钮与 composer 重叠遮挡文字的问题；终端抽屉工具条按钮提升至 36px / 13px。

**非目标：**
- 不改桌面（≥768px）排版与布局、不改协议/store/依赖、不改概览和详情结构骨架、不改会话行 56px。

## 变更归因

- 需求交付：`Req_ID` = WEB-086（H5 字号层级统一与可读性优化）

依据 `AI_WORKSPACE.md` 与 `REQUIREMENTS.md`；用户对 H5 截图反馈「感觉文字大小有点不协调」。

## 现状与问题

- H5 同时存在 10/11/12/13/15/16/18px 等字号；概览统计卡为四列 11/18px 过小，会话列表 13/11px，详情标题仅 13px 与正文同级，事件时间/徽章 11px，而输入框 15-16px，层级跳变。
- 对话区 `.scroll-btn` 固定 `bottom: 96px`，在 390 宽度压住 composer 占位文字；工作台终端工具条被面板覆盖成 30px/11-12px。

## 方案概述

- `app.css` 新增 6 档字号 tokens；H5 组件按层级引用/覆盖：
  - `SessionsPage.svelte`：H5 统计卡改 2×2（12/24px），工具按钮 14px。
  - `SessionList.svelte`：H5 tab 14、项目名 13、会话标题 14、meta 12、计数 11。
  - `SessionDetail.svelte`：H5 标题 16、头部按钮 13/34px、上下文条 12、快捷按钮 13、模型 13。
  - `BlocksRenderer.svelte`：H5 事件徽章与时间 12px。
  - `ChatInput.svelte`：H5 输入 16px、占位文案缩短、`.scroll-btn` 上移至 composer 上方。
  - `WorkbenchPanel.svelte`：≤640 标题 15、tab/按钮/正文 13-14、标签 12、终端搜索 16 / 按钮 36px / 13px、输出 12px。
  - `PageShell.svelte`：H5 连接徽章 12、底栏标签 11。
- 增加 Playwright 断言：H5 概览 2 列统计卡与字号、详情标题/徽章字号、composer 16px、scroll-btn 不遮挡 composer、抽屉控件字号/高度。

## 影响范围

- `web/src/app.css`、`web/src/lib/pages/{SessionsPage,PageShell}.svelte`、`web/src/lib/components/{SessionList,SessionDetail,BlocksRenderer,ChatInput,WorkbenchPanel}.svelte`、`web/tests/e2e/workbench.spec.ts`（或新增 h5-typography 断言）、需求合同与 AIWS 文档。

## 风险与回滚

- 风险：H5 字号变大导致换行/溢出或会话行高度变化 → 保持 `.sl-row` 56px，仅改字号；`refresh-mobile/refresh-layout/refresh-overview/refresh-contrast` 与截图复验。
- 回滚：`git revert` 本 change 提交即可恢复原字号。

## 验证计划

- `cd web && bun run test:unit && bun run build`
- 聚焦 Playwright：workbench / refresh-overview / refresh-layout / refresh-mobile / refresh-contrast / refresh-transcript / sidebar --project=desktop
- 全量 Playwright；H5 390×844 五张截图与 1440 回归截图；对比度门禁。

## 真值文件/合同更新清单

- `REQUIREMENTS.md`、`.aiws/requirements/requirements-issues.csv`、`.aiws/requirements/CHANGELOG.md`：新增 WEB-086
- 证据：`.aiws/changes/h5-typography-polish/evidence/verify-2026-12-21.md`
