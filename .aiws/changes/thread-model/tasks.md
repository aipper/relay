# Tasks: thread-model

> Title: Thread / Provider Session 模型 + 恢复 / clear / Fork（ADR 0001–0011）
>
> Created: 2026-12-18T03:30:42Z

## 0. Preflight

- [x] 0.1 阅读 `GLOSSARY.md`、`docs/adr/0001-session-model.md`–`0013-context-validation-and-degradation.md`、路线图 P3 拆分、现有 protocol/server/hostd/web 与会话/项目/推送相关实现；确认 worktree 基线并从 `main` 切 `change/thread-model`
- [x] 0.2 基线数字落盘 `.aiws/changes/thread-model/evidence/baseline-2026-12-18.md`
- [x] 0.3 SRV-004/WEB-073 合同行、`REQUIREMENTS.md`、`CHANGELOG.md`、proposal/tasks/plan（含冻结 `## Frontend plan`）落盘

## 1. 文档先行（协议改造设计）

- [x] 1.1 先改 `docs/protocol.md`：Thread/Run/Provider Session/App Session 术语与数据模型（`threads`/`provider_sessions`/`runs.thread_id` 不可改/单活动 Run）、`/threads*` 路由替换 `/sessions*`、Thread Messages 跨 Run 投影与全局 `events.id` 游标、`run.context_cleared` 首事件、`rpc.provider_sessions.list/search/resume`、Thread clear/Fork 与 Host Handoff Snapshot 写入 RPC、错误/幂等/限制
- [x] 1.2 更新 `docs/hostd-local-api.md`：provider session 列表/搜索/locator/恢复校验、`rpc.run.start` 新建/恢复语义、Handoff Snapshot 原子写入 Host relay 状态目录与权限/可读校验、新 Provider Session/clear 路径、本地 API 与 `supported_rpc`

## 2. protocol 共享契约

- [x] 2.1 `protocol/src/limits.rs`：新增 `handoff_snapshot_max_bytes = 65_536`、`thread_clear_stop_timeout_ms = 15_000`（含 `Duration` helper），并将 `max_host_capabilities` 由 16 改为 32；更新 pin 测试及 `HostHello` 16→32 边界测试，保持与 `docs/protocol.md` 一致（并同步 SRV-002 中旧 ≤16 文案）。
- [x] 2.2 `protocol/src/scalars.rs`：扩展 `validate_envelope_identifiers` 覆盖 data 内 `project_id`、`thread_id`、`provider_session_id`、`snapshot_id`（`^[A-Za-z0-9_-]{1,64}$`）与正整数 `through_event_id`（只返回字段名、不打印值），补缺省/非法/边界单测。
- [x] 2.3 在 `protocol/src/` 新增并导出 Thread/Provider Session 共享 wire 类型：`ProviderSessionLocatorKind`（`provider_api|transcript_file`）、`ProviderSessionUnavailableReason` 封闭集合、`ProviderSessionDescriptor`/候选摘要、`RunContextClearedData`、`ThreadInputRequestData`、`ProviderSessionsList/Search/ResumeRequestData`、`ThreadsClear/ForkRequestData`、`HandoffWriteRequestData`；可选共享 `ThreadSummary`/Thread detail 响应类型，统一 snake_case 与可选字段兼容。
- [x] 2.4 协议纯校验 helper：provider session locator 判别/非空与 provider_api 不作为文件路径的约束、provider 默认与长度、list/search query 长度与 limit clamp（列表 1..200，消息 1..500）、`through_event_id > 0`、`snapshot_id` 合法；Handoff Snapshot 预算 helper、固定安全模板常量与截断声明格式需与 `docs/hostd-local-api.md`/`docs/protocol.md` 完全一致，供 server/hostd 复用。
- [x] 2.5 协议 round-trip、边界与错误语义单测：旧 payload 兼容、未知 locator kind/unavailable reason 拒绝、非法 `through_event_id`/`snapshot_id`/标识符、Handoff 65536 字节预算与截断声明、`run.context_cleared` 首事件数据形状、`HostHello` 32 通过 / 33 拒绝；跑 `cargo test -p relay-protocol`、`cargo fmt --check`、`cargo clippy --all-targets --all-features` 全绿。

## 3. server DB 迁移与模型

- [x] 3.1 `server/src/db.rs` 创建 `threads`、`provider_sessions`（唯一 `(host_id, provider, native_session_id)`、唯一 Thread 归属、locator 元数据）并给 `runs` 加 `thread_id NOT NULL` 不可改触发器与 `provider_session_id`
- [x] 3.2 一次性迁移每个既有 run 建一 Thread、尽量回填旧 `opencode_session_id` 的 Provider Session 绑定；迁移幂等/历史事件保留
- [x] 3.3 DB 约束/触发器：`runs.thread_id` 不可变、同 Thread 单活动 Run、`provider_sessions` 唯一绑定；事务化创建/绑定 helper 与迁移/约束测试
- [x] 3.4 run.started/persist 路径写入 thread/provider 关联；更新既有 fixture 与 `runs.thread_id NOT NULL` 相关查询/索引

## 4. server HTTP/RPC 与编排

- [x] 4.1 实现 `GET /threads`、`GET /threads/recent`、`GET /threads/:thread_id`、`GET /threads/:thread_id/messages`（跨 Run 投影、Run 归属、全局事件 id 游标/分页、include_archived/filter）；删除 `/sessions*` 别名并更新测试/文档
- [x] 4.2 实现 `rpc.provider_sessions.list/search/resume`：host 扫描/校验、server 注入绑定/Thread/Project；已绑定恢复回原 Thread；未绑定显式 `project_id` 事务创建 Thread + 唯一绑定 + 启动；并发恢复幂等/错误路径测试
- [x] 4.3 实现 Thread clear 编排：停旧 Run 等待终态（失败无半成品）→ 新 Provider Session → 新 Run、旧历史只读保留、`run.context_cleared` 首事件；测试成功/停止失败/并发
- [x] 4.4 实现 Fork 编排：server 生成有界只读 Handoff Snapshot → hostd 落 Host 状态目录并校验可读 → 新 Thread + 新 Provider Session + 新 Run；默认最新可见事件/可选 `through_event_id` 校验、半截项标注、失败不内联不复制事件；测试成功/边界/写快照失败/并发
- [x] 4.5 自动恢复发送路径：无活动 Run 的 Thread 发送输入先建新 Run/host 恢复校验→投递输入；恢复失败不产生空 Run/不静默新建、返回可识别错误；有活动 Run 时仅路由到该唯一 Run；HTTP/WS 集成测试

## 5. hostd provider session 与 Handoff

- [x] 5.1 hostd OpenCode provider session 原生列表/搜索/locator 校验/恢复（SQLite 行引用不得当 transcript 文件；不存在/不可读硬失败不回落 `create_session`）
- [x] 5.2 `rpc.run.start` 支持显式新建 vs 恢复已有 Provider Session；`run.started` 携带 thread/provider session 关联与 locator；旧 web 继续路径不再静默新建
- [x] 5.3 Handoff Snapshot 原子写入 Host relay 状态目录（0600/0700、不写工作区、可读校验、固定安全模板由 server 传入）与本地 API/错误码；hostd 单测与本地 smoke
- [x] 5.4 新 RPC 进入 `supported_rpc`/capabilities/host hello 校验，日志仅聚合计数不打印 transcript/locator/token

## 6. web Thread UI 与测试

- [x] 6.1 `relay-store`/types：Thread 列表/详情/消息投影、全局事件游标分页、活动 Run 唯一选择、自动恢复状态与发送链路、clear/Fork 状态机、Provider Session 列表/搜索/导入（显式 Project）、推送深链 run→thread 关联、去除旧静默继续字段
- [x] 6.2 侧栏 SessionList：一 Thread 一行（Project 分组、状态/待审批/host·tool·time、无重复继续条目、`+ New Session` 入口）；桌面菜单/移动底部弹层保持既有可访问性
- [x] 6.3 SessionDetail/ChatFeed：跨 Run 时间线与 Run 边界、`run.context_cleared` 分界、旧消息向上分页保留全局游标、上下文条动作“新上下文”“Fork”、无活动 Run 恢复提示/硬错 +“开启新上下文”、composer 钉列尾
- [x] 6.4 LaunchPage：Provider Session 搜索/列表替换裸 `Session ID` 输入；未绑定高亮/已绑定打开 Thread/不可恢复禁用与原因/显式 Project 选择（hostd 解析预填可改）
- [x] 6.5 fixture/单测/e2e：更新 Playwright in-browser fixture 支持 threads/provider_sessions/clear/fork/自动恢复；新增 vitest 与 Playwright 覆盖（desktop/tablet/mobile）并适配既有登录/审批/深链/布局/性能断言

## 7. 验证、截图与交付

- [x] 7.1 1440/768/390 Thread 列表、跨 Run 时间线/Run 边界/clear 分界、自动恢复提示/错误、clear/Fork 状态、Provider Session 导入截图 + DOM/对比度/A11y 探针（ui-gate 不适用说明）
- [x] 7.2 全门禁：`cargo fmt --check`、`cargo clippy --all-targets --all-features`、`cargo test --workspace`、`cd web && node node_modules/vitest/vitest.mjs run`、`node node_modules/vite/bin/vite.js build`、Playwright 全项目、`requirements_contract.py validate`、`ws_change_check.py --strict --check-evidence --check-scope`
- [x] 7.3 写 `evidence/backend-thread-model-2026-12-18.md`、`evidence/frontend-thread-model-2026-12-18.md`、`evidence/verify-2026-12-18.md`、`review/spec-review.md`、`review/quality-review.md`
- [ ] 7.4 提交、ff 合并 main、归档并翻 SRV-004/WEB-073 DONE；确认旧 `/sessions*` 清理与 docs-first 同步无遗留
