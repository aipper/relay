# Tasks: context-events

> Title: Context 状态快照与压缩事件 + PWA 真实上下文仪表（ADR 0012–0013）
>
> Created: 2026-12-20T11:34:17Z

## 0. Preflight

- [x] 0.1 阅读 `GLOSSARY.md`、`docs/adr/0012-context-events-and-host-reporting.md`、`0013-context-validation-and-degradation.md`、路线图 P3 第 2 节、现有 protocol/hostd/server/web context 相关实现；确认 worktree 基线并从 `main` 切 `change/context-events`
- [x] 0.2 基线数字落盘 `.aiws/changes/context-events/evidence/baseline-2026-12-20.md`
- [x] 0.3 SRV-005/WEB-083 合同行、`REQUIREMENTS.md`、`CHANGELOG.md`、`GLOSSARY.md`、proposal/tasks/plan（含冻结 `## Frontend plan`）落盘

## 1. 文档先行（协议设计）

- [x] 1.1 先改 `docs/protocol.md`：`run.context` 四态联合快照（字段/必填禁止矩阵、`captured_at`、`model` 256B、`categories` 64/名称 80B、`categories_omitted`、unknown closed-set reason、事实相同去重）、`run.compaction`（trigger、可选 before/after/turns 缺失省略）、`RELAY_LIMITS` context 常量与 8 KiB 顺序、Thread Messages visible kinds、server 二次校验/坏事件消费/去重语义
- [x] 1.2 更新 `docs/hostd-local-api.md`：OpenCode serve usage/context 提取与 `estimate=input+cache_read+cache_creation` 口径、window 来源、report/percentage 权威值、compaction 开始/结束收口与触发映射、模型切换/clear/new_run/unsupported/extraction_failed 降级去重、UTF-8 安全截断/日志聚合、无新本地 API 端点

## 2. protocol 共享契约

- [ ] 2.1 `protocol/src/limits.rs`：新增 `context_model_max_bytes = 256`、`context_categories_max = 64`、`context_category_name_max_bytes = 80`（含 pin 测试与文档一致）
- [ ] 2.2 `protocol/src` 新增/导出 `RunContextData`（四态联合/状态必填禁止字段/`captured_at`/`unknown reason` closed set/`RunContextCategory`/`categories_omitted`）、`RunCompactionData`（trigger + 可选字段）；共享校验/UTF-8 安全截断/归一化/8 KiB 降级/事实指纹（忽略 captured_at）helper
- [ ] 2.3 protocol 单测：状态校验矩阵、数值非负有限整数/`window_tokens>0`/percent 不截断可 >100、unknown 剔除数值、categories 尾部丢弃计数与 UTF-8 截断、compaction 可选字段缺失不补 0、round-trip、limits pin；`cargo test -p relay-protocol`、`cargo fmt --check`、`cargo clippy --all-targets --all-features` 全绿

## 3. hostd OpenCode 采集与状态机

- [ ] 3.1 `hostd/src/opencode_serve.rs`/`run_manager.rs`：从最新主线程 assistant 响应 usage 提取 `estimate`（`input + cache.read + cache.write`→`input + cache_read + cache_creation`，非累计账单），`window_tokens` 仅模型上下文上限已知时携带；支持权威 `report`/`percentage` 透传（percentage 不截断）
- [ ] 3.2 compaction/模型切换/生命周期降级：映射 compaction started/ended 为 `run.compaction`（`auto`→auto、manual→provider_command；可选字段缺失省略，turn 终态前收口未结束项）并发 `unknown after_compaction`；模型切换发 `unknown model_changed`；新 Run `new_run`；clear 创建的 Run 在 `run.context_cleared` 后 `after_clear`；不支持 `unsupported`、提取失败/坏字段/重启 `extraction_failed`；同 reason 去重直到新合法快照
- [ ] 3.3 hostd 单测：真实/伪造 usage 映射、无 window 省略、categories 超限/UTF-8 截断、provider 重启、各种 unknown reason 去重、compaction 终态前收口、不本地字符估算、日志仅聚合计数不含原始 usage/transcript/token；`cargo test -p relay-hostd` 全绿

## 4. server 校验、去重与投影

- [ ] 4.1 `server/src/main.rs`（及所需 helper）：事件落库/广播前按共享 schema 二次校验，坏 `run.context`/`run.compaction` 不持久化不广播、仅聚合计数并作为已消费推进 ack/spool，不打断后续输出/工具事件/Run 终态；不估算/不改写 host 数值
- [ ] 4.2 per-run 去重：事实相同 `run.context`（忽略 `captured_at`、省略/0 `categories_omitted` 等价）不重复落库/广播；Thread Messages `GET /threads/:id/messages` 与 WS 投影暴露 `run.context`/`run.compaction`；修复任何 visible kinds/查询过滤
- [ ] 4.3 server 集成测试：坏事件丢弃且后续输出/工具/终态正常、ack 正常、重复快照去重、Thread Messages 分页/投影包含新事件、WS 广播、compaction 不破坏状态机；`cargo test -p relay-server` 全绿

## 5. web 数据层与真实仪表

- [ ] 5.1 新增 context helper/types（四态解析、token/percent 格式化含 >100 文本不截断、Thread 当前活动或最新 Run 解析、unknown 清除旧值、compaction 本地化/省略字段），补 vitest
- [ ] 5.2 `relay-store`/`blocks/types.ts`/`reduce.ts` 映射 `run.context`/`run.compaction`（保留 run_id/系统块排序与去重），`run.context_cleared` 复位 unknown
- [ ] 5.3 `SessionDetail.svelte` 删除 `uiBlocks.length` 假仪表并接入真实上下文仪表组件（四态、分类明细、自动压缩阈值、percentage 条形视觉截断、unknown 待上报/未知+reason、aria/progressbar/status）；`BlocksRenderer.svelte` 增加 `run.compaction` 系统块“上下文已压缩”
- [ ] 5.4 三视口响应式与 dark/light 样式按冻结 `## Frontend plan` 实现，不新增 hex/依赖、不横向溢出、对比度/A11y 合规

## 6. web fixture、单测与 e2e

- [ ] 6.1 更新 `web/tests/e2e/fixtures/app.ts` 与 mock（`vite-plugin-e2e-mock.ts`/`relay-mock-server.ts` 如需）支持 `run.context`/`run.compaction` 历史与 WS 实时/去重、compaction/clear/model_changed 场景与故障注入
- [ ] 6.2 vitest 覆盖 context 格式化/四态/选择/unknown/compaction/去重/store 映射；适配旧假仪表相关测试断言
- [ ] 6.3 Playwright desktop/tablet/mobile：report/estimate/percentage>100/unknown 四态、compaction 后 unknown、clear 复位、旧 Run 历史保留、WS 新事件与去重、既有全项目回归
- [ ] 6.4 生成 1440/768/390 四态/compaction/clear/unknown 截图与 DOM/对比度/A11y 探针（含 dark，注明 `ui-gate.mjs` 不适用）

## 7. 验证、评审与交付

- [ ] 7.1 全门禁：`cargo fmt --all -- --check`、`cargo clippy --all-targets --all-features`、`cargo test --workspace`、`cd web && node node_modules/vitest/vitest.mjs run`、`node node_modules/vite/bin/vite.js build`、Playwright 全项目、`requirements_contract.py validate`、`ws_change_check.py --strict --check-evidence --check-scope`
- [ ] 7.2 写 `evidence/backend-context-events-2026-12-20.md`、`evidence/frontend-context-events-2026-12-20.md`、`evidence/verify-2026-12-20.md`、`review/spec-review.md`、`review/quality-review.md`
- [ ] 7.3 提交、ff 合并 `main`、归档并翻 SRV-005/WEB-083 DONE；确认 docs-first 同步、假仪表清理、无 hex/新依赖遗留
