# Spec Review: transport-hardening（SRV-002）

- 评审范围：工作树相对 `main` 的完整 diff 与 `.aiws/changes/transport-hardening/evidence/`
- 合同：`SRV-002`（路线图 P2 全部 8 项）
- 结论：**SPEC PASS**（finish_ready=true，无 HIGH/CRITICAL）

## 逐项核对

| P2 要求 | 文档 | 代码/契约 | 测试/证据 | 判定 |
|---|---|---|---|---|
| limits 单表（首帧 2s/空闲/1 MiB/8 连接/pre-auth 限速/spool TTL） | `docs/protocol.md` Transport limits 表 | `protocol/src/limits.rs` `RELAY_LIMITS`；server/hostd 引用 | protocol limits 单测；server 首帧/空闲/连接上限/429；hostd spool TTL 测试 | PASS |
| scalars 标识校验入口拒绝 | `docs/protocol.md` Identifier validation | `protocol/src/scalars.rs`；`ws_host` 401 预 DB/日志；app/host 帧丢弃 | 单测 + `invalid_host_id_query...` + `invalid_frame_identifier...` | PASS |
| close codes 4401/4404/4408/4429 + host_close_reason；run.host_offline；web 三态 | `docs/protocol.md` close table / `host.hello` / `run.host_offline` | `close_codes.rs`；server Transport close；`run.host_offline` 广播；web connectionIssue 三态 + offline row | server 4408/4429/1008/1009 测试；web unit 5 例 + refresh-connection 4 e2e + 截图/探针 | PASS |
| 有界 fan-out mpsc(256) 慢客户端断开+聚合日志 | `docs/protocol.md` app outbound queue | `server/src/transport.rs` 有界 writer/CloseSignal；`handle_app_socket` `try_send` full→4408 | `slow_app_client_is_disconnected_with_4408_and_aggregate_counter` | PASS |
| 服务端 keepalive + host hello 落库 | `docs/protocol.md` host.hello/keepalive | server ping idle/首帧; hostd 首帧 hello；hosts 新列/`/hosts` 字段 | `host_hello_must_be_valid_and_is_persisted`、`app_receives_immediate_server_ping`、`app_idle_timeout...`、hostd hello 测试 | PASS |
| 凭据宽限 token_hash_prev+grace_until + rotate RPC | `docs/protocol.md` `rpc.host.rotate_token`（含 roadmap 名 `rotate_host_token`） | db 迁移/成对触发器/`rotate_host_token`；TOFU 双槽；RPC 不回显/不记录 token | db 迁移/触发器/rotat helper + tofu 宽限过期 + RPC 不泄密测试 | PASS |
| payload 预算 64 KiB/8 KiB/≤1 KiB 保护/truncated_bytes 幂等 | `docs/protocol.md` Payload budgets | `protocol/src/payload.rs`；server 持久化/广播/coalescer 前；hostd 出口/spool | protocol payload 6 例；server `host_events_are_budgeted_before_persist`；hostd outbound budget 测试 | PASS |
| 测试与故障注入 | — | — | 见 `evidence/verify-2026-12-17.md` 全门禁（101 Rust / 123 unit / 167 Playwright） | PASS |

## 范围与纪律核对

- 没有把 P3/P4/P5 或 Orca 的 8 MiB 帧/cell/区域迁移带入。
- 预上线期 docs+code+tests 同 change 同步；无临时兼容垫片、无 TODO 占位、无客户端 cwd 猜模型等。
- 既有行为保持：project 轴、审批、分页、chat 性能/对比度用例全部仍绿（167 Playwright / 101 Rust）。
- 说明事项（非阻断）：ui-gate 静态 HTML 脚本不适用已记录原因；本环境不能读 PNG，视觉以真实渲染 DOM/对比度探针 + 截图留档验收；部署需 server 镜像与 hostd 二进制配套重建（`host.hello` 断式修订）。
