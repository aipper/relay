# Handoff: pwa-refresh

> Archived: 2026-12-17T06:49:31Z

## 本次完成

- **WEB-079 / 11 卡前端产品化**
  - 审批决策面收敛：单一 primary、按钮层级 ghost/outline/danger-outline/primary、Esc + 焦点陷阱 + 初始焦点取消、参数等宽可折叠；去掉 context-bar 审批与 `.btn-approval`，审批入口 ≤2。
  - 品牌/搜索去重：删除 SessionList 内层 `sl-appbar`/CodeRemote；全局单 Relay 品牌、单搜索框（中文占位「搜索会话（标题 / 项目 / host）」）。
  - 定高 `100dvh` 双列布局：PageShell 顶栏/内容/底部导航正常流，≥769 顶栏导航、≤768 bottom-nav（每视口仅 1 个可见 nav）；SessionsPage 双列内部滚动、每视口 composer 首屏可见；删除 SessionDetail 的 mobile `:global` 隐藏 hack 与 calc 高度；TodoPanel 收进详情可折叠待办抽屉。
  - 概览密度与右栏：4 统计卡（总会话/活跃/在线主机/待处理）+「待你处理」清单；会话行 56px 三列（标题 / `.run-state[data-state]` 文字+形状+颜色胶囊 / host·tool·时间，cwd 移出列表）；`?e2e_many=1` 下 1440 首屏完整可见 12 行（内部滚动）。
  - 详情 transcript：常驻 `.context-bar`（host/cwd/run/tool/session/时间/模型下拉/上下文计量）；ChatFeed 72ch 居中；BlocksRenderer meta 行（六词徽章 用户输入/助手/工具调用/工具结果/审批/系统 + 时间）；tool pair/未配对工具结果默认折叠单行 24px；无单 tab 条，刷新收进上下文条；390 host/cwd/上下文常驻、返回栈、底部弹层安全区。
  - token/动效：全仓 transition 仅 opacity/transform；无 @keyframes；`prefers-reduced-motion` 全局关闭 animation/transition/scroll-behavior；对比度修复使用冻结 token 的 `color-mix(..., var(--text))` 派生前景，新增 `refresh-contrast.spec.ts`（5 态 × light/dark 0 失败）。
- **WEB-080 显式项目轴**
  - 协议文档先行：`docs/protocol.md`（projects 表、GET /projects、rpc.projects.ensure/rename/archive、run.started project/project_id、rpc.run.start 校验）、`docs/hostd-local-api.md`（POST /projects/ensure，git rev-parse + folder 回退）。
  - server：projects 表 `UNIQUE(host_id, root_path)`、`runs.project_id NOT NULL`、迁移回填 folder 项目、`runs_project_id_immutable` trigger、merge-on-upgrade（同事务重绑 run 并合并）、幂等 upsert/rename/archive、GET /projects 计数、离线/未知 host 显式 rpc.response 错误、run.started 的 project_id 先注入 env.data 再持久化/广播（live 客户端一致）。
  - hostd：`ResolvedProject`/`resolve_project`（canonicalize、git toplevel、remote userinfo 清洗、origin/HEAD 回退当前分支、folder 回退）、rpc.projects.ensure、rpc.run.start project_id 透传、run.started project 描述符、local API POST /projects/ensure。
  - web：ProjectRow/ProjectCounts/ProjectGroup 类型、GET /projects 刷新、host-level project RPC（omit run_id）、侧栏按项目分组（host 徽标/计数/筛选/折叠持久化/重命名 inline/归档取消归档/新建预填），`buildProjectGroups` 不按 cwd 猜项目；LaunchPage 项目提示与 startProjectId。
- **WEB-081 渲染性能**
  - `reduceToBlocksIncremental` + per-run `#blockCaches`（流式追加只 reduce 尾部，处理跨边界 tool pair 与 assistant output 合并；前缀替换/选项变更回退全量）；`messagesByRun` 改 `$state.raw` 消除 1500 条深代理开销；加载上限 5000；`api_id` 映射与 `loadEarlierMessages`（`before_id`）。
  - ChatFeed 窗口最后 150 块（首帧 40 + rAF 40/批补齐）、`加载更早` + 隐藏块数提示、before_id 分页并保持滚动位置；`.chat-row` `content-visibility:auto; contain-intrinsic-size:auto 80px`；工具卡正文懒挂载、复制图标 CSS 伪元素、移除 `.chat-meta` 包装（DOM 2121→1220）；删除 xterm 依赖与 `XtermTerminal.svelte`。
  - 新 e2e：`refresh-paged.spec.ts`（380 消息/150 窗口/before_id=181/展开 380）、`refresh-perf.spec.ts`（`?e2e_perf=1` 1500 消息/4× CPU/390×844/trace off：render 117–154ms、parse 136–152ms、network 83–108ms、DOM 1220、scroll max 33.3–33.4ms）、`refresh-contrast.spec.ts`。

## 关键决策

- 预上线期允许同一 change 内 docs+code+tests 同步修订；协议字段保持“可加字段、忽略未知字段、不改名类型”。
- 项目轴采用彻底显式模型：客户端只按 `run.project_id` 分组，迁移/合并例外在同一事务内重绑 run，运行时不可变。
- 性能判据：首开渲染 = parseEnd → 首个含 `.chat-row` 的 rAF（网络/解析单列记录）；150 块窗口内首帧 40 块渐进补齐；滚动门禁 300 帧平滑滚动最大 rAF 间隔 <34ms。
- 对比度不修改冻结的 token hex，使用 `color-mix(token N%, var(--text))` 派生可读前景色；`AwaitingCard` 主题化背景。
- ui-gate 静态 HTML 脚本不适用于 Svelte CSR SPA，记录 `not rendered (Svelte CSR SPA)`，以 Playwright 真实渲染 + DOM 探针 + 15 张截图 + 对比度审计验收。

## 协同记录

- proposal/plan/frontend-plan：`.aiws/changes/archive/2026-12-17-pwa-refresh/proposal.md`、`.aiws/plan/2026-12-17_00-30-00-pwa-refresh.md`（含冻结 `## Frontend plan`）
- review：2 files（`review/spec-review.md` SPEC PASS，`review/quality-review.md` QUALITY PASS；无 HIGH/CRITICAL）
- evidence：10 篇验证记录 + `evidence/shots/`（15 张 PNG + `dom-probes.json`）
- 需求合同：WEB-079 / WEB-080 / WEB-081 已实现并翻 DONE（Evidence: `.aiws/changes/archive/2026-12-17-pwa-refresh/evidence/verify-2026-12-17.md`）

## 验证摘要

- `cargo fmt --check` exit 0；`cargo clippy --all-targets --all-features` exit 0（既有 51 warning）；`cargo test` 64 passed。
- `cd web && bun run test:unit` 6 files / 118 passed；`bun run build` 成功（CSS 96.31 kB gzip 13.71；JS 473.69 kB gzip 93.13；precache 5 entries 558.00 KiB）。
- 全项目 Playwright：**163 passed / 32 skipped / 0 failed**（6.7m）。
- `requirements_contract.py validate` OK；`ws_change_check.py --strict --check-evidence --check-scope` exit 0（归档前最终树）。

## 观察项 / 后续建议

- 性能滚动 max frame 33.3–33.4ms 接近 34ms 阈值（4× CPU 约 2 个 vsync；余量约 0.6ms），后续建议优先优化可见行 paint，不放宽验收值。
- 既有未用 `OutputView` props 告警（SessionDetail）与既有 LaunchPage/ApprovalModal a11y 告警仍存在（非本 change 引入）。
- 下一阶段按路线图 P2：传输硬化（`protocol/src/limits.rs` 单表、identifier 校验、close codes 4401/4404/4408/4429 + host_close_reason、bounded fan-out、keepalive、host hello capabilities、token grace 双槽、payload 预算与故障/慢客户端测试），随后 P4 PWA+Web Push、P3 上下文层（P3 docs-first 可并行）。
