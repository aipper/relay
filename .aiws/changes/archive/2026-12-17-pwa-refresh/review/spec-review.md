# Spec Review — pwa-refresh（WEB-079 / WEB-080 / WEB-081 + 11 卡）

日期：2026-12-17
范围：`.aiws/changes/pwa-refresh` 全量提交（`main..change/pwa-refresh`，含 6.x 对比度收口与验收证据）。

## 结论

**SPEC PASS**（`finish_ready: true`，无 HIGH/CRITICAL 规格阻断项）。

- 合同行 `WEB-079, WEB-080, WEB-081` 均已交付；每条验收原文都有代码/接口/测试/证据对应。
- 任务清单 0.1–6.3 全部完成；无未勾选任务。
- 无 scope drift：改动集中在 `web/**`、`server/src/**`、`hostd/src/**`、`docs/protocol.md`、`docs/hostd-local-api.md`、`.aiws/requirements/**`、计划/证据/评审路径。
- 无 `WS:TODO`、无未填设计模板、无“客户端猜项目/猜模型”：
  - 项目归属只读 `run.project_id`，`buildProjectGroups` 明确把无 `project_id` 的 run 放入 `unassigned:<host_id>`，不按 cwd 推断（单测断言 cwd 恰好等于项目根但无 project_id 仍不归组）。
  - `run.started` 缺项目绑定直接报错且不落库；`rpc.run.start` 校验 project_id 存在/同 host/未归档/绝对 cwd 在 root_path 内。
  - 模型列表/默认模型只来自 `rpc.host.info` 与 hostd 写回，无客户端猜模型。

## 逐项验收对照

| 验收项 | 结果 | 证据 |
|---|---|---|
| WEB-079 布局/信息架构/审批/品牌搜索/移动端/对比度 | PASS | `evidence/frontend-layout-4.1-2026-12-17.md`、`frontend-overview-4.2-2026-12-17.md`、`frontend-transcript-4.3-2026-12-17.md`、`frontend-mobile-tokens-4.4-4.6-2026-12-17.md`、`visual-acceptance-2026-12-17.md`、`shots/` 15 张 PNG + `dom-probes.json` |
| WEB-080 显式项目轴 | PASS | `docs/protocol.md` / `docs/hostd-local-api.md`；`evidence/backend-projects-2026-12-17.md`；`projects.spec.ts` 6 例；`cargo test` relay-server 20 例（迁移幂等/UNIQUE/project_id 不可改/merge/rename/archive/list）与 hostd 41 例（folders/git-root/remote sanitize/非法路径拒绝）；`buildProjectGroups` 单测 |
| WEB-081 渲染性能 | PASS | `evidence/frontend-render-perf-5.1-5.5-2026-12-17.md`；`refresh-paged.spec.ts`；`refresh-perf.spec.ts`（4× CPU/390×844：render 117–154ms、DOM 1220、scroll max 33.3–33.4ms）|
| 1440/768/390 五态截图 + DOM 探针 | PASS | `evidence/visual-acceptance-2026-12-17.md` + `shots/dom-probes.json`（15 组合全部断言通过；doc 无溢出、唯一可见 nav、单 brand、搜索框唯一、composer 首屏可见）|
| 1440 详情无第二条页面滚动 | PASS | 探针 doc=1440×960 全部五态；1440 overview/detail/approval/awaiting/settings 均 `scrollHeight==960` |
| 1440 概览首屏 run ≥12 且两列右栏非空 | PASS | `refresh-overview.spec.ts`（17 run fixture 下 12 行完全可见、56px 行高、内部滚动 772/1050）；探针 overview-pane 996 可见 |
| 审批入口 ≤2 / 唯一 primary / Esc + 焦点归还 | PASS | `refresh-approval.spec.ts`（无 context-bar 审批、无 `.btn-approval`、唯一 `.btn-primary`、Esc 关后焦点回 `open-approval-detail`）；approval 探针按钮类名与焦点=取消 |
| 品牌==1 / 搜索框==1 / 中文占位 / 移动端不隐藏 | PASS（说明见下） | `refresh-approval.spec.ts` 断言 `.sl-brand=0`、CodeRemote=0、`input[type=search]`=1、placeholder=搜索会话（标题 / 项目 / host）；390 overview 探针 `searchVisible=1` |
| 390 详情 host/cwd/上下文计量 | PASS | refresh-transcript 3 例（390 上下文条常驻、无横向溢出、72ch 居中）+ 6.2 探针（context-bar host-dev/cwd/上下文/模型均可见）；`refresh-mobile.spec.ts` 390 返回栈与底部弹层安全区 |
| 状态三通道 / 六词事件徽章 / 折叠工具结果 | PASS | `refresh-overview.spec.ts` 状态胶囊 `::before` 形态探针与 56px 三列；`refresh-transcript.spec.ts` 六徽章顺序、工具卡折叠 24px、展开 JSON；`badges.test.ts` 2 例 |
| 对比度 ≥4.5 / 无 <11px 长句 meta | PASS | `refresh-contrast.spec.ts` 5 态 × light/dark 10/10 failures=0（含 `color-mix` 有效背景合成）；`visual-acceptance` 记录修复项 |
| 项目轴：DB/hostd/API/前端/迁移/合并/不可变 | PASS | 同上 WEB-080；没有客户端或服务端按 cwd 猜项目代码路径 |
| 性能：1500 事件/4× CPU/390×844 首开 <200ms、DOM <4000、滚动 <34ms；解析单列 | PASS | `refresh-perf.spec.ts` + `frontend-render-perf-5.1-5.5` 多次实测；`refresh-paged.spec.ts` 覆盖 before_id 分页与 150 块窗口 |

## 说明 / 已记录的非阻断项

1. **移动端搜索框语义**：WEB-079 文字为“搜索框 ==1（中文占位符，移动端不隐藏）”，Frontend plan 390 条为“详情态列表转 drawer/返回栈”。当前实现为：390 概览侧栏显示搜索框（`searchVisible=1`），进入详情后侧栏隐藏（返回按钮回概览），此时搜索框在 DOM 上仍唯一但不可见。按冻结 Frontend plan 解释为通过，已在此明示避免歧义。
2. **ui-gate**：`ui-gate.mjs --render` 面向静态 HTML；本应用是 Svelte CSR SPA，记录为 `not rendered (Svelte CSR SPA)`，以 Playwright 真实渲染 + 探针 + 15 张截图代替（非静默跳过）。
3. **真机**：按冻结 intake（F4）留待后续批次；本批验收范围为 1440/768/390 自动化。
4. **性能边界**：滚动 max frame 33.3–33.4ms 接近 34ms 阈值（4× CPU 下约 2 个 vsync），多次运行稳定通过；已单列为质量观察项。

## 无临时妥协 / TODO 检查

- `git diff main...HEAD -- web/src server/src hostd/src` 中无新增 `TODO`/`FIXME`/临时 shim/双读兼容；`docs/` 中既有 “MVP” 字样为历史文档标题，不属于本变更新增。
- 项目轴契约先改文档（`docs/protocol.md`, `docs/hostd-local-api.md`）再改 Rust（`server/src/db.rs`, `server/src/main.rs`, `hostd/src/{fs_git,local_api,main,run_manager}.rs`），同期更新 Rust 测试与前端。
- 冻结 Frontend plan 的 token 值未改；对比度修复以 `color-mix` 派生前景色（保留同色 role），并有自动门禁防回归。
