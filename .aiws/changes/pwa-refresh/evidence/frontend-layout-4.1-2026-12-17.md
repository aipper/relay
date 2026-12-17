# 4.1 布局骨架（卡 3/6）验证记录 — 2026-12-17

## 交付内容

- `web/src/lib/pages/PageShell.svelte`：根节点 `.app-shell` 改为 `height:100dvh` 的 flex 列；topbar / page-content / bottom-nav 均为正常流（不再 fixed 覆盖页面），安全区由 topbar/bottom-nav 自己消费；导航在 ≥769 迁入 topbar 右侧（`.topbar-nav`），bottom-nav 仅 ≤768 显示；页面 padding 改为 `--s-2/--s-3/--s-4/--s-6`（桌面非会话页 `--s-4 --s-6`，桌面会话页 `--s-3 --s-4`，移动端 `--s-2 --s-3`）。
- `web/src/app.css`：补主题无关的 4px 密度/布局 token：`--s-1..--s-8`、`--rail-list:400px`、`--rail-detail:minmax(0,1fr)`、`--r-sm/--r-md/--r-pill`、`--t-fast/--t-base`。
- `web/src/lib/pages/SessionsPage.svelte`：新增 `.sessions-page` flex 根（`flex:1;min-height:0`）包裹统计条/工具条/诊断面板（移动详情态隐藏这些 chrome，替代旧全局 CSS hack）；`.sessions-layout` 固定占满剩余高度，`grid-template-rows:minmax(0,1fr)`，双列在 ≥641 生效：768 为 `280px / 1fr`、1024 为 `clamp(300px,30vw,360px) / 1fr`、1440 固定 `400px / 1fr`，并保留 `sidebar-right` 反序；侧栏 `overflow-y:auto`，主列 `.sessions-main` 固定高度内部滚动。
- `web/src/lib/components/SessionList.svelte`：`.sl-root` 改为 `height:100%;min-height:0;overflow:hidden`；tab/search 固定，`.sl-groups` 与 `.sl-files` 各自 `flex:1;min-height:0;overflow-y:auto`；`+ New Session` 固定在侧栏底部（不再 sticky 悬浮在滚动内容上）。
- `web/src/lib/components/SessionDetail.svelte`：`.chat-tab-layout` 去掉 `calc(100dvh - 60px - 72px - safe areas)`，改为 `height:100%;flex:1;min-height:0;overflow:hidden`，列内 ChatFeed 承担滚动、ChatInput 作为列尾固定；TodoPanel 收进详情列顶部可折叠 `待办 n/m` 抽屉（空态保留可手动新增入口，展开体 `max-height:180px` 内部滚动）；删除旧 mobile 全局选择器（曾隐藏 stats/tools/TodoPanel 并强加 60px/72px 负向外边距）。
- `web/src/lib/components/ChatInput.svelte`：composer 改为 `position:relative;flex:0 0 auto` 并采用 4px 体系 spacing，自然钉在详情列尾。
- `web/tests/e2e/refresh-layout.spec.ts`：4 个固定视口测试（桌面项目执行，其他项目跳过）：1440 无 bottom nav/topbar nav 可见/双列 400px/无整页滚动/composer 首屏；1024 clamp 宽度；768 280px + bottom nav；390 单列概览↔详情切换 + 无横向溢出 + composer 首屏。

## DOM 探针（headless Chromium，`document.scrollingElement` 与 `getBoundingClientRect` 实测）

| 视口 | 场景 | doc scrollW×scrollH | topbar h | bottomNav | 内容区 y/h | 侧栏 x/w/h | 主列 x/w/h | detail h | chat feed y/h | composer y/h/bottom |
|---|---|---|---|---|---|---|---|---|---|---|
| 1440×960 | 概览 | 1440×960 | 49 | display:none | 49 / 911 | 16 / 400 / 799 | 428 / 996 / 799 | — | — | — |
| 1440×960 | 详情 | 1440×960 | 49 | display:none | 49 / 911 | 16 / 400 / 799 | 428 / 996 / 799 | 799 | 535 / 312 | 847 / 101 / 948 |
| 1024×768 | 详情 | 1024×768 | 49 | display:none | 49 / 719 | 16 / 307 / 607 | 335 / 673 / 607 | 607 | 587 / 68 | 655 / 101 / 756 |
| 768×1024 | 详情 | 768×1024 | 48 | 975..1024 (49) | 48 / 927 | 12 / 280 / 823 | 304 / 452 / 823 | 823 | 645 / 221 | 866 / 101 / 967 |
| 390×844 | 概览 | 390×844 | 48 | 795..844 (49) | 48 / 747 | 12 / 366 / 643 | display:none | — | — | — |
| 390×844 | 详情 | 390×844 | 48 | 795..844 (49) | 48 / 747 | display:none | 12 / 366 / 731 | 731 | 363 / 342 | 705 / 82 / 787 |

- 所有场景 `doc.scrollHeight == innerHeight` 且 `doc.scrollWidth == innerWidth`（无第二滚动/横向溢出）。
- `.sl-groups` 与 `.sl-files` 的计算 `overflow-y` 为 `auto`，`min-height:0` 约束使列表在侧栏内部滚动，侧栏与主列等高。
- 1440 顶部导航可见、底部导航 `display:none`；768/390 相反。

## 门禁结果

- `cd web && bun run test:unit`：5 files / **111 passed**。
- `cd web && node node_modules/vite/bin/vite.js build`：成功；CSS 94.43 kB（gzip 13.35 kB）、JS 451.56 kB（gzip 88.84 kB，map 877.32 kB），PWA precache 5 entries / 534.55 KiB；仅既有 `.chat-bubble pre` unused selector 告警。
- `cd web && ./node_modules/.bin/playwright test tests/e2e/refresh-layout.spec.ts --project=desktop`：**4 passed**。
- desktop 全量：**53 passed**（含新增 4 例布局测试）。
- tablet 全量：**49 passed / 4 skipped**（4 例固定视口布局测试按设计仅 desktop 执行；其余全通过）。
- mobile 回归子集（sessions/interaction/dead-session/model-switch/projects/refresh-approval，23 例）：**21 passed / 2 failed**：
  - 修复了旧 mobile 失败：`sessions.spec.ts`「登录后显示导航栏」与 `interaction.spec.ts`「切换到主机视图」现在通过（旧 SessionDetail 全局 CSS 在所有 mobile 页面隐藏 tools-bar 的问题已移除）。
  - 仍剩 2 项既有 mobile 约束（不属 4.1 改动路径，留待 4.4）：`dead-session.spec.ts` 详情打开时移动端列表按设计隐藏（4.4 抽屉/返回栈）；`model-switch.spec.ts` `.detail-meta` 在 ≤767px 隐藏（batch2 已接受为 desktop e2e 验收，待 4.4 移动详情头）。
- `python3 .aiws/tools/requirements_contract.py validate`：OK；`ws_change_check.py --strict --check-evidence --check-scope`：exit 0。
