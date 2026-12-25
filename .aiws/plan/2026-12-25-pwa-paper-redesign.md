# Plan: pwa-paper-redesign

- Change: pwa-paper-redesign
- Req: WEB-087
- Goal: none (user-directed)
- Created: 2026-12-25

## Bindings

- `Change_ID:` pwa-paper-redesign
- `Req_ID:` WEB-087
- `Problem_ID:` none
- `Contract_Row:` WEB-087
- `Plan_File:` .aiws/plan/2026-12-25-pwa-paper-redesign.md
- `Evidence_Path:` .aiws/changes/pwa-paper-redesign/evidence/
- `Goal:` none (user-directed)

## Goal

在保留 Svelte 5 + Vite 技术栈不变的前提下，把 relay PWA 从“浅绿底 + 胶囊徽章 + 卡片套卡片”的后台风格，重构为“纸面编辑器（Paper & Ink）”视觉系统：中性暖纸面、单一深墨绿强调、清晰排版层级、克制发丝线分隔，并精修 1440 / 768 / 390 的会话概览、详情、工作台、审批、登录与设置页面，让界面好看且好用。

## Non-goals

- 不更换 Svelte 5/Vite，不引入 React/UI 组件库/CSS 框架。
- 不改 store 数据流、WS/HTTP 协议、Rust 后端、PWA manifest、既有 testid 与功能语义。
- 不新增功能或路由；不修改旧截图与无关文档；仅更新因侧栏宽度变化失效的 e2e 断言。

## Scope

- `.aiws/plan/2026-12-25-pwa-paper-redesign.md`
- `.aiws/**/pwa-paper-redesign/`
- `.aiws/requirements/requirements-issues.csv`
- `.aiws/requirements/CHANGELOG.md`
- `web/src/app.css`
- `web/src/main.ts`
- `web/index.html`
- `web/package.json`
- `web/bun.lock`
- `web/src/lib/`
- `web/tests/e2e/`
- `web/src/ui-version.json`

## Reuse

- existence: “好用”需求无法删除；现有 PWA 功能完整，但视觉系统失衡，需重做表现层。
- repository: 复用既有 `app.css` 双主题 tokens 与 class；复用 `.agents/skills/ws-frontend-design/scripts/ui-gate.mjs`、Playwright、`test:unit` 与现有 testid；复用 `PageShell`/`SessionsPage`/`SessionDetail`/`WorkbenchPanel` 组件结构，不重建路由与状态层。
- AIWS: `aiws change/task/validate` 与 `ws_change_check.py` 已覆盖流程门禁；Not applicable 额外机制。
- stdlib: CSS 自定义属性、`color-mix()`、`prefers-reduced-motion`、Svelte 模板条件类；不新增脚本。
- dependency: 仅新增 `@fontsource-variable/geist@5.3.1`、`@fontsource-variable/geist-mono@5.3.1` 自托管字体；不引入 UI 组件库或 CSS 框架。
- new: 仅新增 `WEB-087` 合同行、本 plan、Frontend plan、验收证据与截图。

## Acceptance

- `cd web && bun run test:unit` 全绿。
- `cd web && bun run build` exit 0，字体随构建产物本地打包。
- `cd web && bunx playwright test --reporter=line` 0 failed；布局宽度变化对应的刷新布局/工作台用例更新并通过。
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render` 保持既有 26 pass / 1 known fail（W8 SPA 壳 h1=0），P1/P2/P3 探针通过。
- 双主题文字对比度 ≥ 4.5（`refresh-contrast` 通过）；390 下无横向滚动、输入框 ≥16px、关键按钮触控 ≥44px。
- 截图证据：1440 明/暗、768、390 的概览/详情/工作台/登录/设置，人工对照 Frontend plan 的骨架、状态与断点并记录。
- `python3 .aiws/tools/requirements_contract.py validate`、`python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`、`aiws validate .` exit 0。

## Risks & Rollback

- 风险：全局 tokens/组件样式大改可能影响双主题对比度或 390/768 断点；由 `refresh-contrast`、`refresh-mobile`、全量 Playwright 与明暗/三视口截图覆盖；ui-gate 唯一 W8 为既有 Vite SPA 壳 h1=0 known fail。
- 风险：自托管 Geist/Geist Mono 增加本地 woff2 包体与首屏字体加载成本；字体本地打包无外链，PWA precache 可接受。
- 回滚：回滚本 change 提交即可恢复旧 `app.css`、组件样式、测试断言与 2 个字体依赖；无数据库/协议/后端变化，无数据迁移。

## Typography refinement (2026-12-25)

用户查看首版截图后反馈「不够精细，感觉文字有的大有的小」；在不改方向与骨架的前提下，第二轮把全站字号收敛到单一 12/13/14/15/16/18/24px 阶梯、所有字体栈统一到 `--font-sans`/`--font-mono`、移动输入统一 16px。第三轮按反馈「中文和英文不一致」把 `--font-sans` 改为 CJK 一体字体优先（移除 Geist sans），混合中文的 meta/时间/待办来源不再使用 mono 而改 sans + `tabular-nums`，并修正侧栏行标题列宽避免截断。见 `evidence/verify-2026-12-25.md` 第二、三轮记录。

## Plan

1. t01-plan：复核当前 1440/768/390 截图与 `web/src/app.css`/组件样式，冻结 D1–D5 与九字段 Frontend plan，并记录基线截图路径。
2. t02-tokens：在 `web/src/main.ts` 引入 fontsource Geist，重写 `web/src/app.css` 明暗 tokens、字体阶梯、按钮/输入/徽章/顶栏与基础状态；同步 `web/index.html` 主题色。
3. t03-shell：改 `PageShell.svelte`、`LoginPage.svelte`、`SessionsPage.svelte`、`SessionList.svelte`、`SettingsPage.svelte`、`LaunchPage.svelte`：统一纸面画布、收窄会话栏、统计条、顶部导航与设置表单层级。
4. t04-detail：改 `SessionDetail.svelte`、`ChatFeed.svelte`、`BlocksRenderer.svelte`、`ChatInput.svelte`、`WorkbenchPanel.svelte`、`ApprovalCard.svelte`、`ApprovalModal.svelte`、`ContextMeter.svelte`、`TodoPanel.svelte`：扁平化详情头/上下文条、开放式助手消息、下划线工作台标签与紧凑工具调用。
5. t05-mobile：处理 `web/src/lib/` 中 ≤767px 规则：390 字号、底栏导航、composer 安全区、工作台抽屉和触控 44px，确认无横向溢出。
6. t06-verify：在 `web/tests/e2e/refresh-layout.spec.ts`、`workbench.spec.ts` 更新新侧栏宽度断言（1440→320、1024→288、768→280），运行 unit、build、聚焦 Playwright、全量 Playwright、ui-gate 与明暗截图。
7. t07-review：写 `evidence/verify-2026-12-25.md`、`review/spec-review.md`、`review/quality-review.md`，更新 WEB-087 合同行与 CHANGELOG，跑合同/change/aiws 校验。
8. t08-landing：刷新 `web/src/ui-version.json`、提交实现与证据，交付关键截图与摘要。

## Decisions

- **D1 方向**：纸面编辑器（Paper & Ink）：中性暖纸面 + 墨黑文字 + 单一深墨绿强调；拒绝浅绿全屏底色、拒绝深色霓虹/玻璃拟态。
- **D2 布局**：SessionsPage 从“三张独立卡片”改为“一张共享纸面画布 + 发丝线分隔”；桌面会话栏收窄为 `clamp(288px, 25vw, 320px)`（1440→320，1024→288），768 保持 280，390 单列。工作台保持 360px 并改为无盒子下划线标签。
- **D3 字体**：`--font-sans` 采用 CJK 一体字体优先（PingFang SC / Hiragino Sans GB / Source Han Sans SC·CN / Noto Sans CJK SC / Microsoft YaHei），保证中英文由同一字体渲染、字重与字面一致；等宽仅保留 `@fontsource-variable/geist-mono` 用于代码/ID/路径；正文 14–15px，元信息 12px，移动 composer 输入 16px。
- **D4 色板**：浅色 `--bg #f3f2ed`、`--surface #fffefa`、`--surface-2 #ebe9e2`、`--text #1b1f1c`、`--text-dim #59605a`、`--accent #17694a`；深色 `--bg #101211`、`--surface #171a18`、`--surface-2 #202521`、`--text #eef0ec`、`--text-dim #a2aba3`、`--accent #2e8b68`，强调亮色 `#7bd3ab`；状态仅用绿/琥珀/红三语义色。
- **D5 边界**：不改 Svelte 5/Vite、store 数据流、协议、Rust 后端、PWA manifest；保留既有 `data-testid` 与功能行为，只更新因侧栏宽度变化失效的 e2e 断言；不引入 UI 组件库。

## Frontend plan

1. **Subject and action** — `software`：relay 是自托管远程编码 Agent 控制台，用户是需要随时查看 run 状态、发消息、审批工具调用的开发者；主行动是“看懂当前状态并完成一次发送/审批”。
2. **Direction** — 「纸面编辑器」：界面像一张安静的工作台纸面，信息靠字重、留白和发丝线分层，而不是靠满屏浅绿底、胶囊徽章和圆角卡片堆叠；目标直指“好用 + 精细”。拒绝方向 A「深色霓虹终端」（长时间阅读疲劳、H5 对比难控）；拒绝方向 B「玻璃拟态/柔和渐变」（对比浑浊、装饰抢内容、显 AI 味）。
3. **Skeleton** — Shell / 顶栏：品牌 + 主导航 + 连接状态，纯文字导航与克制指示点，视觉类型 `type`；Login：居中品牌与单一表单卡，`slot`，承担进入瞬间的安静感；Sessions 概览：统计条 + 待处理列表 + 会话栏，`diagram`，一眼看出是否需要处理；Session 详情：标题状态行 + 元信息细线 + 开放对话流 + 悬浮 composer，`use`，承担流式阅读与发送；Workbench 抽屉/侧栏：下划线标签 + 文件/Diff/终端/待办，`parts`，承担检查产物；Settings/Launch：单列分组表单，`slot`，承担低频配置。
4. **Tokens** — 颜色：`#f3f2ed` 纸面底、`#fffefa` 面板、`#1b1f1c` 墨字、`#17694a` 深墨绿强调、`#b42318` 危险；深色 `#101211` / `#171a18` / `#eef0ec` / `#2e8b68` / `#f0776c`。字体：`--font-sans` 用 CJK 一体字体栈（`PingFang SC` / `Hiragino Sans GB` / `Source Han Sans SC·CN` / `Noto Sans CJK SC` / `Noto Sans SC` / `Microsoft YaHei` 优先，不把 Latin-only 字体排在 CJK 前），中文与英文由同一字体渲染；单一阶梯 12 / 13 / 14 / 15 / 16 / 18 / 24px（2026-12-25 精修：去掉 11px；12 meta/label，13 按钮/控件，14 正文 UI，15 阅读正文/区块标题，16 详情标题，18 页面标题/品牌，24 统计大数/登录品牌；移动输入 16px），行高 1.35–1.65，标题 -0.02em；等宽仅 `Geist Mono Variable` 用于代码/ID/路径，且 `code` 1em。圆角：4 / 8 / 12 / 18px（少而分级，不再全站 16/999）。间距：4px 步进（4/8/12/16/20/24/32）。按钮：32px 常规、36px 次级、44px 移动/主行动，圆角 8px，主按钮深墨绿实心、次按钮透明发丝线。
5. **States** — hover（按钮/行变 surface-2，120ms）；focus-visible（2px accent ring + 2px offset，所有 button/input/a 可达）；disabled（opacity .45，cursor not-allowed）；loading（按钮文案切换 + `aria-busy`，骨架保留）；empty（居中短句 + 下一步按钮，无空白大卡片）；error（危险色左细线 + 文案 + 重试，不弹 alert）；success（状态点 + 文字，无感叹号）；selected 会话行（surface-2 背景 + 2px 墨绿左边线，高度 56px）；审批 primary 唯一且底部对齐。
6. **Breakpoints** — 1440：三栏，会话栏 320、工作台 360，详情对话流最大 76ch；1024：会话栏 288，工作台默认抽屉；768：会话栏 280，详情全宽可返回，触控 ≥44px；390：单列，概览统计 2×2、详情顶栏 48px、composer 固定底部且输入 16px、工作台满屏抽屉、无横向滚动。
7. **Accessibility** — 正文/背景对比 ≥4.5（浅深双主题均验），不单靠颜色传状态，状态点旁保留文字；键盘路径：跳过导航链接 → 主内容 → 会话行 → 详情 → composer；focus ring 2px 可见；图标按钮保留 aria-label；装饰 SVG `aria-hidden`；`prefers-reduced-motion` 下关闭非必要动画。
8. **Assets** — 无照片/位图；图标沿用仓库内联 SVG 并统一 1.6–1.8 stroke；仅 `@fontsource-variable/geist-mono` 本地打包（代码/终端等宽）；界面 sans 使用平台 CJK 一体字体，无外链请求、不额外打包 sans webfont。
9. **Non-goals and freeze** — 不换框架、不引入组件库、不改 store/协议/后端、不新增功能、不重做路由；用户于 2026-12-25 在对话中确认“可以按这个方向来重构一版来看看”，本 Frontend plan 随 Plan 冻结。

## Verify

1. `cd web && bun run test:unit` — 155+ passed。
2. `cd web && bun run build` — exit 0，dist 内含 woff2 字体。
3. `cd web && bunx playwright test tests/e2e/refresh-layout.spec.ts tests/e2e/workbench.spec.ts tests/e2e/refresh-overview.spec.ts tests/e2e/refresh-contrast.spec.ts tests/e2e/refresh-mobile.spec.ts --project=desktop --reporter=line` — 0 failed。
4. `cd web && bunx playwright test --reporter=line` — 全量 0 failed。
5. `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render` — 26 pass / 1 known fail（W8 h1=0）。
6. 截图 `evidence/shots/`：1440 明/暗 overview/detail/workbench/login/settings、768 detail、390 overview/detail/workbench — 人工对照字段 3/5/6。
7. `python3 .aiws/tools/requirements_contract.py validate`、`python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`、`aiws validate .` — exit 0。
8. 期望：以上命令全部 exit 0；Playwright 0 failed；ui-gate 26 pass / 1 known fail（W8 SPA 壳 h1=0）；双主题对比度 ≥4.5；390 无横向溢出且输入 ≥16px、关键触控 ≥44px。

## Evidence

- `.aiws/changes/pwa-paper-redesign/evidence/verify-2026-12-25.md`、`review/spec-review.md`、`review/quality-review.md`、`evidence/shots/`、`handoff-evidence.md`。
