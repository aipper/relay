# Spec Review: web-032-error-summary

- [x] 绑定 WEB-032（`REQUIREMENTS.md` L270-L271 / L314；`requirements-issues.csv` WEB-032）：错误态显示 `exit_code` + 最后 `stderr` 片段（截断 200 字符），错误色与列表一致。
- [x] 错误触发覆盖 `exit_code != 0` 或出现 `tool.result ok=false`：`isRunError` 统一判定，`statusLabel`（列表/详情共用）与 `runErrorSummary` 复用同一谓词。
- [x] 数据模型满足 `RunRow(exit_code,last_stderr)`：server `runs.last_stderr` 持久化尾部 200 字符，`RunRow` additive 暴露 `last_stderr` 与 `has_tool_error`；无新 endpoint、无 hostd/protocol 变更。
- [x] 错误摘要优先展示 `exit_code`，stderr 截断尾部 200 个 Unicode code point，超出提示“仅显示最后 200 字符”；空 stderr 显示“无 stderr 输出”，不隐藏错误态。
- [x] 非目标遵守：未改 hostd/protocol/旧输出页自动滚动/ChatFeed/审批/工作台；未引入依赖。
- [x] 历史刷新与实时 WS 双路径：`loadThreadDetail` 恢复 DB 字段；WS `run.output stderr` / `tool.result ok=false` / `run.exited` 即时更新，`#runsUpdateInPlace` 同步 `selectedThreadDetail`。
- [x] 测试覆盖：`db.rs` 尾部字符与标记测试；`utils.test.ts` 错误判定/截断/空 stderr；`error-summary.spec.ts` 覆盖历史错误摘要、实时更新、正常会话不显示。
- [x] 合同行 WEB-032 翻 DONE（API_Impact 改为 additive 说明），CHANGELOG 记录；`requirements_contract.py validate` 通过。
- [x] UI 方案遵守 `ws-frontend-design` light plan：tokens/states/breakpoints/a11y/non-goals 已写入 plan；ui-gate 仅既有 W8 known fail；1440/768/390 与明暗截图留证。
