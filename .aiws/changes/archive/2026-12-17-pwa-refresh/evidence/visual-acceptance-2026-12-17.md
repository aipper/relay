# 6.2 视觉验收：1440/768/390 五态截图 + DOM 探针 + 对比度审计 — 2026-12-17

## 产物

- 截图（15 张，均为 `fullPage:false` 视口截图）：
  `.aiws/changes/pwa-refresh/evidence/shots/{1440,768,390}-{overview,detail,approval,awaiting-input,settings}.png`
- 完整 DOM 探针 JSON：`.aiws/changes/pwa-refresh/evidence/shots/dom-probes.json`
- 自动对比度门禁：`web/tests/e2e/refresh-contrast.spec.ts`（固定 1440 视口，5 态 × light/dark）

> 本环境无法直接读图；截图对照通过 `dom-probes.json` 的 `getBoundingClientRect/getComputedStyle` 探针、断言型截图脚本（已删除）和自动对比度审计完成，PNG 留存供人工复核。

## DOM 探针摘要（e2e_states fixture：4 run / 2 待处理）

| 状态 | 视口 | doc | 导航（仅 1） | 侧栏×主列 | 关键内容 | composer bottom |
|---|---|---|---|---|---|---|
| overview | 1440×960 | 1440×960 | topbar-nav=flex / bottom-nav=none | 400×996 | `.overview-pane` 可见；四卡 总会话=4, 活跃=1, 在线主机=1/2, 待处理=2；待你处理 2 项；搜索可见=1 | — |
| overview | 768×1024 | 768×1024 | none / flex | 280×452 | `.overview-pane` 可见；四卡同上；待你处理 2 项；搜索可见=1 | — |
| overview | 390×844 | 390×844 | none / flex | 366 / main 隐藏 | `.mobile-overview-chrome` 可见；四卡同上；搜索可见=1 | — |
| detail | 1440×960 | 1440×960 | flex / none | 400×996 | `.context-bar`：host-dev + `/home/ab/projects/relay` + 上下文计量 + 模型下拉可见；`detail-tabs=0`；上下文条审批按钮=0；feed-column 左右留白 178/178 | 948 |
| detail | 768×1024 | 768×1024 | none / flex | 280×452 | 同上；feed-column 居中；上下文条/模型可见 | 967 |
| detail | 390×844 | 390×844 | none / flex | 0 / 366 | 侧栏隐藏（返回栈）；上下文条/模型/上下文计量均可见；feed-column 左右 9/9 | 787 |
| approval | 1440×960 | 1440×960 | flex / none | 400×996 | modal 550×250 @ (445,355)-(995,605)；动作 `取消:btn-ghost, 中止运行:btn-danger-outline, 拒绝:btn-outline, 同意:btn-primary`；primary=1；焦点=取消；参数 `<details>` 折叠 + 等宽 | 948 |
| approval | 768×1024 | 768×1024 | none / flex | 280×452 | modal 550×250 @ (109,387)-(659,637)，在视口内 | 967 |
| approval | 390×844 | 390×844 | none / flex | 0 / 366 | modal 358×250 @ (16,297)-(374,547)，在视口内 | 787 |
| awaiting-input | 1440/768/390 | 同视口 | 如上 | 如上 | `.awaiting-card` 可见，prompt=需要你确认下一步：继续部署到灰度环境吗？；text=可见；上下文条+模型下拉可见 | 948 / 967 / 787 |
| settings | 1440/768/390 | 同视口 | 如上 | — | `.page-title`=设置；`.settings-card`=4；无搜索框（0） | — |

通用断言在 15 个组合全部通过：`doc.scrollWidth<=innerWidth`、`doc.scrollHeight<=innerHeight`、`visibleNavs===1`、`brandCount===1`、`codeRemoteCount===0`、详情态无 `.detail-tabs`、search DOM 数=1（settings 为 0）。

## 对比度审计（WEB-079 / Frontend plan 7）

- 新门禁 `refresh-contrast.spec.ts`：对 5 态 × light/dark 下所有可见直接文本元素，按实际有效背景（含 `color-mix` srgb alpha 合成）计算 WCAG 对比度；正文/meta 门槛 4.5，大字号 3；结果 **10/10 组合 failures=0**。
- 审计中修复的对比度缺陷（未改冻结 token 值，只用 `color-mix(in srgb, token N%, var(--text))` 派生可读前景色）：
  - 状态胶囊 `.run-state`：running 82%、awaiting_approval 62%（warning）、awaiting_input 78%（state-input）、error 70%（danger）；
  - `.event-badge` / `.tool-status` / `.risk-pill`、`ApprovalModal` 问题标题与答案标签、`ApprovalCard` 提示、`.btn-danger-outline`、`.ctx-bar` warn/high 计数、`.stat-card` active/online/pending 值、`.overview-count`、`.sl-badge-run/wait`（并升至 11px）、`.sl-project-select.active`、`.sl-archived-badge`、`.sl-projects-error/.sl-project-error`、`PageShell` active nav、`ChatFeed.opt-btn`；
  - `AwaitingCard` 去掉硬编码浅色渐变，改为 `color-mix(warning 10%, var(--surface))` + 主题无关可读前景；
  - 全局 `button:disabled` opacity 对齐计划 0.55。

## Acceptance / 11 卡逐项对照

| 验收项 | 结论 | 证据 |
|---|---|---|
| 1440/768/390 五态截图 + 对照 | PASS | 15 PNG + `dom-probes.json` + 本表 |
| 1440 详情无第二条页面滚动 | PASS | 探针 `doc.scrollHeight==innerHeight==960`（1440 全部五态）|
| composer 首屏可见 1440/768/390 | PASS | detail bottom 948/967/787，awaiting-input 同值，均 ≤ 视口 |
| 1440 概览首屏 run ≥12；概览两列右栏非空 | PASS | `refresh-overview.spec.ts`（`?e2e_many=1` 17 run：12 行完全可见、行高 56px、侧栏内部滚动 772/1050）；概览探针 sidebar 400 / overview-pane 996 可见 |
| 审批入口 ≤2；唯一 primary；Esc+焦点归还 | PASS | `refresh-approval.spec.ts`（无 context-bar 审批、`.btn-approval=0`、唯一 `.btn-primary`、Esc 关且焦点回触发）；approval 探针按钮类名/primary=1/焦点=取消 |
| 品牌==1、搜索框==1（中文占位、移动端不隐藏） | PASS | `refresh-approval.spec.ts`（`.sl-brand=0`、CodeRemote=0、`input[type=search]`=1 placeholder=搜索会话（标题 / 项目 / host））；390 overview 探针 searchVisible=1，390 detail 因“列表转返回栈”隐藏侧栏（计划 390 条款）|
| 390 详情 host/cwd/上下文计量 | PASS | refresh-transcript 390 用例 + 6.2 detail 探针（contextBar 可见、host/cwd/gauge/model visible）|
| 文字+形状+颜色三通道；六词徽章统一 | PASS | refresh-overview 状态胶囊 `::before` 形态探针（8×8 圆环/三角/菱形/方点）；refresh-transcript 六徽章（用户输入/助手/工具调用/工具结果/审批/系统）与折叠工具单行 |
| 正文/meta 对比度 ≥4.5；无 <11px 长句 meta | PASS | `refresh-contrast.spec.ts` 10/10 组合 0 失败；侧栏计数徽章已 11px；剩余 10px 仅短标签/数字（nav label、sl-count） |
| 项目轴（WEB-080） | PASS | 后端：`cargo test`（protocol 1 + hostd 41 + server 20 + lib 2；含 projects 迁移幂等/UNIQUE/不可改 trigger/merge/rename/archive/list、hostd 根路径解析回退）；前端：`projects.spec.ts` 6 例（分组/筛选/重命名/归档/新建预填/project_id 透传）+ `buildProjectGroups` 单测（无 project_id 不按 cwd 猜组）|
| 性能（WEB-081） | PASS | `refresh-perf.spec.ts`（1500 事件/4× CPU/390×844：首开 render 117–154ms <200，parse 136–152ms、network 83–108ms 单独记录，DOM 1220 <4000，滚动 max 33.3–33.4ms <34）；`refresh-paged.spec.ts`（150 块窗口 + before_id=181 分页展开 380）|
| 11 卡：1/2 概览密度与右栏 | PASS | `refresh-overview.spec.ts`（4 卡/待你处理/筛选/56px 三列/≥12 run）|
| 11 卡：3/6 布局骨架与断点 | PASS | `refresh-layout.spec.ts`（1440/1024/768/390 定高双列、导航切换、内部滚动、composer 可见）|
| 11 卡：4 审批决策面 | PASS | `refresh-approval.spec.ts` + approval 探针（按钮层级/唯一 primary/参数折叠等宽/Esc+焦点）|
| 11 卡：5 详情 transcript 与徽章 | PASS | `refresh-transcript.spec.ts`（72ch 居中 178/178、meta 行时间、六徽章、折叠 24px 工具行）|
| 11 卡：7 品牌/搜索去重 | PASS | `refresh-approval.spec.ts` + 探针（单 brand、单 searchbox、无 CodeRemote）|
| 11 卡：8/9 移动端与 tab 条 | PASS | `refresh-mobile.spec.ts`（390 无单 tab 条、刷新进上下文条、底部弹层安全区/焦点/Esc、返回栈）；`dead-session.spec.ts` mobile 适配 |
| 11 卡：10 项目轴 | PASS | 见 WEB-080；`docs/protocol.md` / `docs/hostd-local-api.md` 已先行更新 |
| 11 卡：11 渲染性能 | PASS | 见 WEB-081；`reduce.test.ts` 增量缓存单测、xterm 清理 + locked install |
| Frontend plan 动效/可访问性 | PASS | `refresh-motion.spec.ts`（reduced-motion 全关）；`refresh-contrast.spec.ts`；tablist/tab/aria-selected、aria-expanded、role=menu/menuitem、role=alert、aria-live 存在 |

## ui-gate 与未执行项

- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs <page.html> --render`：**not rendered (Svelte CSR SPA)**。该脚本检查静态 HTML 页面；本应用是 Svelte 5 CSR SPA，`web/dist/index.html` 仅为挂载壳，无静态页面标记可检查。按 skill 规则将 “not rendered (…)” 记入证据而非 pass，改用 Playwright 真实渲染 + DOM 几何/对比度探针 + 15 张截图验收。
- 真机走查：按冻结 intake（F4）延后至后续批次；本批以 1440/768/390 自动化验收为准。
