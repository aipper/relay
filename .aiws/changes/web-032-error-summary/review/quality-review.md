# Quality Review: web-032-error-summary

- [x] 单一判定源：`isRunError` 定义 `exit_code !== 0 || has_tool_error`；`statusLabel` 与 `runErrorSummary` 共用，避免列表/详情分裂；`relay-store.statusLabel` 委托给 `utils.statusLabel`，移除重复实现。
- [x] 新增 helper 纯函数、边界清晰：`truncateCharsTail` 按 Unicode code point 保留尾部；`RUN_ERROR_STDERR_MAX_CHARS = 200` 单一常量；server 侧 SQLite `substr` 同语义保留尾部 200 字符，单测覆盖多字节字符。
- [x] DB 迁移向后兼容：`CREATE TABLE` 新列 + best-effort `ALTER TABLE` 迁移；`record_run_started` 冲突重置新字段；`finish_run` 保留字段；`RunRow` SELECT 投影 4 处全部同步；server 测试行字面量同步。
- [x] 实时更新不破坏既有事件流：`#runsUpdateInPlace` 额外同步 `selectedThreadDetail.runs/current_run`，修复详情页读旧 run 的问题；`run.output` stderr 仍受 200 字符上限保护；无新增定时器/内存泄漏。
- [x] UI 复用 `--danger` token 与列表错误色，`role="alert"`、`data-testid` 完整；`pre-wrap`/`overflow-wrap:anywhere` 避免 390 横向溢出；空 stderr 有可读兜底；无交互控件，不改变键盘/焦点路径。
- [x] e2e fixture 仅由 `?e2e_error=1` 开启错误 run 与 WS 流，不影响其他测试；新增 spec 不改动既有断言；临时截图 spec 已删除，截图仅保留在 evidence/shots。
- [x] 工作区清理：`web/test-results/.last-run.json` 恢复，测试临时产物删除；diff 仅含本 change plan Scope 文件。
- [x] 合同/证据链：WEB-032 CSV 保持 CRLF、CHANGELOG、proposal/tasks/evidence/review/handoff 完整；`ws_change_check.py --strict --check-evidence --check-scope` 与 `aiws validate .` 通过。
