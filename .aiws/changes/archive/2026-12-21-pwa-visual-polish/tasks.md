# Tasks: pwa-visual-polish

> Title: PWA 视觉优化：顶栏/概览/侧栏/详情/登录统一层级与反馈
>
> Created: 2026-12-21T02:35:47Z

## 0. Preflight

- [x] 0.1 阅读 `AGENTS.md`、`ws-frontend-design`、现有 PWA 组件与 e2e 尺寸/对比度门禁
- [x] 0.2 创建 change、切 `change/pwa-visual-polish` 分支、落盘 WEB-084 与 light plan
- [x] 0.3 基线验证：refresh-layout/refresh-overview/sidebar desktop 10 passed

## 1. 实现

- [x] 1.1 `app.css` 双主题 tokens 与全局基线
- [x] 1.2 `PageShell.svelte` 顶栏/导航/连接徽章/移动端隐藏侧栏切换
- [x] 1.3 `LoginPage.svelte` 品牌与登录卡片层级
- [x] 1.4 `SessionsPage.svelte` 侧栏/详情面板与概览层级
- [x] 1.5 `SessionList.svelte` 中文 tab/搜索图标/行与项目头反馈（保持 56px）
- [x] 1.6 `ApprovalCard.svelte` 双主题安全色；`ChatFeed.svelte` 表面反馈

## 2. 验证

- [x] 2.1 `cd web && bun run test:unit && bun run build`
- [x] 2.2 Playwright：refresh-layout / refresh-overview / refresh-contrast / sidebar
- [x] 2.3 1440/768/390 截图 + `ui-gate.mjs --render`，人工对照 Frontend plan
- [x] 2.4 `requirements_contract.py validate` 与 `ws_change_check.py --strict --check-evidence --check-scope`

## 3. 交付与归档

- [x] 3.1 写 evidence 与 spec/quality review，提交、ff 合并 main、归档 change
