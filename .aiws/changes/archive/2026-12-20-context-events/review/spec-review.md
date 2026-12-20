# Spec Review — context-events（SRV-005 / WEB-083）

## 结论

**SPEC PASS WITH NOTES**（无 HIGH 阻断）

## 对照

- **需求来源与绑定**：proposal `Contract_Row: SRV-005, WEB-083`；`REQUIREMENTS.md` 446–460 行定义 SRV-005 / WEB-083；`.aiws/requirements/requirements-issues.csv` 行 62/63 归档时翻 DONE；`CHANGELOG.md` 记录 2026-12-20；计划 `.aiws/plan/2026-12-20_11-34-17-context-events.md` 含冻结 `## Frontend plan`；docs-first 提交 `ad1cddd`。
- **协议/限额**：`protocol/src/context_events.rs` 与 `limits.rs` 完整实现 `run.context` 四态必填/禁止字段矩阵、`captured_at`、model ≤256B、categories ≤64/名称 ≤80B、`categories_omitted`、unknown closed set、`run.compaction` trigger 与缺失省略、8 KiB 顺序归一化（UTF-8 截断 → 类别丢尾计数 → pop 类别 → 仍超限降级 extraction_failed）、事实指纹忽略 captured_at/省略 0 categories_omitted/deferred 缺省与 false；pin 测试覆盖；与 `docs/protocol.md` 一致。
- **hostd**：OpenCode 真实 usage 采集映射 `input + cache_read + cache_creation`（不含 output、不本地字符估算），window 仅已知上限携带；compaction started/ended/legacy 收口到 `run.compaction` + unknown after_compaction，model_changed/new_run/after_clear/unsupported/extraction_failed 按 closed-set 去重降级；turn 终态/退出前 settle；日志仅聚合计数；与 `docs/hostd-local-api.md` Context reporting 一致；无新本地 API 端点。
- **server**：二次 strict validate 在落库/广播前执行；坏事件仅聚合计数、推进 ack/spool、不打断后续输出/工具/终态；per-run fingerprint 去重忽略 captured_at；不估算/不改写数值；Thread Messages visible kinds 与 WS 投影均包含新事件；`host_context_events_are_validated_deduped_projected_and_acked` 覆盖有效/坏/重复/compaction/投影/ack。
- **web**：删除 `uiBlocks.length` 假仪表；四态仪表与归类、阈值、百分比>100 文本不截断、unknown 待上报/未知+reason 不用 alert 不沿用旧值、compaction 系统块缺失字段不显示 0、clear 复位并保留旧 Run 历史；Thread 顶部活动/最新 Run 选择与 WS 实时/去重；三视口截图与 dark/light DOM/对比度/A11y 探针全通过；无新依赖/hex；`ui-gate.mjs` 不适用说明已记入 frontend evidence。
- **测试/治理**：Rust workspace 168 passed；vitest 146 passed；vite build 成功；Playwright 全项目 211 passed / 68 skipped / 0 failed；`requirements_contract.py validate` OK；`ws_change_check.py --strict --check-evidence --check-scope` exit 0（归档后复验）。

## 逐条偏差 / 说明

1. **OpenCode usage 实际形状**：当前自动化以伪造 legacy/v2/context/model/compaction payload 覆盖；真实 OpenCode provider 真机部署 smoke 仍是 thread-model 背景未完成项，本 change 不新增真机承诺；若 provider 形状漂移，按 extraction_failed 硬降级为 unknown，不中断输出/Run 终态。
2. **`blocks/types.ts`/`reduce.ts` 未新增专用 block type**：现有通用 MarkdownBlock 已保留 `kind/run_id/data` 且系统块按消息顺序渲染，`BlocksRenderer.svelte` 已对 `run.context`/`run.compaction` 分派专门展示；新增 reduce 单测证明顺序/字段/增量引用稳定，未为视觉分派引入冗余类型。
3. **`vite-plugin-e2e-mock.ts` / `relay-mock-server.ts` 未改**：Playwright 全项目实际使用 `web/tests/e2e/fixtures/app.ts` 路由拦截；两文件不被测试引用，按 tasks“如需”未扩展。
4. **既有测试适配**：`refresh-transcript.spec.ts`/`refresh-mobile.spec.ts` 旧 `.ctx-bar` 假仪表选择器改为 `context-meter`；`thread-model.spec.ts` clear toast 断言改为 `.toast` 作用域（新 unknown reason 文本“已开启新上下文”与 toast 同文案导致 strict 选择器冲突，行为断言未弱化）。

## 收口建议

归档并单独提交翻 SRV-005 / WEB-083 `Impl_Status=DONE`，Evidence 指向 `.aiws/changes/archive/2026-12-20-context-events/evidence/verify-2026-12-20.md`，更新 roadmap 状态并复跑 requirements/change 校验。
