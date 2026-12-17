# Change Proposal: transport-hardening

> Title: 传输与协议硬化（limits 单表、入口校验、close code、有界 fan-out、keepalive/host hello、凭据宽限、payload 预算）
>
> Created: 2026-12-17T07:30:16Z

## Bindings

- `Change_ID:` transport-hardening
- `Req_ID:` SRV-002
- `Problem_ID:` none
- `Contract_Row:` SRV-002
- `Plan_File:` .aiws/plan/2026-12-17_15-31-00-transport-hardening.md
- `Evidence_Path:` .aiws/changes/transport-hardening/evidence/
- `Change_Type:` full-stack

## 目标与非目标

**目标（路线图 P2 全部 8 项，预上线一次到位）：**
- `protocol/src/limits.rs` 单表常量 + `protocol/src/scalars.rs` 标识校验；close code + 独立 `host_close_reason`。
- server：每 app 连接有界 mpsc(256) fan-out、首帧/空闲/ping keepalive、per-host 连接上限 8、pre-auth per-source 限速、`run.host_offline` 推送。
- host hello 首帧携带 `protocol_version` + `capabilities[]` 落库；`hosts` 双槽凭据宽限（`token_hash_prev` + `grace_until`）与 `rpc.host.rotate_token`。
- 统一幂等 payload 预算（`run.output` 64 KiB、结构化 8 KiB、≤1 KiB 字符串不截断、`truncated_bytes`），server 与 hostd 出口同时生效。
- web 对认证失效 / 主机离线 / 连接受限三态可辨。

**非目标：**
- P3 上下文层（真实 usage/compaction/clear/会话路径）与 P4 PWA+Web Push/TLS/配对；P5 以后清单。
- 不引入 Orca 的 cell/director/8 MiB 帧上限/区域迁移体系；不新增公网 ingress 或代理信任配置。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = SRV-002（传输与协议硬化）。
- 问题修复：`Problem_ID` = none

## 现状与问题

- 现状：server WS 为裸 axum `on_upgrade`；无首帧/空闲超时、无 ping keepalive、无每 host 连接上限、无 pre-auth 限速、无有界 per-app 发送队列；`hosts` 只有单列 `token_hash`（换 token 即须新 host_id 或删记录）；无 host hello 版本/能力字段；`run.output`/结构化事件无统一预算；server 无慢客户端/限速/非法标识拒绝与可辨 close code。
- 证据基线：`.aiws/changes/transport-hardening/evidence/baseline-2026-12-17.md`（代码行数与既有门禁计数）。

## 方案概述（What changes）

- `protocol/`：新增 `limits.rs`（`RELAY_LIMITS` 单表 + 公开常量）、`scalars.rs`（`[A-Za-z0-9_-]{1,64}` + capability token 校验）、`close_codes.rs`（4401/4404/4408/4429 + `HostCloseReason` token）、`payload.rs`（UTF-8 边界截断 + `truncated_bytes` 幂等预算）、`HostHello` 类型；`lib.rs` 导出；单测含旧权限载荷 round-trip。
- `server/`：`db.rs` 迁移 hosts 新列（token_hash_prev/grace_until/protocol_version/capabilities_json）+ 成对约束触发器；TOFU 校验支持 prev 槽（`now < grace_until`）；`store_host_hello`、`rotate_host_token`；`/hosts` additive 字段；`main.rs` 加 pre-auth limiter、HostRegistry（≤8 连接/主连接路由/全部断开推 `run.host_offline`）、app/host 有界写队列与 close helper、首帧/ping/空闲定时器、1 MiB frame limit、server 端标识校验与 payload 预算、`rpc.host.rotate_token` server-owned RPC、JWT 过期/慢客户端等 4401/4408/4429 关闭。
- `hostd/`：首帧发送 `host.hello`（版本 1 + 16 项 supported_rpc capabilities）；spool TTL 使用 limits；所有 WS 出口（含 spool replay）经 `bound_envelope_payload`；新增 hello 校验单测。
- `web/`：store 将 WS close code/reason 映射为 `connectionIssue` 三态（auth / host_offline / limited）并展示在 PageShell conn-badge + toast；消费 `run.host_offline` 将对应 run 标为 host_offline/离线态；utils 单测。
- 文档先行：先更新 `docs/protocol.md`（identifiers/scalars、limits 表、close codes + host_close_reason、host.hello、run.host_offline、rotate_token、payload 预算），再实现并运行全部门禁。

## 影响范围（Scope）

- 模块/目录：
  - `protocol/`（limits/scalars/close_codes/payload/hello + tests）
  - `server/`（db/main/config/tests）
  - `hostd/`（main + tests）
  - `web/`（stores/utils/PageShell/e2e fixture/tests）
  - `docs/protocol.md`、`docs/2026-12-16-relay-optimization-roadmap.md`
  - `.aiws/requirements/**`（SRV-002 + CHANGELOG）、`REQUIREMENTS.md`
- 外部接口影响：
  - `/ws/app` `/ws/host` 新增限额/keepalive/close code/429；host hello 首帧协议；新增 `run.host_offline` 与 `rpc.host.rotate_token`；`hosts`/`/hosts` additive 字段；事件 data 可含 `truncated_bytes`。

## 风险与回滚

- 风险：
  - R1 迁移：旧 `hosts` 表需 additive ALTER，触发器必须同时允许“两空”与“两有”；迁移幂等。
  - R2 定时器/关闭时序：慢客户端、首帧超时、空闲超时、writer 任务在关闭时可能竞态；通过小 limits 注入测试覆盖。
  - R3 预算幂等：重复预算不能重复计数或缩短短字符串；通过协议单测含 UTF-8 多字节边界覆盖。
  - R4 既有回归：server 项目轴/权限/重放行为与 web 既有 163 passed 必须保持；修改 socket 循环后跑全量 e2e 与 Rust 门禁。
- 回滚方案：
  - `git checkout main -- protocol/src server/src hostd/src web/src web/tests docs/protocol.md REQUIREMENTS.md .aiws/requirements`；SQLite dev 数据库删除重建（预上线无生产数据）；未合并前直接废弃分支。

## 验证计划

- `cargo fmt --check`、`cargo clippy --all-targets --all-features`、`cargo test --workspace`（含 limits/scalars/close/payload/hello/迁移/宽限/慢客户端/限速/超大帧/离线事件测试）。
- `cd web && bun run test:unit`、`cd web && bun run build`、`cd web && bunx playwright test`（全项目，含新增 close 三态/离线态用例）。
- `python3 .aiws/tools/requirements_contract.py validate`、`python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`。
- 证据：`.aiws/changes/transport-hardening/evidence/verify-2026-12-17.md` + baseline + 单测/故障注入结果；前端变更补 1440/768/390 截图/DOM 探针与 ui-gate 适用性说明。
- 遵循 `AI_WORKSPACE.md` 的验证命令与 `REQUIREMENTS.md` 验收口径；变更同时以 `AI_PROJECT.md` 为最高真值来源。
