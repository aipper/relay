# Backend Evidence — thread-model（SRV-004，2026-12-18）

## 交付对照

| SRV-004 验收点 | 实现 / 证据 |
| --- | --- |
| 术语与设计真值 | `GLOSSARY.md` + `docs/adr/0001-session-model.md`–`0011-provider-session-discovery-api.md`；协议先改文档 `docs/protocol.md`、`docs/hostd-local-api.md`（基线提交 `e96ef1d` 已落盘，代码按文档实现）。 |
| protocol 共享契约 | `protocol/src/thread_model.rs`：locator kind（`provider_api` / `transcript_file`）判别与校验、封闭 `ProviderSessionUnavailableReason`、`ProviderSessionDescriptor` / list/search/resume、`RunContextClearedData`、`ThreadInputRequestData`、`ThreadsClear/ForkRequestData`、`HandoffWriteRequestData`、Handoff 预算/截断声明/固定安全模板；`protocol/src/limits.rs`：`handoff_snapshot_max_bytes=65_536`、`thread_clear_stop_timeout_ms=15_000`、`max_host_capabilities` 16→32；`protocol/src/scalars.rs`：data 内 `project_id/thread_id/provider_session_id/snapshot_id` 正整数 `through_event_id` 校验且错误不回显原值。 |
| 数据模型与一次性迁移 | `server/src/db.rs`：新增 `threads`（Project 归属）与 `provider_sessions`（`ps_` id、唯一 `thread_id` 归属、唯一 `(host_id, provider, native_session_id)`、locator/元数据）；`runs.thread_id NOT NULL` + 不可改触发器、`runs.provider_session_id`；同 Thread 至多一个活动 Run（running/awaiting_input/awaiting_approval）DB 约束；旧库迁移为每个既有 run 建一 Thread 并尽量用旧 `opencode_session_id` 回填 Provider Session 绑定，历史 events 保留，可重入幂等。旧 `opencode_session_id` 仅保留为内部迁移/回填列，用户可见协议不再暴露。 |
| `/threads*` 路由与跨 Run 投影 | `server/src/main.rs`：`GET /threads`、`GET /threads/recent`、`GET /threads/:thread_id`、`GET /threads/:thread_id/messages`（跨 Run 按全局 `events.id` 游标 before/after 分页，保留 run 归属）；删除 `/sessions*` 别名（测试断言旧路径 404）；保留 `/runs*` 执行流与 `/auth/session` App Session。 |
| Provider Session 发现/恢复 | `hostd/src/provider_sessions.rs` 原生 OpenCode 会话列表/搜索/locator 校验/恢复探测，SQLite 行引用不作为 transcript 文件；`hostd/src/local_api.rs` 新增 host-level `rpc.provider_sessions.list/search/resume`，失败硬失败不回落 `create_session`；`server/src/main.rs` 注入绑定/Thread/Project，已绑定恢复回原 Thread，未绑定必须显式 `project_id` 且事务创建 Thread + 唯一绑定 + 启动，并发恢复幂等。 |
| 自动恢复输入 / clear | `server/src/main.rs`：活动 Run 的 Thread input 只路由该 Run；无活动 Run 时先建 Run/由 hostd 恢复校验再投递输入，失败 409（`no_resumable_provider_session` / `provider_session_resume_failed` 等）且不产生空 Run/不静默新建；clear 同 Thread 先停旧 Run 等终态（失败无半成品）→ 新 Provider Session → 新 Run，首事件 `run.context_cleared` 携带前序引用，旧历史/旧 Provider Session 只读保留。 |
| Fork 与 Handoff Snapshot | `server/src/main.rs` 生成有界只读 Handoff Snapshot（`RELAY_LIMITS` 预算、默认最新可见事件/可选校验 `through_event_id`、半截项标注、声明省略）；`hostd/src/run_manager.rs` 经 Host relay 状态目录原子写入（目录 0700/文件 0600、不写工作区、写后校验可读、拒绝符号链接/坏 id/超限），写入或校验失败即 Fork 失败，不内联回退；成功创建同 Project 新 Thread + 新 Provider Session/Run，不复制源事件行。 |
| 日志与安全 | 日志仅聚合计数/错误码，不打印 transcript、locator 原文或 token；Handoff 模板由 server 生成并固定只读安全说明；所有标识符/预算校验在 protocol/shared helper 中复用。 |

## 关键单测 / 集成测试（`cargo test --workspace` 全绿）

- protocol：`descriptor_and_request_types_round_trip`、`locator_kind_round_trips_and_rejects_unknown`、`locator_validation_discriminates_provider_api_and_transcript_file`、`unavailable_reason_is_closed_set`、`handoff_budget_marker_and_template_match_docs`、`through_event_id_and_snapshot_id_validation`、`run_context_cleared_shape_is_stable`、`envelope_identifier_validation_covers_thread_model_fields`、`limit_clamps_match_documented_ranges`。
- server DB：`legacy_runs_migrate_to_threads_and_provider_sessions_idempotently`、`thread_id_is_immutable_and_single_active_run_is_enforced`、`record_run_started_binds_provider_session_and_rejects_conflicts`、`late_opencode_session_id_binds_provider_session_once`。
- server 编排：`threads_http_replaces_sessions_and_projects_cross_run_messages`、`provider_candidates_postprocess_injects_bindings_and_drops_malformed`、`provider_resume_host_failure_leaves_no_records`、`provider_resume_concurrent_duplicates_resolve_same_thread`、`thread_input_active_run_forwards_once_and_is_idempotent`、`thread_input_auto_resume_delivers_initial_input_and_is_idempotent`、`thread_input_resume_failure_returns_409_without_new_run`、`thread_input_without_resumable_session_returns_409`、`threads_clear_starts_new_provider_session_and_keeps_old_history`、`threads_clear_stops_active_run_before_starting_new_run`、`threads_fork_writes_snapshot_and_creates_new_thread_without_copying_events`、`threads_fork_handoff_write_failure_leaves_no_new_thread`、`handoff_snapshot_is_bounded_with_declared_omission_marker`。
- hostd：`provider_sessions::tests::handoff_write_is_atomic_0600_under_0700_root`、`handoff_write_rejects_bad_id_oversize_and_symlinks`、`candidates_filter_sort_and_bound`；run_manager 恢复/clear/start 路径单测包含在 50 项中。

## 测试结果

- `cargo fmt --all -- --check`：通过。
- `cargo clippy --all-targets --all-features`：exit 0（仅既有 style warning 汇总（如 `let_unit_value`），0 error；未新增 error）。
- `cargo test --workspace`：153 项通过 / 0 failed（测试结果行汇总：relay-cli 1、relay-hostd 50、relay-protocol 30、relay-server 67、doc 0）。
