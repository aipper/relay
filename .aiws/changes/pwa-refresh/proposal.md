# Change Proposal: pwa-refresh

> Title: PWA 前端产品化（视觉/密度/审批 + 项目轴 + 渲染性能）
>
> Created: 2026-12-16T16:40:00Z

## Bindings

- `Change_ID:` pwa-refresh
- `Req_ID:` WEB-079
- `Problem_ID:` none
- `Contract_Row:` WEB-079, WEB-080, WEB-081
- `Plan_File:` .aiws/plan/2026-12-17_00-30-00-pwa-refresh.md
- `Evidence_Path:` .aiws/changes/pwa-refresh/evidence/
- `Change_Type:` full-stack

## 目标与非目标

**目标：**
- 按冻结 11 卡重做 PWA 前端：卡 1–9 视觉/密度/审批决策面/移动端常驻；卡 10 显式项目轴；卡 11 渲染性能。
- 落地显式 `projects` 模型：hostd 解析根路径、server 幂等落库、`runs.project_id NOT NULL` 不可改、侧栏按项目分组。
- 1500 事件会话在 4× CPU / 390×844 下首开渲染 < 200 ms、DOM < 4,000、滚动 max frame < 34 ms，并进 e2e 门禁。

**非目标：**
- P2 传输硬化（limits 单表/close code/有界 fan-out/keepalive/凭据宽限）、P3 上下文真 usage/压缩/清除事件、P4 Web Push/TLS/配对。
- 多 host 项目联动、worktree 管理、项目级配置；WASM 前端。
- 不改动既有事件/WS 包络语义；项目轴新增 API 按预上线规则同步 `docs/protocol.md`、代码与测试。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = WEB-079（视觉/密度/审批重做）+ WEB-080（项目轴）+ WEB-081（渲染性能）
- 问题修复：`Problem_ID` = none

## 现状与问题

- 实测（1440×960，14 runs / 3 hosts / 8 项目 mock）：`.sessions-layout` 1632px 溢出视口，composer 在 y≈1010 视口外；概览态列表独占 1408px；品牌 2 处（Relay/CodeRemote）、搜索框 2 个；审批 4 个入口且模态 4 按钮同色无 primary、Esc 不关；390 详情隐藏 host/cwd/上下文；桌面仍渲染 55px bottom nav。
- 项目轴缺失：`runs` 只有 `cwd` 字符串，会话按 host 分组；由 cwd 字符串归并项目不可靠。
- 性能：1500 事件会话 4× CPU / 390×844 首开 3447 ms、DOM 12,627 节点；`uiBlocks` 每变更全量 `reduceToBlocks`；无窗口化/content-visibility。
- 基线证据：`.aiws/changes/pwa-refresh/evidence/baseline-2026-12-16.md`。

## 方案概述（What changes）

- 前端按冻结 11 卡重做：审批决策面唯一化（粘滞条 + 模态、唯一 primary、Esc/焦点陷阱）；品牌/搜索去重；整页 100dvh 双列内部滚动、composer 钉列尾；概览两列 + 统计四卡 + 待办清单；状态三通道与事件徽章词表；移动端 host·cwd·上下文常驻；去掉单 tab tab 条；token/动效收敛。
- 项目轴：新增 `projects` 表与唯一 `(host_id, root_path)`；`runs.project_id NOT NULL` 不可改（`runs.cwd` 保留实际工作目录）；hostd `rpc.projects.ensure {path}` 用 `git rev-parse --show-toplevel`（非 git 回退 folder）；server 幂等落库 + `GET /projects` + `rpc.projects.rename/archive` + `rpc.run.start` 接受 `project_id`；一次性迁移既有 runs 生成 folder project 并回填；侧栏按项目分组/筛选/新建预填/重命名/归档。
- 渲染性能：`relay-store` 按 run 增量 uiBlocks 缓存；`ChatFeed` 窗口化最后 ~150 块 + 向上用 Messages API `before_id/after_seq` 分页加载更早；`content-visibility`；删除未用 `xterm` 与 `XtermTerminal.svelte`；e2e 性能门禁。
- 文档先行：先更新 `docs/protocol.md` / `docs/hostd-local-api.md` 的 projects 协议与 RPC，再改 server/hostd 代码。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `web/`（Svelte 组件/页面/store/app.css/e2e/package.json/bun.lock）
  - `server/src/`（db 迁移、/projects、WS-RPC、run.start）、`hostd/src/`（项目解析 RPC）
  - `docs/protocol.md`、`docs/hostd-local-api.md`、`docs/2026-12-16-frontend-refresh.md`、`docs/2026-12-16-relay-optimization-roadmap.md`
  - 合同：`.aiws/requirements/requirements-issues.csv`（新增 WEB-079/080/081）、`REQUIREMENTS.md`、`.aiws/requirements/CHANGELOG.md`
- 可能影响的外部接口/使用方：
  - 新增 `GET /projects`、`rpc.projects.ensure/rename/archive`、`rpc.run.start` 接受 `project_id`；`runs` 表新增 NOT NULL `project_id`（一次性迁移回填）。
  - PWA 界面/交互重做；既有 e2e 选择器按需适配但断言语义保留。

## 风险与回滚

- 风险：
  - R1 项目迁移与幂等：既有 runs 回填、hostd 解析根路径变化时合并需幂等；迁移失败可重入。
  - R2 跨端选择器与逻辑回归：UI 重做范围大，Playwright 既有 41 用例与 vitest 需保持语义；风险最高卡 4 先做。
  - R3 性能门禁口径（渲染 vs 解析）在 4× CPU 下需可复现；e2e mock 固定 1500 事件与视口。
  - R4 旧 hostd/客户端兼容：未更新 hostd 上项目轴新 API 需明确失败（能力门控/报错），不得由 cwd 猜。
- 回滚方案（必须可执行）：
  - 前端：`git checkout main -- web`。
  - 后端：`git checkout main -- server/src hostd/src docs/protocol.md docs/hostd-local-api.md`；dev 数据库重建（pre-launch 无生产数据）。
  - 整 change 未合并前直接废弃分支即可。

## 验证计划（必须可复现）

- 依据 `AI_WORKSPACE.md` 与 `REQUIREMENTS.md`：`cargo fmt --check`、`cargo clippy --all-targets --all-features`、`cargo test -p relay-server -p relay-hostd`；`cd web && bun run test:unit`、`cd web && bun run build`、`cd web && bunx playwright test`；`python3 .aiws/tools/requirements_contract.py validate`；`python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`。
- 视觉验收：1440/768/390 五态（overview/detail/approval/awaiting-input/settings）截图 + DOM 尺寸探针逐条对照 `.aiws/plan/2026-12-17_00-30-00-pwa-refresh.md` 的 Acceptance 与 11 卡；`ui-gate.mjs` 可运行则跑，不适用则记录原因。
