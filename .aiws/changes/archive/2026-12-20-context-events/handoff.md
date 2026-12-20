# Handoff — context-events（P3 第二步：Context 状态快照与压缩事件 + 真实上下文仪表）

- 状态：**已归档 / 自动化验收通过**；`change/context-events` ff 合并到本地 `main`（未 push）；实现提交 `2015ba2`（uiVersion bump `56a1735`），归档前 `main` 已含 docs-first `ad1cddd` 与规划 `2843fd8`。
- 需求：`SRV-005`（protocol/hostd/server context-events）+ `WEB-083`（PWA 真实上下文仪表与压缩历史）；归档后由单独提交翻 `Impl_Status=DONE`，Evidence 指向 `.aiws/changes/archive/2026-12-20-context-events/evidence/verify-2026-12-20.md`。
- 交付：
  - 协议/限额：`run.context` 四态联合快照（report/estimate/percentage/unknown，字段必填禁止矩阵、`captured_at`、model≤256B、categories≤64/名称≤80B、`categories_omitted`、closed-set unknown reason）、`run.compaction`（trigger + 可选 before/after/turns 缺失省略）、`RELAY_LIMITS` context 常量与 8 KiB 归一化顺序、事实指纹去重；共享校验/归一化/指纹 helper 与 8 项单测。
  - hostd：从 OpenCode serve legacy/v2 context 真实采集 usage，`estimate = input + cache_read + cache_creation`（不含 output、不本地字符估算），window 仅已知上限携带；compaction started/ended/legacy 收口为 `run.compaction` + unknown after_compaction；model_changed/new_run/after_clear/unsupported/extraction_failed 按 closed-set 去重降级；turn 终态/退出前 settle；日志仅聚合计数无 raw usage/transcript/token。
  - server：落库/广播前二次 strict validate，坏事件不落库不广播仅聚合计数并推进 ack/spool 不打断输出/工具/终态；per-run fingerprint 去重（忽略 captured_at/省略 0 omitted）；Thread Messages visible kinds 与 WS 投影 `run.context`/`run.compaction`；不估算/不改写数值。
  - web：删除 `uiBlocks.length` 假仪表；`context.ts` + `ContextMeter.svelte` 四态仪表（分类明细/自动压缩阈值/percentage >100 文本不截断/progressbar/status/details 语义）、Thread 顶部活动或最新 Run 解析、clear/compaction/model_changed 清旧值、旧 Run 历史保留、WS 实时映射与 seq 去重；`BlocksRenderer` 增加 compaction 与 context 历史系统块；既有测试适配。
  - 测试/证据：Rust workspace **168 passed**（protocol 38 / hostd 61 / server 68 / cli 1）；web vitest **9 files / 146 tests**；vite build 成功；Playwright 全项目 **211 passed / 68 skipped / 0 failed**（desktop/tablet/mobile，约 9.5m）；1440/768/390 截图 30 张 + dark/light DOM/对比度/A11y 探针（`evidence/shots/`）；`requirements_contract.py validate` OK；`ws_change_check.py --strict --check-evidence --check-scope` exit 0（归档后复验）。
- 未运行 / 后续：
  1. 真实 OpenCode provider 真机/部署环境 smoke 仍是 thread-model 背景未完成项（本 change 不新增真机承诺）；部署时需同批重建/安装 `relay-server`、`relay-hostd` 与 web dist。
  2. `cargo clippy --all-targets --all-features` 仓库既有 dead_code/style warnings 未清理（exit 0/0 error；本 change 新增 warning 已清零）。
  3. `ui-gate.mjs` 不适用原因已在 frontend evidence 记录（既有 Svelte PWA tokens 组件，无独立 HTML/CSS/hex/新依赖，以 Playwright 三视口探针替代）。
- 关键文件：`protocol/src/context_events.rs`、`protocol/src/limits.rs`、`hostd/src/{context_report.rs,opencode_serve.rs,run_manager.rs}`、`server/src/{main.rs,db.rs,transport.rs}`、`web/src/lib/context.ts`、`web/src/lib/components/{ContextMeter.svelte,BlocksRenderer.svelte,SessionDetail.svelte}`、`web/src/lib/stores/relay-store.svelte.ts`、`web/tests/e2e/{context-events.spec.ts,fixtures/app.ts}`、`docs/{protocol.md,hostd-local-api.md}`。
