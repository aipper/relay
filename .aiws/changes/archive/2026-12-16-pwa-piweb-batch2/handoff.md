# Handoff: pwa-piweb-batch2

> Archived: 2026-12-16T16:17:21Z

## 本次完成

- 侧栏按 pi-web 重做：`Sessions | Files` 双 tab（`relay:sidebar-tab`）、host 分组折叠 + 运行/待审批计数（复用 store `hostGroupCollapsed`，Alt 全组联动）、单行紧凑会话行、桌面悬停/右键菜单与手机底部弹层（跳转/刷新/停止）。
- Files tab 复用既有只读 `ToolsPanel`（文件读 / 搜索 / git status+diff，限 `run.cwd`）；SessionsPage 去重重复工具面板与重复搜索框。
- 详情头部 opencode 默认模型下拉：host info 模型列表 + 新 WS-RPC `rpc.host.set_default_model`；hostd 写前备份、只改 `model` 字段、写后校验、失败恢复、重拉 serve（generation 自增）；server 不透明透传不落库。
- 文档：`docs/protocol.md`（WS-RPC 契约）、`docs/hostd-local-api.md`（`POST /opencode/default_model`）。

## 改动文件

- 后端：`hostd/src/{main,local_api,opencode_serve,run_manager}.rs`；`server/src/main.rs`。
- 前端：`web/src/lib/components/SessionList.svelte`、`web/src/lib/components/SessionDetail.svelte`、`web/src/lib/pages/SessionsPage.svelte`、`web/src/lib/stores/relay-store.svelte.ts`（仅模型透传 +40 行）。
- 测试：`web/tests/e2e/{fixtures/app.ts,model-switch.spec.ts,sidebar.spec.ts}`、`web/vite-plugin-e2e-mock.ts`。
- 文档：`docs/protocol.md`、`docs/hostd-local-api.md`；计划：`.aiws/plan/2026-10-15_17-45-00-pwa-piweb-batch2.md`（含 `## Frontend plan`）。
- 需求合同：`.aiws/requirements/requirements-issues.csv`（WEB-078 / WEB-075 → DONE）。

## 关键决策

- `06.2` 双审（spec + quality）无 HIGH；修正项：hostd WS-RPC 响应统一 `data.result`、SessionDetail 事件语法混用、桌面行高 38→40px。
- Files tab 与菜单动作全部复用既有入口（停止走既有二次确认），不新增 store 业务逻辑。
- 真机走查按 intake F4 转下批；ui-gate 静态脚本不适用于 Svelte CSR SPA，以 Playwright 截图（8 张）+ 尺寸探针替代（原因见 evidence）。

## 协同记录

- analysis: 1 file（`analysis/piweb-mapping.md`）
- patches: 0 file(s)
- review: 2 file(s)（`review/spec-review.md`、`review/quality-review.md`）
- evidence: 4 file(s) + `evidence/shots/` 8 张截图（`backend-verify.md`、`serve-reload-spike.md`、`verify-2026-12-16.md`、`verify-before-complete.md`）

## 下一步建议

- 旧 hostd 对未知 RPC 静默忽略时，前端 `#rpcCall` 无超时会挂起 → 在 roadmap P2（传输硬化 / limits 表）补 RPC 超时或能力门控。
- 侧栏视觉/密度/审批与 project 轴重做见 `docs/2026-12-16-relay-optimization-roadmap.md`（P1 `pwa-refresh`）。
- 工作树仍有与本次无关的 247 个 deleted / 54 个 untracked（.opencode/.pi/.agents/.omo 等），留待 P0 清理单独提交。

## 绑定

- Change_ID: pwa-piweb-batch2
- Req_ID: WEB-078, WEB-075
- Problem_ID: none
