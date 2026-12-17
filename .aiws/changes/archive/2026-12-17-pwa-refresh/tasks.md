# Tasks: pwa-refresh

> Title: PWA 前端产品化（视觉/密度/审批 + 项目轴 + 渲染性能）
>
> Created: 2026-12-16T16:40:00Z

## 0. Preflight

- [x] 0.1 阅读 `AI_PROJECT.md` / `AI_WORKSPACE.md` / `REQUIREMENTS.md`；P0 工作树清理已完成（`6a972d2`/`2315668`），分支 `change/pwa-refresh` 自 main 切出
- [x] 0.2 基线数字落盘 `.aiws/changes/pwa-refresh/evidence/baseline-2026-12-16.md`（布局溢出/composer 位置/审批入口/性能 3447ms·12627 节点/既有门禁基线）
- [x] 0.3 本 change 内更新真值文件后，将 `.ws-change.json` 的 base_truth_files 对齐当前 REQUIREMENTS.md（同一提交）

## 1. 需求合同与计划冻结

- [x] 1.1 REQUIREMENTS.md 新增 WEB-079/080/081 条款 + requirements-issues.csv 三行 READY/TODO + CHANGELOG 2026-12-16 节
- [x] 1.2 写 `.aiws/plan/2026-12-17_00-30-00-pwa-refresh.md`，冻结 `## Frontend plan`（9 卡 + 项目轴 + 渲染性能，11 卡）
- [x] 1.3 `python3 .aiws/tools/requirements_contract.py validate` → OK；`ws_change_check.py --strict --check-evidence --check-scope` 通过

## 2. 后端：项目轴（卡 10，WEB-080）

- [x] 2.1 先改文档：`docs/protocol.md`（projects 模型、GET /projects、rpc.projects.ensure/rename/archive、rpc.run.start project_id、run.started.project/project_id）与 `docs/hostd-local-api.md`（ensure 解析规则 + 本地 POST /projects/ensure）
- [x] 2.2 server：`server/src/db.rs` 新增 `projects` 表（唯一 `(host_id, root_path)`）、`runs.project_id NOT NULL` 迁移与存量回填 + 不可改触发器；`GET /projects` 列表/筛选/计数；WS-RPC 幂等 upsert/rename/archive；`rpc.run.start` 绑定 project（显式 project_id 校验 host/归档/cwd；缺省由 hostd run.started.project upsert 补齐；未知/离线 host 回错）
- [x] 2.3 hostd：`fs_git::resolve_project` 用 `git rev-parse --show-toplevel` 求根（非 git 回退 folder，canonical root/name/kind/remote/default_branch、remote URL 脱敏）；WS `rpc.projects.ensure` + 本地 `POST /projects/ensure`；capabilities 增补；`run.started` 全部路径携带 `project` 并在收到 server project_id 时回显；`rpc.run.start`/本地 `/runs` 适配
- [x] 2.4 单测（迁移幂等/唯一键/不可改 project_id/合并重绑/解析回退/未知 host 报错/run.start 校验）→ `cargo test -p relay-server -p relay-hostd`（hostd 41 passed、server 20 passed）、`cargo clippy --all-targets --all-features`（exit 0）、`cargo fmt --check` 通过；记录见 `evidence/backend-projects-2026-12-17.md`

## 3. 前端：审批决策面 + 品牌搜索去重 + 项目轴（卡 4/7/10）

- [x] 3.1 卡 4 审批决策面：入口 ≤2（粘滞条 + 模态）；唯一 primary 同意、拒绝 outline、中止运行 danger-outline、取消 ghost；参数区等宽可折叠；`EXEC`→「执行」；Esc/遮罩关闭 + 焦点陷阱/焦点归还；删除 context bar 与 mobile-action-bar 审批按钮；transcript 审批块降级为 `.perm-event` 无决策入口（模态头部去重复关闭；按钮层 `btn-primary/btn-outline/btn-ghost/btn-danger-outline`；`onAbortRun` 走 `run.stop`）→ `refresh-approval.spec.ts` 2 passed
- [x] 3.2 卡 7 去重：删除 SessionList 内层 `sl-appbar`（CodeRemote/Agent Live/独立刷新）与其 CSS；单搜索框 `搜索会话（标题 / 项目 / host）`（移动端不隐藏）；store 搜索补 host_id/display_name 匹配；品牌出现次数 == 1 → `refresh-approval.spec.ts` 断言 + app.spec 搜索用例通过
- [x] 3.3 卡 10 前端项目轴：store 接 `GET /projects` 与 `rpc.projects.ensure/rename/archive`（新增 `refreshProjects`、`ensureProject`、`renameProject`、`archiveProject`、项目筛选/折叠、`prepareNewSessionInProject`、`startRun` 先 ensure 并携带 `project_id`）；侧栏按显式 `project_id` 分组（最近活跃降序、host 徽标、项目筛选 chip、项目菜单：新建会话/重命名/归档/取消归档，归档保留 run 历史且列表仍展示）；`buildProjectGroups` 单测明确「绝不按 cwd 猜项目」；`run.started` 广播带 server 注入的 `project_id`；「在此项目新建会话」预填 host+cwd+项目提示；`dead-session` 重建保留原 run 的 host/cwd/project
- [x] 3.4 `cd web && bun run test:unit`（5 files / 111 passed，新增 buildProjectGroups 2 例）与直接 vite build 通过（CSS 91.49 kB / gzip 13.22 kB，JS 447.86 kB / gzip 88.39 kB）；更新 `app.spec.ts` 主机徽标断言与 `sidebar.spec.ts` 项目分组折叠断言并新增 `projects.spec.ts`（6 例：排序/host 徽标/筛选/菜单 Esc 焦点归还+重命名/归档取消归档保留历史/预填启动 project_id/手动 cwd ensure）；desktop 与 tablet 全通过；全量 147 例 143 passed，4 项均为 mobile 侧既有布局/验收约束（详见 `evidence/frontend-projects-2026-12-17.md`）

## 4. 前端：布局/密度/状态/移动常驻（卡 1/2/3/5/6/8/9，WEB-079）

- [x] 4.1 布局骨架（卡 3/6）：PageShell 改为 `100dvh` 定高 flex 壳（topbar / page-content / bottom-nav 正常流，不再 fixed 叠加）；SessionsPage 定高双列 `grid-template-rows:minmax(0,1fr)`，侧栏 `400px`（1440）/`clamp(300px,30vw,360px)`（1024）/`280px`（768）与主列各自内部滚动，composer 钉列尾；topbar 右侧导航 ≥769 显示、bottom-nav 仅 ≤768 显示；页面 padding 收到 `--s-1..--s-8` 4px 体系；移除 SessionDetail 的 mobile 全局隐藏/负 margin hack；TodoPanel 收进详情列可折叠 `待办` 抽屉；`refresh-layout.spec.ts` 覆盖 1440/1024/768/390
- [x] 4.2 概览密度与右栏（卡 1/2）：概览双列 `400px / minmax(0,1fr)`（1024 clamp / 768 280px 由 4.1 骨架承接）；会话行改为 56px 三列（标题 / 统一 `.run-state[data-state]` 文字+形状+颜色胶囊 / meta `host · tool · 相对时间`，`cwd` 移出列表，选中态左侧 3px accent rail）；侧栏头 tab+`+ New Session` 合并一行、项目组头/行距压缩；概览右栏 = 工具条 + 统计四卡（总会话/活跃/在线主机/待处理）+「待你处理」清单（仅 awaiting_approval/awaiting_input，空整块不渲染，点击进入会话）；移动概览保留四卡与工具条；新增 `refresh-overview.spec.ts`（3 例，含 `?e2e_many=1` 17 run 下首屏完整可见 12 行 + 侧栏内部滚动）
- [x] 4.3 详情 transcript 与事件徽章（卡 3/5）：SessionDetail 头部收敛为标题行+动作行，下方新增常驻 `.context-bar`（host 在线点+host_id/名称、cwd、run、tool、opencode session、活跃时间、模型下拉、`.ctx-bar` 上下文计量；桌面与 ≤767 均显示，390 实测 366×67 无溢出）；ChatFeed 新增 `.feed-column` `max-width:72ch;margin:0 auto` 居中（1440 实测列宽 641px、左右留白各 178px）；BlocksRenderer 重写气泡为「meta 行（`event-badge` + `chat-time`）+ 气泡」并移除裸 `.chat-ts`；新增 `blocks/badges.ts` 统一六词徽章（用户输入/助手/工具调用/工具结果/审批/系统）与单测；tool_pair / 未配对 tool.call/result 全部用默认折叠 `<details class="tool-card">` 单行摘要（24px 高，点击展开 JSON/详情，正文不再裸渲染 provider 行）；fixture 补默认用户消息；新增 `refresh-transcript.spec.ts` 3 例（含 390 上下文条常驻、徽章 6 项、折叠单行）
- [x] 4.4 移动端与 tab 条（卡 8/9）：390 详情常驻 host·cwd 与上下文计量条；删除 SessionDetail 唯一 tab 的 `.detail-tabs`（事件 + 刷新），刷新收进 `.context-bar`（`button.ctx-refresh`）；`.sl-menu.sheet` 全宽贴底、`max-height:calc(100dvh - 24px)` 内部滚动 + `env(safe-area-inset-bottom)`；移动端 `.ctx-bar flex:1 1 auto`；`dead-session.spec.ts` 适配移动端返回栈（详情打开时先点返回再选中 stale 行）；新增 `refresh-mobile.spec.ts` 2 例（390 上下文/无 tab/返回、弹层 dialog/aria-modal/Cancel 初始焦点/Esc 归还焦点）
- [x] 4.5 token 收敛与动效：全仓 transition 仅保留 opacity/transform（颜色/背景/边框/阴影/filter/width 过渡删除，保留项统一 `var(--t-fast,120ms)`）；无 `@keyframes`；`app.css` 删除重复全局 chat/tool 死样式；`prefers-reduced-motion` 覆盖 `*, *::before, *::after` 关闭 animation/transition/scroll-behavior；新增 `refresh-motion.spec.ts` 1 例
- [x] 4.6 `cd web && bun run test:unit`（6 files / 115 passed）+ `cd web && bun run build` 通过（vite build 直接执行：CSS 93.86 kB / gzip 13.47，JS 462.02 kB / gzip 90.78，PWA precache 5 entries）；desktop Playwright 62 passed

## 5. 前端：渲染性能（卡 11，WEB-081）

- [x] 5.1 `web/src/lib/stores/relay-store.svelte.ts` + `blocks/reduce.ts`：`reduceToBlocksIncremental` 按 run 缓存 `ReduceCache`（追加只 reduce 尾部，处理跨边界 tool.call→tool.result 配对与 assistant run.output 合并；前缀替换/选项变化回退全量）；store `#blockCaches` Map 缓存、`messagesByRun` 改 `$state.raw`、上限 5000、`api_id` 映射、`hasOlder/loadingEarlier` 状态、`loadEarlierMessages` before_id 分页；reduce 单测 3 例
- [x] 5.2 `ChatFeed.svelte`：窗口最后 150 块（首帧 40 块 + rAF 40/批补齐）；顶部 `.earlier-bar`「加载更早」+ 剩余块数提示；`handleLoadEarlier` 调 Messages API `before_id` 分页并保持滚动位置；SessionDetail/SessionsPage 透传 props；新增 `refresh-paged.spec.ts`（380 条 fixture，初始 150 行 + before_id=181 + 展开 380 行）
- [x] 5.3 `.chat-row` 加 `content-visibility:auto; contain-intrinsic-size:auto 80px`；tool card 正文按展开态懒挂载、复制图标改 CSS 伪元素、移除 `.chat-meta` 包装（DOM 2121→1220）；删除 `web/package.json`/`bun.lock` 的 xterm 依赖与无引用 `XtermTerminal.svelte`；`bun install --frozen-lockfile` 通过
- [x] 5.4 新增 `refresh-perf.spec.ts`（`?e2e_perf=1` 1500 消息 / CDP 4× CPU / 390×844 / trace off）：首开 render 117–154 ms（<200）、解析与网络分别记录（parse 136–152 ms、network 83–108 ms）、DOM 1220（<4000）、scroll max frame 33.3–33.4 ms（<34）；fixture 记录 parse/fetch 时间与请求日志
- [x] 5.5 `cd web && bun run test:unit`（6 files / 118 passed）+ `cd web && bun run build` 通过（CSS 94.96 kB / gzip 13.63，JS 473.69 kB / gzip 93.13）；desktop Playwright 64 passed

## 6. 验证与交付

- [x] 6.1 全门禁：`cargo fmt --check` exit 0；`cargo clippy --all-targets --all-features` exit 0（既有 51 warning）；`cargo test` 64 passed；`cd web && bun run test:unit` 6 files/118 passed；`bun run build` 成功（CSS 96.31 kB / gzip 13.71、JS 473.69 kB / gzip 93.13）；全项目 Playwright 163 passed / 32 skipped / 0 failed（6.7m）；`requirements_contract.py validate` OK
- [x] 6.2 视觉验收：15 张截图（1440/768/390 × overview/detail/approval/awaiting-input/settings）+ `shots/dom-probes.json` 15 组合断言通过；5 态 × light/dark 对比度审计 0 失败并固化为 `refresh-contrast.spec.ts`；对照 Acceptance 与 11 卡见 `evidence/visual-acceptance-2026-12-17.md`；ui-gate 不适用原因（Svelte CSR SPA not rendered）已记录
- [x] 6.3 已写 `review/spec-review.md`（SPEC PASS，finish_ready=true）与 `review/quality-review.md`（QUALITY PASS）及 `evidence/verify-2026-12-17.md`；`ws_change_check.py --strict --check-evidence --check-scope` 通过；提交并推进
