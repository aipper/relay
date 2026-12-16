# QUALITY 审查：change `pwa-piweb-batch2`

审查范围：hostd/server 后端改动、web 侧栏与详情头部改动、e2e/unit 覆盖、可回滚性。

## (a) 正确性 / 边界

- hostd `set_opencode_default_model_at_path`：校验 JSON 对象、模型必须在现有列表内、空值/未知/损坏配置均拒绝且不动文件/不建备份；写前备份；写后重读校验；失败恢复备份；备份名冲突加序号后缀（12 个单测覆盖）。
- `ServeManager::restart()`：先判是否有运行子进程（无 → `Ok(false)`，不启动）；有则持 `start_lock` 调 `start_now()`（新端口 + generation+1，旧子进程被 kill）；调用方（WS-RPC 分支与 local API）共享同一实现；`restart` 不重入锁（`start_now` 不自锁），无死锁。
- WS-RPC 响应形状：本轮修正为 `data.result{...}` / `data.error`（与 `docs/protocol.md` 及 `rpc.host.info` 一致）；server 只做白名单类型透传，不落库（无 run_id 的 rpc.response 不持久化）。
- 前端 `setHostDefaultModel`：并发保护（`hostModelsSwitchingById` 防重入）、失败保留旧值并 toast + 内联错误、成功即时更新 `startHostToolsById[host].default_model`（启动页与详情页共享同一模型列表状态）。
- SessionList：折叠状态复用 store（避免双份状态）；菜单动作复用既有入口（停止走既有确认弹窗，不绕过）；Esc 关闭并还原焦点；菜单/弹层 aria 属性齐全。
- 搜索去重：删除 tools-bar 重复搜索框，侧栏搜索改 `type=search` 且 `bind:sessionSearch={relay.sessionSearch}` 保证 store 过滤生效（既有 e2e 搜索用例通过）。

## (b) 测试覆盖

- e2e 新增：`model-switch.spec.ts`（模型列表渲染 + 切换 + toast + 值更新）；`sidebar.spec.ts`（双 tab 切换、host 分组计数与折叠、右键菜单跳转/Esc）。
- 既有 38 个 desktop e2e 全部保持通过（41 total）。
- 前端 mock（`tests/e2e/fixtures/app.ts`、`vite-plugin-e2e-mock.ts`）同步支持新 RPC 与两模型列表。
- 未新增 store 单测（现有 vitest 覆盖 utils/reduce，不覆盖 store 行为，沿用现状）。

## (c) 可维护性 / 风格

- 新增样式全部在组件 scoped CSS 内，沿用既有 token；未引入新依赖。
- `SessionList.svelte` 由 476 行重构为双 tab + 菜单/弹层；结构清晰但仍是单文件，符合现有组件组织方式。
- hostd 代码注释解释 "为什么"（serve 不热读配置）；日志不含模型值。

## (d) 发现并已修复的问题

1. hostd WS-RPC 成功响应字段平铺在 `data`，与 `docs/protocol.md` 的 `result` 不一致 → 已改为 `data.result`。
2. `SessionDetail.svelte` 混用 `on:click` 与 `onchange` 导致 Svelte 5 编译失败 → 改为 `on:change`。
3. 桌面行高实测 38px 未达计划 40px（±1）→ 调整 padding/min-height 后复测 40px。
4. e2e fixture 初版重复 `if (msg.type === "rpc.host.info")` 行导致语法错误 → 已修并跑通 41 例。

## 结论

**QUALITY PASS** — 无 HIGH blocker；遗留风险（旧 hostd RPC 超时、真机走查转下批）已记录。
