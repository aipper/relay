# Spec Review: web-074-structured-todo

- [x] 绑定 WEB-074（`REQUIREMENTS.md` H5/M4-TODO；`requirements-issues.csv` 第 28 行）：OpenCode structured session 优先展示真实结构化 session todo，任务完成后自动刷新 completed，localStorage suggestions 仅作补充，不得仅依赖 `run.output` 文本解析维护计划状态，结构化 todo 缺失时才回落 `TODO:` / `- [ ]` 文本建议。
- [x] 结构化来源：hostd `fetch_todos` 调 legacy OpenCode `GET /session/{id}/todo`（实测 1.18.31 契约），`normalize_todos` 归一化 `{content,status,priority}`（trim、非空、500 字符、最多 100 项、缺省 pending/medium）；`map_serve_event` 处理 SSE `todo.updated`（沿用顶层 sessionID 过滤）发 additive `run.todo`。
- [x] 自动刷新与补偿：`ServePumpState.last_todos` 签名去重；`serve_catch_up` 在消息补拉后额外拉 `/todo`；server 事件桥将 `run.todo` 数组写入 `runs.session_todos`，WS `run.todo` 经 `#runsUpdateInPlace` 同步 `selectedThreadDetail.runs/current_run`，completed 计数实时刷新。
- [x] 持久化与 additivity：`runs.session_todos TEXT` + best-effort `ALTER TABLE`；`RunRow.session_todos` 为 `Option<Json<Value>>`，`null` 表示结构化缺失，`[]` 表示结构化存在但空；`record_run_started` 冲突重置 NULL；无新 endpoint、无协议破坏性变更。
- [x] 前端优先级：`selectedStructuredTodos` 仅在 `session_todos` 非数组时为 null；`TodoPanel` 在结构化非 null 时显示“OpenCode 计划”（只读项/状态中文标签/进度/空态“OpenCode 暂无计划”），隐藏 `.todo-suggestions`；仅缺失时回落 `extractTodoSuggestions`（行首 `- [ ]` / `* [ ]` / `TODO:` / `TODO：` 去重最多 10 条）。
- [x] localStorage 仅作补充：本地待办独立显示在“本地补充”标题下，新增/勾选/移除与按 run 加载（`#loadTodos` 容错）保留，不影响结构化列表；工作台待办 tab 计数在结构化模式统计 pending+in_progress，否则统计本地未完成。
- [x] 非目标遵守：未适配 OpenCode v2 `/api/...`；不做结构化 todo 手动编辑；不重构其他工作台 tab/审批/ChatFeed；不新增依赖（server sqlx 仅启用已有 `json` feature）。
- [x] 测试覆盖：hostd `todo.updated` 映射/归一化/去重与 `fetch_todos` 路径单测；server `set_run_session_todos` 持久化/`[]`/重启重置 NULL 单测；web utils 3 条新单测；e2e 4 条覆盖结构化优先、WS 自动刷新、缺失回落、结构化空列表不回落。
- [x] 合同/CHANGELOG/证据：WEB-074 CSV 翻 DONE 且保持 CRLF，`.aiws/requirements/CHANGELOG.md` 记录；proposal/tasks/plan/evidence/review/handoff 完整；`requirements_contract.py validate` 通过。
- [x] UI 方案遵守 `ws-frontend-design` light plan：tokens/states/breakpoints/a11y/non-goals 写入 plan；ui-gate 仅既有 W8 SPA 壳 h1=0 known fail；1440/768/390 与明暗截图并人工查看。
