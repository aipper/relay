# Change Proposal: pwa-paper-redesign

> Title: PWA 视觉重构：纸面编辑器风格与精细交互（WEB-087）
>
> Created: 2026-12-25T02:04:00Z

## Bindings

- `Change_ID:` pwa-paper-redesign
- `Req_ID:` WEB-087
- `Problem_ID:` none
- `Contract_Row:` WEB-087
- `Plan_File:` .aiws/plan/2026-12-25-pwa-paper-redesign.md
- `Evidence_Path:` .aiws/changes/pwa-paper-redesign/evidence/
- `Change_Type:` frontend-visual-redesign
- `Goal:` none (user-directed)

> 遵循 `AI_WORKSPACE.md` 的 change/task/evidence 协议。

## 目标与非目标

**目标：**
- 用户目标为“好用”，并明确指出当前 PWA 界面很丑；在保留 Svelte 5 + Vite 的前提下做一次完整的视觉重构，而非继续微调 tokens。
- 采用「纸面编辑器」方向：中性暖纸面、墨黑文字、单一深墨绿强调、发丝线分隔、清晰排版层级；覆盖概览、侧栏、登录、设置、启动、会话详情、工作台、审批与 390 H5。
- 把现有三层圆角卡片结构收拢为共享纸面画布 + 分栏细线；收窄桌面会话栏到 320/288，工作台保持 360 并改为下划线标签；引入自托管 Geist 字体提升精细度。
- 保持协议、store 数据流、Rust 后端、manifest 与所有既有 testid/功能行为不变，用现有 unit/build/Playwright/ui-gate 门禁兜底。

**非目标：**
- 不更换 Svelte 5/Vite，不引入 React/UI 组件库/CSS 框架。
- 不改任何后端服务、WS/HTTP 协议、状态管理数据结构和持久化。
- 不新增功能、不重做路由；不改变会话行 56px、移动端既有字号门槛与工作台 360px 宽度。
- 不更新旧网页截图或无关文档；只更新因侧栏宽度变化导致的测试断言。

## 需求依据与现状

- 用户 2026-12-25 对话确认：保留 Svelte 5、按「纸面编辑器」方向重构一版；目标为“好用”，要求 PWA 相对精细。
- 现状问题：浅绿底铺满全屏，层次单一；胶囊徽章/描边/小标签过多；侧栏 400px 过宽；概览三张独立大卡片 + 详情三栏各自成卡；11–12px 小字密集；H5 只是桌面压缩。
- 现状证据：`web/src/app.css`（557 行 tokens/基础样式）、`SessionsPage.svelte`、`SessionList.svelte`、`SessionDetail.svelte`、`WorkbenchPanel.svelte` 及 `.aiws/changes/archive/2026-12-21-*` 截图。

## 方案概述

- **Tokens & 字体**：重写 `app.css` 浅/深主题色、字体阶梯、圆角、阴影、基础按钮/输入/徽章/顶栏；`main.ts` 引入 `@fontsource-variable/geist` 与 `geist-mono` 本地打包；`index.html` 同步 `theme-color`。
- **Shell 与列表**：`PageShell` 顶栏去胶囊化；`SessionsPage` 改共享纸面画布 + 发丝线 + 统计条；`SessionList` 收窄至 320/288，选中行改为浅底 + 左侧 2px 指示线；`LoginPage`/`SettingsPage`/`LaunchPage` 统一纸面表单与按钮。
- **详情与工作台**：`SessionDetail` 扁平化头部与上下文条；`ChatFeed`/`BlocksRenderer` 助手消息开放式排版、用户消息鼠尾草气泡、工具调用紧凑行；`ChatInput` 更轻的悬浮 composer；`WorkbenchPanel` 下划线标签与无盒内容区；`ApprovalCard`/`ApprovalModal`/`ContextMeter`/`TodoPanel` 同步收敛圆角与边框。
- **H5**：≤767px 精修 390 宽下的字号、底栏、composer 安全区和工作台抽屉，保持既有移动测试门槛。
- **验证**：unit/build/聚焦 + 全量 Playwright/ui-gate；1440 明暗、768、390 截图逐项对照 Frontend plan。

## 决策冻结（D1–D5）

- **D1** 方向为纸面编辑器；不做深色霓虹与玻璃拟态。
- **D2** 概览改共享画布；会话栏 1440→320 / 1024→288 / 768→280；工作台保持 360 并改下划线标签。
- **D3** 字体自托管 Geist + Geist Mono + 系统 CJK；正文 14–15px、元信息 12px、移动输入 16px。
- **D4** 色板与语义状态见 plan 字段 4；浅色 `#f3f2ed/#fffefa/#1b1f1c/#17694a`，深色 `#101211/#171a18/#eef0ec/#2e8b68`。
- **D5** 不改框架/store/协议/后端；保留 testid 与功能；仅更新侧栏宽度相关 e2e 断言；新增 2 个字体依赖。

## 验证（reproducible）

- `cd web && bun run test:unit`
- `cd web && bun run build`
- `cd web && bunx playwright test tests/e2e/refresh-layout.spec.ts tests/e2e/workbench.spec.ts tests/e2e/refresh-overview.spec.ts tests/e2e/refresh-contrast.spec.ts tests/e2e/refresh-mobile.spec.ts --project=desktop --reporter=line`
- `cd web && bunx playwright test --reporter=line`
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render`
- `python3 .aiws/tools/requirements_contract.py validate`
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`
- `aiws validate .`

## 验收与回滚

- 验收：纸面编辑器视觉落地到概览/详情/工作台/登录/设置/审批与 390 H5；双主题对比 ≥4.5、无横向溢出；既有功能测试 0 failed；截图对照 Frontend plan 字段 3/5/6 通过；合同与 change 校验全绿。
- 回滚：回滚本 change 提交恢复旧 CSS/组件样式与依赖；无数据库/协议变化，无迁移成本。
