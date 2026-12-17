# Handoff: transport-hardening

> Archived: 2026-12-17T08:25:25Z

## 本次完成（路线图 P2 八项）

- **protocol crate**：新增 `limits.rs`（`RELAY_LIMITS` 单表：首帧 2s、ping 15s、空闲 60s、1 MiB 帧、每 host 8 连接、pre-auth 30/min/source、app 队列 256、spool TTL 3 天、凭据宽限 24h、`run.output` 64 KiB / 结构化 8 KiB / 保护 ≤1 KiB 字符串）、`scalars.rs`（host_id/run_id/input_id/request_id `[A-Za-z0-9_-]{1,64}` + capability token + envelope 校验）、`close_codes.rs`（4401/4404/4408/4429 + `HostCloseReason` 独立 token）、`payload.rs`（UTF-8 字符边界/幂等/`truncated_bytes`）、`HostHello` 与 `PROTOCOL_VERSION=1`。
- **server 数据与凭据**：`hosts` additive 列 `token_hash_prev`/`grace_until`/`protocol_version`/`capabilities_json` + 成对约束触发器（all-present-or-absent）；TOFU 支持 prev 槽仅 `now < grace_until` 接受，过期拒绝并清理；`rpc.host.rotate_token`（路线图 `rotate_host_token`）server-owned、不回显/不记录 token；`/hosts` additive 返回 protocol_version/capabilities。
- **server 传输硬化**：`transport.rs` 提供 `PreAuthLimiter`（per-source 30/min，超限 HTTP 429）、`HostRegistry`（每 host 8 连接/id 精确移除/主连接路由）、`RelayMetrics` 聚合计数、有界 writer+CloseSignal（优先 close、500ms 闭合超时）；`ws_app`/`ws_host` 配置 1 MiB max frame、host_id 预 DB/日志校验；`handle_app_socket` 重写 mpsc(256) 有界 fan-out（满断慢客户端 4408 + 聚合日志）、首帧 2s/服务端 ping 15s/空闲 60s、JWT 过期 4401、非法标识帧丢弃、coalescer 合并后再次做幂等预算；`handle_host_socket` 首帧必须 `host.hello`（2s，非法 1008 不注册，合法校验后落库）、8 连接上限 4429 `connection_limit`、keepalive/空闲、全部连接断开广播 `run.host_offline`（含 4404/host_close_reason）、事件持久化/广播前统一预算。
- **hostd**：`host.hello` 首帧先于 spool replay/heartbeat 并本地 `HostHello::validate`；全部 WS 出口（events/spool/RPC）统一 `bound_envelope_payload`；spool 插入前预算；spool 裁剪 TTL 读取 `RELAY_LIMITS.spool_ttl_secs`；服务端 Close 帧带 code/reason 记录后回退重连；移除 `run.send_input` content debug 日志。
- **web**：`utils.ts` 新增 `connectionIssueFor/Label`（auth/host_offline/limited 三态），`statusLabel` 支持 `host_offline` → 离线/主机离线；store 处理 WS close 设置 `connectionIssue` + toast，消费 `run.host_offline` 更新 host/runs 离线，`refreshHosts` 在主机恢复在线后清理离线标记；`PageShell` conn-badge 三态 `data-issue` + `role=status aria-live=polite` + token color-mix 对比色；Playwright fixture 新增 `__e2eCloseAppSocket`/`__e2eEmitAppMessage` 钩子；新增 `refresh-connection.spec.ts`（4 例）。
- **文档/证据**：`docs/protocol.md` 先改（limits/close/host.hello/run.host_offline/rotate/RPC 预算），路线图状态更新；evidence 含 baseline/verify/conn-probes/12 张 1440/768/390 截图；spec+quality 双审 PASS。

## 关键决策

- 预上线期允许断式修订：`/ws/host` 新增 `host.hello` 首帧，server 镜像与 hostd 二进制必须配套重建部署；旧侧不可混跑。
- payload 预算双端幂等执行（server + hostd），server coalescer 合并后的 run.output 再次过预算，确保单条 wire payload 不突破 64 KiB；结构化预算保护原始 ≤1 KiB 字符串，必要时仅裁剪尾部数组/字段。
- 凭据宽限以 DB 触发器强制两槽成对；`now < grace_until` 才接受旧 token，`now >= grace_until` 拒绝并清理 prev。
- `run.host_offline` 仅 live 广播不写 events；close code 4404 作为事件 metadata/协议常量，不关闭 app 套接字；web 三态由 close code + 独立 reason 联合判定。
- 未部署本机容器/hostd 是本次有意留待后续：需要同时 rebuild server 镜像与 hostd 二进制后冒烟。

## 协同记录

- proposal/tasks/plan：`.aiws/changes/archive/2026-12-17-transport-hardening/`、`.aiws/plan/2026-12-17_15-31-00-transport-hardening.md`（含冻结 `## Frontend plan`）
- review：2 files（`review/spec-review.md` SPEC PASS，`review/quality-review.md` QUALITY PASS；无 HIGH/CRITICAL）
- evidence：`baseline-2026-12-17.md`、`verify-2026-12-17.md`、`conn-probes.json`、`shots/`（12 PNG）
- 需求合同：SRV-002 已实现并归档；`requirements_contract.py validate` OK。

## 验证摘要

- `cargo fmt --check` exit 0；`cargo clippy --all-targets --all-features` exit 0（60 warning 行，既有风格类，无 error）；`cargo test --workspace` **101 passed**（protocol 18 / relay-server 38 / relay-hostd 44 / relay-cli 1）。
- `cd web && bun run test:unit` 6 files / **123 passed**；Vite build 成功（CSS 96.96 kB gzip 13.75、JS 476.05 kB gzip 93.75、PWA precache 5 entries 560.93 KiB）。
- 全项目 Playwright：**167 passed / 40 skipped / 0 failed**（6.8m；+4 desktop 新例，非 desktop skip 8）。
- 连接三态截图/探针：1440/768/390 无页面溢出、visibleNavs=1、brand=1、searchbox=1；conn-badge 对比度 auth 6.99/5.92（light/dark）、limited 9.58/6.88；host_offline 行胶囊「主机离线」、详情 host dot 0；ui-gate 静态脚本不适用已记录原因。

## 观察项 / 后续建议

- 部署提醒：重建 `relay-server` 镜像（含新 server/PWA dist）与 `~/.relay/bin/relay-hostd`，同时部署；旧 hostd/新 server 会因缺 `host.hello` 被拒绝，新 hostd/旧 server 会多出未知首帧持久化但非预期兼容路径（pre-launch 不保留垫片）。
- 反向代理后 pre-auth 限速按 TCP 对端 IP 计，P4 引入可信代理头/入口层时一起处理。
- 下一阶段 P4：PWA+Web Push/HTTPS 配对/30 天会话（依赖本 change 的 close/限速/凭据宽限）；P3 上下文层 docs 草案可并行。
