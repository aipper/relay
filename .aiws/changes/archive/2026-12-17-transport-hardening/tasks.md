# Tasks: transport-hardening

> Title: 传输与协议硬化（P2）
>
> Created: 2026-12-17T07:30:16Z

## 0. Preflight

- [x] 0.1 阅读 `docs/2026-12-16-relay-optimization-roadmap.md` P2、`docs/protocol.md`、server/hostd/protocol 现状；确认工作树 clean、基于 `main` 切出 `change/transport-hardening`
- [x] 0.2 基线数字落盘 `.aiws/changes/transport-hardening/evidence/baseline-2026-12-17.md`
- [x] 0.3 SRV-002 合同行 + REQUIREMENTS.md 条款 + CHANGELOG + proposal/tasks/plan 落盘

## 1. 文档先行（协议先改）

- [x] 1.1 `docs/protocol.md` 更新：identifiers 标量校验、WebSocket transport limits 表、close codes + `host_close_reason`、`host.hello`、`run.host_offline`、`rpc.host.rotate_token`、payload 预算与 `truncated_bytes`
- [x] 1.2 `docs/2026-12-16-relay-optimization-roadmap.md` 状态行更新 P1 完成 / P2 绑定 `transport-hardening`

## 2. protocol crate

- [x] 2.1 新增 `protocol/src/limits.rs`（`RELAY_LIMITS` 单表 + 公开常量：首帧 2s、ping 15s、空闲 60s、1 MiB 帧、每 host 8 连接、pre-auth 30/min/source、app 队列 256、spool TTL 3 天、凭据宽限 24h、64 KiB/8 KiB/1 KiB 预算）
- [x] 2.2 新增 `protocol/src/scalars.rs`（host_id/run_id/input_id/request_id 校验 + capability token 校验 + envelope 标识校验）与单测
- [x] 2.3 新增 `protocol/src/close_codes.rs`（4401/4404/4408/4429 + `HostCloseReason`）与 `HostHello` 类型/校验
- [x] 2.4 新增 `protocol/src/payload.rs`（run.output 64 KiB / 结构化 8 KiB / ≤1 KiB 字符串保护 / UTF-8 边界 / `truncated_bytes` 幂等）与单测；保留旧权限载荷 round-trip 单测
- [x] 2.5 `cargo test -p relay-protocol` 通过

## 3. server：schema 与认证/凭据宽限

- [x] 3.1 `server/src/db.rs`：hosts additive 列 `token_hash_prev`、`grace_until`、`protocol_version`、`capabilities_json`；成对约束触发器；legacy 迁移幂等；`store_host_hello`、`rotate_host_token`、`get_host_auth`、`list_active_run_ids_for_host` 等 helper
- [x] 3.2 `tofu_register_or_verify_host` 支持当前/prev 槽（`now < grace_until` 有效，过期拒绝并清理 prev）；单测覆盖迁移、成对约束、轮换前后、过期
- [x] 3.3 `/hosts` additive 返回 protocol_version/capabilities；`server/src/main.rs` 新增 server-owned `rpc.host.rotate_token`（校验 host/新 token 不重复、hash 双槽、不回显/不记录 token）

## 4. server：socket 传输硬化

- [x] 4.1 新 transport 模块/helper：`PreAuthLimiter` per-source window、`HostRegistry` ≤8/主连接路由/全部断开标识、`RelayMetrics` 聚合计数、WS writer+有界队列+close helper（4401/4404/4408/4429 + reason）
- [x] 4.2 `ws_app`/`ws_host` 入口：per-source 预认证限速（429）、host_id 入口校验（401，不进 DB/日志）、1 MiB `max_message_size`/`max_frame_size`
- [x] 4.3 `handle_app_socket` 重写：mpsc(256) 有界 fan-out + `try_send` 满断慢客户端（4408）+ 聚合日志；首帧 2s、服务端 ping 15s、空闲 60s；帧内标识校验拒绝不落库；JWT 过期 4401
- [x] 4.4 `handle_host_socket` 重写：首帧必须 `host.hello`（2s，非法 1008/protocol_error 不注册）；hello 校验并落库；注册连接（第 9 条 4429 connection_limit）；keepalive/空闲；全部连接断开推 `run.host_offline`（含 4404/host_close_reason）；出口/入口 payload 预算与标识校验
- [x] 4.5 测试：慢客户端队列断开、pre-auth 限流、首帧/空闲/超大帧、close code、host hello 校验/持久化、连接上限、离线事件、预算生效；`cargo test -p relay-server` 通过

## 5. hostd

- [x] 5.1 首帧发送 `host.hello`（`protocol_version=1` + 16 项 supported_rpc capabilities，≤16×≤64 校验）且在任何 spool replay 之前
- [x] 5.2 hostd 所有 WS 出口（events/spool replay/RPC responses）统一 `bound_envelope_payload`；spool 插入/裁剪使用 `RELAY_LIMITS.spool_ttl_secs`；单测
- [x] 5.3 `cargo test -p relay-hostd` 通过

## 6. web close 三态与 host offline

- [x] 6.1 `web/src/lib/stores/utils.ts` 新增 close code/reason → issue 映射（auth/host_offline/limited）与展示文案；单测
- [x] 6.2 `relay-store.svelte.ts` 处理 WS `onclose`（设置 connectionIssue/toast）、消费 `run.host_offline` 标记 host/runs offline、重连/刷新时清理；`PageShell.svelte` 展示三态 conn-badge（按冻结 Frontend plan）
- [x] 6.3 e2e fixture 支持 close 模拟/offline 事件并新增断言；`cd web && bun run test:unit`、`bun run build`、Playwright 全项目通过；1440/768/390 截图/DOM 探针与 ui-gate 说明

## 7. 验证、评审与交付

- [x] 7.1 全门禁：`cargo fmt --check`、`cargo clippy --all-targets --all-features`、`cargo test --workspace`、`cd web && bun run test:unit`、`bun run build`、Playwright 全项目；`requirements_contract.py validate`
- [x] 7.2 写 `evidence/verify-2026-12-17.md`、前端截图/探针（若适用）、`review/spec-review.md`、`review/quality-review.md`
- [x] 7.3 `ws_change_check.py --strict --check-evidence --check-scope` 通过；提交、合并、归档、SRV-002 翻 DONE
