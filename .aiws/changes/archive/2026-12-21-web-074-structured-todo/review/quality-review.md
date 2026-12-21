# Quality Review: web-074-structured-todo

- [x] 单一归一化入口：hostd `normalize_todos` 负责 provider payload 清洗与上限（100 项/500 字符/缺省值），server 只接受数组 JSON，web `normalizeSessionTodos` 保留“非数组→null / 数组→保留 []”语义，避免缺失与结构化空混淆。
- [x] 事件流与去重：`run.todo` 为 additive 事件；`ServePumpState.last_todos` 仅在内容签名变化时发送，重复 `todo.updated` 不产生风暴；catch-up 拉 todo 保证错过 SSE 后恢复；空列表 `[]` 仍作为结构化存在传递。
- [x] DB 向后兼容：`CREATE TABLE` 新列 + best-effort `ALTER TABLE` 迁移；`record_run_started` 冲突重置 `session_todos=NULL`；4 处 `RunRow` SELECT 投影全部同步，server 测试行字面量同步；`set_run_session_todos` 独立写入并单测覆盖 fresh null/数组/空数组/同 run id 重启重置。
- [x] 前端派生与实时状态：删除原空 `todoSuggestions` state，改为 `selectedStructuredTodos` / `selectedTodoSuggestions` 派生；结构化非 null 时文本建议为空；文本回落仅扫描最近 500 条 `run.output`（缺失时回退 live `outputByRun`）；WS `run.todo` 同步 runs 与 `selectedThreadDetail`，刷新与切换会话从 `RunRow.session_todos` 恢复。
- [x] localStorage 容错：`#loadTodos` try/catch + 字段校验过滤坏数据，`#saveTodos` try/catch 防止隐私模式/配额异常中断会话切换；本地待办按 `relay.todo.<runId>` 隔离。
- [x] UI/a11y：结构化区 `aria-label="OpenCode 计划"`、进度 `aria-label="已完成 N / M"`、状态用字形+中文文字不仅颜色；`overflow-wrap:anywhere` 长内容换行；复用现有 tokens 与 1440/768/390 断点；Workbench 既有 `.wb-todo-wrap li` 样式被 `.structured-item` 覆盖避免双边框；截图确认 1440/768/390 与暗色主题无溢出/遮挡。
- [x] 测试独立性与回归：fixture 仅由 `?e2e_todo=1|empty|fallback` 开启对应种子数据，不影响其他测试；新增 spec 不改既有断言；临时截图 spec 已删除，截图仅保留在 `evidence/shots/`；Playwright 临时产物已清理并恢复 tracked `.last-run.json`。
- [x] 工作区/证据链：diff 仅含本 change plan Scope 文件与 truth files；WEB-074 CSV 保持 CRLF；CHANGELOG、proposal/tasks/plan/evidence/review/handoff 完整；`ws_change_check.py --strict --check-evidence --check-scope` 与 `aiws validate .` 通过。
