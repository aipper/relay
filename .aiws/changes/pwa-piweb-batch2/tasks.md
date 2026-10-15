# Tasks: pwa-piweb-batch2

> Title: PWA 对齐 pi-web（侧栏整套 + 模型切换）
>
> Created: 2026-10-15T09:54:12Z

## 0. Preflight & 需求合同

- [ ] 0.1 阅读并遵守 `AI_PROJECT.md` / `AI_WORKSPACE.md` / `REQUIREMENTS.md`
- [ ] 0.2 `ws-req-review` → `ws-req-change`：新增 WEB-078 行 + `REQUIREMENTS.md` 条款 + CHANGELOG（前置门禁，未完成不得进 dev）
- [ ] 0.3 冻结 pi-web 参考版本（commit/tag），记录到 `evidence/piweb-ref.md`

## 1. 参考对照（只读）

- [ ] 1.1 拉取 pi-web 源码到 `/tmp`（不入库），通读 `SessionSidebar/SessionTree/SidebarMenu/ChatInput`
- [ ] 1.2 输出布局映射笔记 `analysis/piweb-mapping.md`（pi-web 结构 → relay 数据/组件）

## 2. Spike：serve 配置热生效

- [ ] 2.1 改本机 `opencode.json` 的 `model`，确认 serve 是否热生效；结论落盘 `evidence/serve-reload-spike.md`
- [ ] 2.2 定策略：热生效 or hostd 重拉 serve

## 3. 后端实现

- [ ] 3.1 hostd：读模型（复用既有解析）+ 写默认模型 local API（备份+只改 `model` 字段）+ 单测
- [ ] 3.2 server：WS-RPC 透传（additive）+ `docs/protocol.md` 说明
- [ ] 3.3 `cargo test -p relay-hostd` 通过；`cargo clippy` 无新增失败

## 4. 前端实现

- [ ] 4.1 `SessionList.svelte`：双 tab、分组折叠+计数、紧凑行、菜单/底部弹层（仅模板+样式+既有 store 字段）
- [ ] 4.2 `ToolsPanel.svelte` 接入 Files tab；`PageShell.svelte` 必要适配
- [ ] 4.3 `SessionDetail.svelte` 头部模型下拉（消费 host info + 新 RPC）
- [ ] 4.4 e2e：选择器适配 + 新增模型切换用例

## 5. 验证（必须可复现）

- [ ] 5.1 `cd web && bun run test:unit` 通过；`cd web && bun run build` 成功
- [ ] 5.2 Playwright desktop 零失败；`cargo test -p relay-hostd` 通过
- [ ] 5.3 逻辑层 diff 复核（模型透传行除外为空）

## 6. 交付与归档

- [ ] 6.1 证据落盘 `evidence/`（对照笔记、spike、verify 报告）
- [ ] 6.2 `/ws-review`（spec + quality），无 HIGH blocker
- [ ] 6.3 `aiws verify-bc` → commit → finish → archive；WEB-078 + WEB-075 翻 DONE
