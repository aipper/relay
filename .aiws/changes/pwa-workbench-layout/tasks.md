# Tasks: pwa-workbench-layout

> Title: PWA 工作台式详情改版：右侧文件/Diff/终端/待办面板
>
> Created: 2026-12-21T03:08:18Z

## 0. Preflight

- [x] 0.1 阅读 AGENTS.md、ws-frontend-design、现有 SessionDetail/SessionsPage/ToolsPanel/OutputView/TodoPanel 与 e2e 约束
- [x] 0.2 创建 change、切 `change/pwa-workbench-layout` 分支、落盘 WEB-085 与 full Frontend plan
- [x] 0.3 基线验证：unit/build 与 refresh-layout/refresh-contrast/sidebar/mobile 聚焦测试

## 1. 实现

- [x] 1.1 新增 `WorkbenchPanel.svelte`（文件/Diff/终端/待办 + 空态/错误/禁用）
- [x] 1.2 `SessionDetail.svelte` 三栏网格、工作台开关/抽屉/遮罩/Esc/焦点归还、待办迁入工作台
- [x] 1.3 `SessionsPage.svelte` 透传文件/Git/终端/待办 props 与 actions
- [x] 1.4 `app.css`/`ChatFeed.svelte` 面板 token、窄面板溢出防护与焦点
- [x] 1.5 新增 `tests/e2e/workbench.spec.ts` 覆盖 1440 三栏四 tab、1024/390 抽屉与 Esc、无溢出/composer 首屏

## 2. 验证

- [x] 2.1 `cd web && bun run test:unit && bun run build`
- [x] 2.2 focused Playwright（workbench/layout/contrast/mobile/sidebar）
- [x] 2.3 全量 Playwright + 1440/1024/768/390 截图 + 对比度门禁
- [ ] 2.4 `requirements_contract.py validate` 与 `ws_change_check.py --strict --check-evidence --check-scope`

## 3. 交付与归档

- [ ] 3.1 写 evidence + spec/quality review，提交、归档并 ff 合并 main
