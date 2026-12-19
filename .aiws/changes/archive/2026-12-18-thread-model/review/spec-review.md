# Spec Review — thread-model（SRV-004 / WEB-073）

## 结论

**SPEC PASS WITH NOTES**（无 HIGH 阻断）

## 对照

- **需求来源与绑定**：proposal `Contract_Row: SRV-004, WEB-073`；`REQUIREMENTS.md` 429–450 行定义 SRV-004 / WEB-073；`.aiws/requirements/requirements-issues.csv` 两行为 READY/TODO（收尾翻 DONE）；`CHANGELOG.md` 记录 2026-12-18 重写；计划 `.aiws/plan/2026-12-18_11-30-42-thread-model.md` 含冻结 `## Frontend plan`。
- **文档先行**：设计真值 `GLOSSARY.md` + `docs/adr/0001`–`0013`；`docs/protocol.md` 与 `docs/hostd-local-api.md` 在 `e96ef1d` 先落盘 Thread/Provider Session/App Session 术语、表与不变量、`/threads*` 替换 `/sessions*`、跨 Run 游标、`run.context_cleared`、`rpc.provider_sessions.list/search/resume`、clear/Fork 与 Handoff Snapshot 路径/预算/固定模板、错误/幂等/限制；实现与测试与文档一致。
- **SRV-004**：
  - 数据模型/迁移：`threads`、`provider_sessions` 唯一 `(host_id, provider, native_session_id)` 与唯一 Thread 绑定；`runs.thread_id NOT NULL` 不可改触发器；同 Thread 单活动 Run 约束；旧库每 run 迁一 Thread、回填旧 provider 绑定、幂等且保留 events（见 backend evidence 与对应 DB 单测）。
  - API：`/threads`、`/threads/recent`、`/threads/:id`、`/threads/:id/messages`（全局 `events.id` 游标、run 归属、跨 Run 无重复/漏项）；`/sessions*` 全 404 测试；`/runs*` 与 `/auth/session` 保留。
  - hostd：`provider_sessions.rs` 原生列表/搜索/locator 校验/恢复；SQLite 行引用不作 transcript 文件；恢复不存在/不可读硬失败，不回落 `create_session`；`rpc.run.start` 新建 vs 恢复；Handoff 原子写入 Host relay 状态目录 0700/0600、不写工作区、可读校验/失败即失败。
  - 编排：活动 Run 输入唯一目标；无活动 Run 自动恢复失败 409 且无空 Run/不静默新建；clear 停旧 Run 终态→新 Provider Session→新 Run、首事件 `run.context_cleared`、旧历史只读保留；Fork 有界只读快照（默认最新可见/可选 `through_event_id`、半截标注、失败不内联）→同 Project 新 Thread，不复制事件。
  - 日志：聚合计数/错误码，无 transcript/locator/token 原文。
- **WEB-073**：冻结 Frontend plan 全 7 个 slot（侧栏、详情、Run 边界、resume 状态、Provider 导入、action feedback）落地；vitest 8 files/139 tests；Playwright desktop/tablet/mobile 覆盖 Thread 切换不重复、Run 深链、活动/结束恢复提示与硬错、clear 分界/失败、Fork 成功/失败、Provider 三态/搜索/显式 Project；1440/768/390 截图 + DOM/对比度/A11y 探针；旧 `session-fork.spec.ts` 误导性裸 Session ID 断言更新；无新前端依赖/hex；错误 `role=alert`、焦点/禁用/对比度通过探针。
- **逐条偏差 / 说明**：
  1. **内部旧列保留**：server DB 与 hostd 内部仍保留 `opencode_session_id` 字段用于一次性迁移回填与 provider 原生句柄跟踪；用户可见路由 `/sessions*`、web 请求字段、`rpc.run.start` 线协议与测试断言已断式切换，不存在兼容垫片或静默新建回落，符合 ADR 0001–0011 与 SRV-004 迁移要求。
  2. **自动恢复首建 Run 顺序**：server 在事务/补偿保护下创建恢复 Run 并调用 host 校验，host 失败时清理/不返回残留 Run（`thread_input_resume_failure_returns_409_without_new_run`），满足“不留下空 Run”，不是先持久化可见空 Run。
  3. **`ui-gate.mjs`**：脚本面向独立 HTML/CSS 交付物，本变更改既有 Svelte PWA 组件且沿用既有 tokens；按计划 Verify 要求已在 evidence 记录不适用原因，并以 Playwright 探针替代。
  4. **真机/线上**：本 change 不新增真机/部署验收项；仅自动化门禁与截图探针，无未执行的跨端真机承诺。
- **非目标**：未引入 `context-events`（ADR 0012–0013：context 数值/compaction 仪表）、新前端依赖、兼容层或多用户/多节点。

## 收口建议

归档前证据路径齐全、tasks 勾选；归档后单独提交翻 SRV-004 / WEB-073 `Impl_Status=DONE`，`Evidence` 指向 `.aiws/changes/archive/2026-12-18-thread-model/evidence/verify-2026-12-18.md`，并确认 `requirements_contract.py validate` 与 `ws_change_check.py --strict --check-evidence --check-scope` 通过。
