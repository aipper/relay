# Quality Review — pwa-refresh

日期：2026-12-17
审查范围：`main..change/pwa-refresh` 全量（含未提交的 6.x 对比度收口），逐项检查行为、边界、测试与门禁深度。

## 结论

**QUALITY PASS**（无 HIGH/CRITICAL 缺陷；2 项已记录观察项，不阻断归档）。

- 最终树全部门禁绿：`cargo fmt --check`、`cargo clippy --all-targets --all-features`（exit 0，既有 51 warning）、`cargo test`（64 passed）、`cd web && bun run test:unit`（6 files/118）、`bun run build`、全项目 Playwright（163 passed / 32 skipped / 0 failed）、`requirements_contract.py validate` OK。
- `ws_change_check.py --strict --check-evidence --check-scope` 在最终树通过（exit 0）。

## 审查中实际发现并已修复的问题

1. **对比度不达标（已修复）**：初次自动对比度审计发现 light 主题 `.run-state` 警示/错误、`.event-badge`、`.sl-badge-*`、`.overview-count`、`AwaitingCard` 硬编码浅色渐变与 `--warning` 文本、dark 主题 active nav（`--accent` 当文本）等 <4.5。修复为基于冻结 token 的 `color-mix(..., var(--text))` 可读前景；`AwaitingCard` 改主题化背景；新增永久门禁 `refresh-contrast.spec.ts`（5 态 × light/dark，0 失败）。
2. **UI 审查（4.x）已修**：重复品牌/搜索框、审批 4 入口与多个 primary、状态仅靠圆点、SessionDetail `:global` 隐藏兄弟节点 hack、旧 `100dvh - 60 - 72` 魔法高度、tool 结果裸渲染、重复聊天全局 CSS、颜色/hover 过渡过多、单 tab 条、移动端 sidebar 直接消失与 3 个 mobile 失败（改用返回栈后全绿）、上帝 selectors 适配等。
3. **渲染性能实测（5.x）**：初版 4× CPU 下首开 render 457ms（超过 200）。通过（a）`ReduceCache` 增量 reducer + `messagesByRun $state.raw`（1500 条 reduce ~185ms→~25–34ms）、（b）`contain-intrinsic-size`/`content-visibility:auto`、（c）tool 正文按展开懒挂载与移除 `.chat-meta` 包装（DOM 2121→1220）、（d）本地时间格式化去掉每行 `toLocaleString()`、（e）ChatFeed 尾部 40 块首帧 + rAF 批量补齐，将首开 render 降到 117–154ms；滚动 max frame 稳定 33.3–33.4ms <34ms。
4. **死依赖/死样式清理**：删除 xterm 依赖（package/lock）与 `XtermTerminal.svelte`，`bun install --frozen-lockfile` 通过；删除重复全局 chat/tool CSS 与 `.detail-tabs` 残留 CSS（新出现的 unused selector 警告已清除）。

## 边界与不变量检查

- **增量 reducer**：`reduce.test.ts` 3 个新增用例覆盖追加复用旧块引用、跨边界 `tool.call`+`tool.result` 配对、选项/前缀变化回退；`tool_pair` 需 `next.request_id === current.request_id` 且非空；assistant `run.output` 合并只替换末块对象，不污染缓存；`run.output` 隐藏规则按 `runTool`/`includeOutputInEvents` 与 `optsKey` 一致。store 对 `messagesByRun` 所有写入均整表替换（`$state.raw` 安全），`loadEarlierMessages` 不发 `run_id` 之外的越权字段、`before_id` 取最小 `api_id` 且对重复 key 去重。
- **分页与窗口**：初始 150 块窗口；`handleLoadEarlier` 扩大 `visibleCount` 后保留 `progressiveCount` 与 scrollTop 锚点；`before_id` 缺失/返回空时置 `hasOlder=false` 并移除按钮；`MAX_LOADED_MESSAGES_PER_RUN=5000` 防内存无界。`after_seq` 回填沿用既有 `backfillAfterReconnect`。
- **项目轴**：`projects` 表 `UNIQUE(host_id, root_path)`；`runs.project_id` 非空 + `BEFORE UPDATE OF project_id` trigger 拒绝变更（迁移/合并期间显式 drop/recreate）；一条 `rpc.projects.ensure` 成功响应由 server 注入 `project_id/project` 后再广播/落库（`run.started` 同样先注入再持久化/广播，避免 live 客户端缺字段）；`rpc.projects.rename/archive` 由 server 本地处理，不依赖 host 在线；未知/离线 host 的 host-level RPC 返回显式 `rpc.response ok=false` 而不再静默丢失；无 cwd 猜项目路径。
- **布局/可访问性**：`100dvh` flex 壳每视口仅一个可见 `<nav>`；`.context-bar` 在 390 仍显示 host·cwd·上下文·模型；审批 modal 焦点陷阱/Esc/取消初始焦点/参数等宽折叠/唯一 primary；移动 sheet `role=dialog aria-modal` + 底部安全区；`prefers-reduced-motion` 全关 animation/transition/scroll-behavior；所有控件 `:focus-visible` 有 2px accent outline（主要组件已覆盖）。
- **安全/隐私**：无 secret/token 新增；测试 fixture 的 `?e2e_states=1` 与 `?e2e_perf=1/?e2e_paged=1` 仅在测试构建 fixture 生效，不进入生产 bundle；fixture 中仅增加 `Response.prototype.json` 耗时采样（测试 mock，仅记录时间/行数，不记录消息内容），且 `refresh-perf` 关闭 trace/video/screenshot。
- **兼容性**：项目 API 与 RPC 为预上线期同一 change 内 docs+code+tests 同步改动；未用临时兼容字段；新增事件字段（`run.started.project_id/project`）对旧客户端可忽略；未修改 `protocol` crate 握手/类型命名。

## 观察项（非阻断）

1. **性能滚动阈值余量**：4× CPU 下 300 帧程序化平滑滚动实测 max 33.3–33.4ms，阈值为 34ms；多次运行通过但余量约 0.6ms（VSync 2 帧粒度）。后续若 CI 环境噪声导致波动，应优先优化可见行 paint 而不是放宽验收值。
2. **既有未用代码**：`SessionDetail` 仍保留历史 `OutputView` 相关未用 props/import 的 Svelte 告警，以及 `LaunchPage`/`ApprovalModal` 既有 a11y 告警；均为本次变更前基线，未引入新告警（`blocksRenderer`/`detail-tabs` 相关告警已清理）。`AwaitingCard` 背景改为主题化后不再有硬编码浅色对比缺陷。
3. **运行产物**：Playwright 测试会改写 `web/playwright-report/index.html`、`web/test-results/`、`web/src/ui-version.json` 钩子（提交前已 reset/排除）；证据截图与 `dom-probes.json` 已入 `.aiws/.../evidence/shots/`。

## 审查方式说明

- 逐文件读 diff (`web/src`, `web/tests`, `server/src`, `hostd/src`, `docs/`)；对照冻结 Frontend plan 与 requirements CSV；运行/复核全部门禁结果；使用临时 Playwright 探针/对比度脚本做真实 DOM/CSS 审计（探针脚本已删除，对比度审计保留为永久 e2e `refresh-contrast.spec.ts`）。
