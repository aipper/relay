# SPEC 审查：change `pwa-piweb-batch2`

审查基线：分支 `change/pwa-piweb-batch2`（工作区实现，未提交）；对照 `REQUIREMENTS.md` WEB-078 / WEB-075、proposal、plan（含 `## Frontend plan`）、tasks。

## (a) 归属与范围

- [Info] 改动文件与 proposal/plan/design 的 scope 一致：`hostd/src/{main,local_api,opencode_serve,run_manager}.rs`、`server/src/main.rs`、`docs/protocol.md`、`docs/hostd-local-api.md`、`web/src/lib/components/{SessionList,SessionDetail}.svelte`、`web/src/lib/pages/SessionsPage.svelte`、`web/src/lib/stores/relay-store.svelte.ts`（仅模型透传）、`web/tests/e2e/{fixtures/app.ts,model-switch.spec.ts,sidebar.spec.ts}`。
- [Info] PageShell 经核对无需改动（仅 topbar/bottom nav），已在 tasks/design 记录。
- [Info] 逻辑层 diff 经独立复核：`web/src/lib/stores` +40 行全部为模型读取/切换透传；`web/src/lib/blocks` 空。

## (b) 需求对照

- WEB-078 侧栏：双 tab（localStorage 记忆）、host 分组折叠 + 运行数/待审批数、紧凑单行、桌面悬停/右键菜单 + 手机底部弹层、动作复用既有入口（跳转/刷新/停止）→ 已实现并有 `sidebar.spec.ts` 覆盖。
- WEB-078 Files tab：复用既有只读能力（文件读/搜索、git status/diff，限 run.cwd）→ 已实现（ToolsPanel 接入 Files tab）；目录树/上传下载/终端入口/变更数按 mapping 判定不做。
- WEB-078 model 下拉：选项来自 host info、切换调新 WS-RPC、写前备份+只改 model+失败恢复、回执旧/新值、失败 toast、不入 events 表 → 已实现并有 `model-switch.spec.ts` + hostd 12 个单测。
- WEB-075（详情模型切换）：实现消费 host 模型列表并写回；per-run 启动页覆盖保持不变。
- 协议 additive：新增 `rpc.host.set_default_model` 并在 `docs/protocol.md` / `docs/hostd-local-api.md` 落盘；既有事件类型/字段未改名未删除。
- 预上线无妥协检查：hostd 响应形状已统一 `data.result`（修正了初版与协议不一致）；未留 TODO/兼容垫片/客户端猜模型。

## (c) 验证完整性

- [Info] 门禁证据齐全：unit 105、build、Playwright desktop 41、cargo hostd 37 + server 13、clippy exit 0、fmt clean、requirements_contract validate OK（`evidence/verify-2026-12-16.md`）。
- [Info] 前端计划已冻结并逐条对照；截图 1440/768/390 共 8 张 + 尺寸探针（行高 40/44、tab 34、菜单项 36/44、弹层贴底、无横向溢出）。
- [Warning] `ui-gate.mjs --render` 未运行：脚本面向静态 HTML，本页为 Svelte CSR SPA；已在 evidence 写明原因并以截图+尺寸探针替代。
- [Warning] 真机走查未做：按 intake F4 冻结项转下批，evidence 已记录。

## (d) 遗留风险

- [Warning] 旧 hostd 忽略未知 RPC 时前端 `#rpcCall` 无超时会挂起；当前仅在有模型列表时展示下拉，属有限缓解；已记入 roadmap P2 传输硬化。
- [Info] `rpc.host.set_default_model` 的 WS 全链路未做活体联调（hostd 单测 + 前端 mock e2e 覆盖协议形状；本地 serve 实测见 backend-verify.md）。

## 结论

**SPEC PASS WITH NOTES** — 无 HIGH blocker；两条 Warning（ui-gate/真机走查）均按冻结约定或已给原因，可 finish。
