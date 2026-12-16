# Tasks: pwa-piweb-batch2

> Title: PWA 对齐 pi-web（侧栏整套 + 模型切换）
>
> Created: 2026-10-15T09:54:12Z

## 0. Preflight & 需求合同

- [x] 0.1 阅读并遵守 `AI_PROJECT.md` / `AI_WORKSPACE.md` / `REQUIREMENTS.md`
- [x] 0.2 `ws-req-review` → `ws-req-change`：新增 WEB-078 行 + `REQUIREMENTS.md` 条款 + CHANGELOG（已落盘 `0d0f9e2`）
- [x] 0.3 冻结 pi-web 参考版本（commit/tag），记录到 `evidence/piweb-ref.md`（已冻结 v0.12.1 / f83b1a5，见 `analysis/piweb-mapping.md` §1）

## 1. 参考对照（只读）

- [x] 1.1 拉取 pi-web 源码到 `/tmp`（不入库），通读 `SessionSidebar/SessionTree/SidebarMenu/ChatInput`（worker ses_ec0fc6093ffe1HKeSxFDJkNKXB，v0.12.1）
- [x] 1.2 输出布局映射笔记 `analysis/piweb-mapping.md`（pi-web 结构 → relay 数据/组件）

## 2. Spike：serve 配置热生效

- [x] 2.1 改本机 `opencode.json` 的 `model`，确认 serve 是否热生效；结论落盘 `evidence/serve-reload-spike.md`（已实测：不热生效，serve 只在启动读配置；配置已恢复 diff 一致）
- [x] 2.2 定策略：热生效 or hostd 重拉 serve（定为 hostd 重拉，复用 `ServeManager::start_now()` + generation 自增，老 run 保持快照模型）

## 3. 后端实现

- [x] 3.1 hostd：读模型（复用既有解析）+ 写默认模型 local API（备份+只改 `model` 字段）+ 单测（37 passed；`docs/hostd-local-api.md` 已补 `/opencode/default_model` 节）
- [x] 3.2 server：WS-RPC 透传（additive）+ `docs/protocol.md` 说明（server 1 行透传；WS-RPC 响应统一 `data.result` 形状，hostd 已对齐）
- [x] 3.3 `cargo test -p relay-hostd` / `-p relay-server` 通过；`cargo clippy --all-targets --all-features` exit 0（与基线一致）；`cargo fmt --check` clean

## 4. 前端实现

- [x] 4.1 `SessionList.svelte`：`Sessions | Files` 双 tab（localStorage `relay:sidebar-tab`）、host 分组折叠+运行/待审批计数（复用 store `hostGroupCollapsed` 持久化 + Alt 联动）、单行紧凑行（圆点+标题+摘要+右列待审批徽标/时间）、桌面悬停/右键菜单与手机底部弹层（跳转/刷新/停止）
- [x] 4.2 `ToolsPanel.svelte` 接入 Files tab（props 由 SessionsPage 传入，能力不变、只读）；SessionsPage 去掉重复的工具面板与重复搜索框；PageShell 经核对无需改动（仅 topbar/bottom nav）
- [x] 4.3 `SessionDetail.svelte` 头部模型下拉（host info 模型列表 + `rpc.host.set_default_model`；失败 toast + 内联错误；store 仅加模型透传行）
- [x] 4.4 e2e：既有搜索框语义保留（侧栏 `type=search`）；新增 `model-switch.spec.ts` 与 `sidebar.spec.ts`；Playwright desktop 41 passed

## 5. 验证（必须可复现）

- [x] 5.1 `cd web && bun run test:unit`（105 passed）；`cd web && bun run build` 成功
- [x] 5.2 Playwright desktop 41 passed；`cargo test -p relay-hostd` 37 passed；`cargo test -p relay-server` 13 passed
- [x] 5.3 逻辑层 diff 复核：`git diff --stat HEAD -- web/src/lib/stores web/src/lib/blocks` → 仅 `relay-store.svelte.ts` +40 行（模型读取/切换透传），blocks 为空

## 6. 交付与归档

- [x] 6.1 证据落盘 `evidence/`（`verify-2026-12-16.md`、`verify-before-complete.md`、`backend-verify.md`、`serve-reload-spike.md`、`shots/` 8 张截图）
- [x] 6.2 `/ws-review`（spec + quality）见 `review/spec-review.md`、`review/quality-review.md`，无 HIGH blocker
- [x] 6.3 `aiws verify-bc` 等价核对 → commit → finish → archive；WEB-078 + WEB-075 翻 DONE（证据链接 `evidence/verify-2026-12-16.md`）
