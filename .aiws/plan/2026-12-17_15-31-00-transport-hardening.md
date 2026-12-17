# Plan: transport-hardening（P2 传输与协议硬化）
Plan_Projection_ID: PLAN-PROJ-2026-12-17-transport-hardening
Goal: none (user-directed)
Status: IN_PROGRESS

## Bindings

- `Change_ID:` transport-hardening
- `Req_ID:` SRV-002
- `Problem_ID:` none
- `Contract_Row:` SRV-002
- `Plan_File:` .aiws/plan/2026-12-17_15-31-00-transport-hardening.md
- `Evidence_Path:` .aiws/changes/transport-hardening/evidence/
- `Change_Type:` full-stack

## Goal

按已确认路线图 P2 一次到位完成 WebSocket 传输与协议硬化：limits 单表、标识校验、close codes + `host_close_reason`、有界 fan-out、服务端 keepalive + host hello 落库、hosts 凭据双槽宽限与 rotate RPC、幂等 payload 预算及 web 三态可辨，同 change 同步 docs/代码/测试。

## Non-goals

P3 上下文层（真实 usage/compaction/clear/会话路径）；P4 PWA+Web Push/TLS 配对；P5 以后清单；Orca cell/director/区域迁移/8 MiB 帧上限；不新增外部依赖（仅 server dev-test 可复用既有 tokio-tungstenite 版本）。

## Scope

- `protocol/**`
- `server/**`
- `hostd/**`
- `web/**`
- `Cargo.lock`
- `docs/protocol.md`
- `docs/2026-12-16-*.md`
- `.aiws/requirements/**`

写面说明：`protocol/src/{lib,limits,scalars,close_codes,payload}.rs`；`server/src/{main,db}.rs` 与可选 `server/src/transport.rs`、`server/Cargo.toml`（仅测试依赖）；`hostd/src/main.rs`；`web/src/lib/stores/{relay-store.svelte.ts,utils.ts,types.ts,utils-extra.test.ts}`、`web/src/lib/pages/PageShell.svelte`、`web/tests/e2e/**`；`docs/protocol.md`、路线图；`REQUIREMENTS.md`、`.aiws/requirements/*`、`.aiws/plan/*`、`.aiws/changes/transport-hardening/*`。

## Reuse

- rung 1 不适用：需求为路线图 P2 明确 8 项，不能用既有局部修补替代（当前无 limits/close/scalars/payload/hello/grace/queue 能力）。
- rung 2 仓库已有：`WsEnvelope`/`Redactor`/`Permission*` 类型、`hosts` TOFU 单列校验、axum `WebSocketUpgrade::max_message_size/max_frame_size`、`tokio::sync::mpsc`/`broadcast`、`sqlx` SQLite 迁移模式、既有 `utils.test.ts`/Playwright fixture。
- rung 3 既有门禁：`requirements_contract.py`、`ws_change_check.py`、既有 Playwright vitest；无额外 gate 需新造。
- rung 4 标准库：`std::collections::VecDeque`/`Instant` 限速器、UTF-8 边界 byte 截断、SQLite CHECK/trigger；不引入未知 crate。
- rung 5 已安装依赖：server 可选测试依赖 `tokio-tungstenite = "0.26"` 与 hostd 已用版本一致；protocol/hostd 不加新依赖；web 不加依赖。
- rung 6 新写：`limits.rs`/`scalars.rs`/`close_codes.rs`/`payload.rs`/transport registry/limiter/writer、host hello 处理、`rotate_host_token`、web close 映射与状态展示。

## Plan

1. 合同与计划：新增 SRV-002 行、`REQUIREMENTS.md` 条款、CHANGELOG 与 `.aiws/plan/2026-12-17_15-31-00-transport-hardening.md`（含冻结 `## Frontend plan`），跑 `python3 .aiws/tools/requirements_contract.py validate`。
2. 文档先行：先改 `docs/protocol.md`（标识/limits/close+reason/host.hello/run.host_offline/rotate_token/payload 预算）与路线图状态，再动 `protocol/src`。
3. protocol crate：落 `protocol/src/limits.rs`、`scalars.rs`、`close_codes.rs`、`payload.rs`、`HostHello`，跑 `cargo test -p relay-protocol`。
4. server 数据与凭据：`server/src/db.rs` 迁移 hosts 新列+成对触发器，TOFU 支持 prev 宽限，`store_host_hello`/`rotate_host_token`，`rpc.host.rotate_token` 与 `/hosts` additive 字段，跑 `cargo test -p relay-server`。
5. server socket 硬化：实现 `server/src/transport.rs`（PreAuthLimiter/HostRegistry/RelayMetrics/有界 writer close helper）并重写 `handle_app_socket`/`handle_host_socket`（队列 256、首帧/ping/空闲、1 MiB 帧、入口标识校验、close codes、run.host_offline、预算）。
6. hostd：首帧 `host.hello`（版本+capabilities）、全部出口/ spool 预算、spool TTL 用 limits，跑 `cargo test -p relay-hostd` 与 `cargo clippy --all-targets --all-features`。
7. web 三态：实现 close code/reason 映射、`run.host_offline` 消费、`PageShell.svelte` 三态 conn-badge + fixture/e2e，跑 `cd web && bun run test:unit`、`node node_modules/vite/bin/vite.js build`、Playwright 全项目。
8. 验证与交付：跑全门禁 + 1440/768/390 截图/DOM 探针（按 `## Frontend plan`），写 `evidence/verify-2026-12-17.md`、spec/quality 双审，跑 `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`，提交合并归档并翻 SRV-002 DONE。

## Verify

- `cargo fmt --check` → 期望：退出码 0，无格式差异。
- `cargo clippy --all-targets --all-features` → 期望：exit 0，无新增 warning/error。
- `cargo test --workspace` → 期望：全部通过，含 protocol limits/scalars/payload/close 与 server 迁移/宽限/hello/慢客户端/限流/超大帧/host offline/hostd hello 测试。
- `cd web && bun run test:unit` → 期望：全部通过（含 close 映射三态与 host_offline 单测）。
- `node node_modules/vite/bin/vite.js build`（cwd=web）→ 期望：Vite build 成功、PWA precache 输出正常。
- `cd web && bunx playwright test` → 期望：desktop/tablet/mobile 零失败（既有 163 passed baseline + 新增用例）。
- 1440/768/390 连接态截图与 DOM 探针对照 `## Frontend plan` → 期望：三态文案/属性可辨、单品牌、无横向溢出；ui-gate 不适用原因记录。
- `python3 .aiws/tools/requirements_contract.py validate` → 期望：OK。
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → 期望：exit 0。

## Risks & Rollback

- 迁移风险：旧 `hosts` 表 additive ALTER 幂等 + 成对触发器；测试 legacy 表升级与两空/两有约束。
- 时序风险：writer/reader 关闭竞态与 idle/first-frame 定时器用可注入 `RelayLimits` 的小超时测试；生产常量固定单表。
- 回归风险：重写 socket 循环保留既有命令/项目轴/权限持久化逻辑；全量 Rust + Playwright 门禁。
- 预算风险：幂等/UTF-8 边界/保护 ≤1 KiB 字符串与 `truncated_bytes` 累计用单测明确；server 与 hostd 双端执行同函数。
- 回滚：`git checkout main -- protocol/src server/src hostd/src web/src web/tests docs/protocol.md REQUIREMENTS.md .aiws/requirements`；预上线 dev 数据库重建；未合并前废弃分支。

## Evidence

- `.aiws/changes/transport-hardening/evidence/baseline-2026-12-17.md`
- `.aiws/changes/transport-hardening/evidence/verify-2026-12-17.md`
- `.aiws/changes/transport-hardening/evidence/shots/`（1440/768/390 连接三态截图）
- `.aiws/changes/transport-hardening/review/spec-review.md`、`review/quality-review.md`

## Frontend plan

**1. Subject and action**
在既有 PageShell 连接状态徽章/详情离线提示中增加 WebSocket close 三态区分（认证失效 / 主机离线 / 连接受限），并让 `run.host_offline` 将对应 run 显示为离线状态。

**2. Direction**
方向：低噪声操作台状态徽章——只在连接异常时用明确中文短句 + 状态色点 + `data-issue` 属性表达三态，与既有 100dvh 双列 shell 一体。
- 拒绝方向 A：新增独立全局横幅/弹窗。理由：改动小、只需一处徽章表达；弹窗会打断浏览并增加新的可交互层。
- 拒绝方向 B：仅用 toast 瞬态提示。理由：toast 1.5s 消失，刷新后无法分辨当前处于认证失效、主机离线还是限流状态。

**3. Skeleton**
- `conn-badge-state` / 顶栏连接状态徽章三态文案（已连接 / 认证失效，请重新登录 / 主机离线，等待重连 / 连接受限，稍后重试）+ 颜色点 / 单行 / `slot`
- `detail-offline-state` / 详情行状态胶囊复用 `.run-state[data-state="offline"]` 显示「主机离线」 / 单行 / `slot`

**4. Tokens**
沿用 `web/src/app.css` 双主题 token（light | dark）：`--surface` #ffffff | #111a14、`--surface-2` #e9efeb | #16211b、`--text` #14201a | #e8f0eb、`--text-dim` #5a6f63 | #9db3a5、`--success` #1a7a48 | #7ccba0、`--warning` #b07d1e | #d9a441、`--danger` #c64f43 | #c64f43。文字 11px/600，圆角 999px，间距 4px 基数；不新增颜色 hex，不改变既有 token。

**5. States**
- auth：conn-badge `data-issue="auth"`，文案「认证失效，请重新登录」，点击/重连入口仍打开登录或清 token；`role="status"` + `aria-live="polite"`。
- host_offline：`data-issue="host_offline"`，文案「主机离线，等待重连」；对应 run 行/详情 `.run-state[data-state="offline"]` + 文案「主机离线」，形状沿用离线斜线。
- limited：`data-issue="limited"`，文案「连接受限，稍后重试」；toast 同步提示，自动重连轮询保持。
- hover/focus：不改变徽章尺寸；focus-visible 2px accent outline。
- disabled/loading/empty/error/success：复用既有页面状态，不新增布局位移；error 不依赖颜色单独传达（均有文字）。

**6. Breakpoints**
- 1440/1024：顶栏徽章单行显示，不挤占 topbar-nav；不渲染 bottom nav。
- 768：徽章文案完整显示，bottom nav 正常；顶栏可换行但不产生横向溢出。
- 390：徽章允许两行内完整可读，host/cwd/context 条与 composer 仍首屏可见；无横向滚动。

**7. Accessibility**
- conn-badge `role="status"` + `aria-live="polite"`，三态文字对比度 ≥4.5:1；不只靠颜色。
- 键盘可达：重连/登录入口保持既有按钮可 Tab 操作；`data-issue` 三态与中文文本同时存在。
- 触控目标沿用既有 ≥32px 桌面 / ≥44px 触屏；`prefers-reduced-motion` 全局生效。

**8. Assets**
仅现有 CSS token 与内联文本/形状（`.run-state[data-state="offline"]::before` 既有斜线）；无图片、无外链字体、无新依赖。

**9. Non-goals + freeze**
非目标：不改布局骨架、不改审批/项目/transcript 设计；不新增通知/推送层（留 P4）；不新增后端 API 文档之外的连接页面。
Freeze：本 `## Frontend plan` 于 2026-12-17 15:31 CST 随计划冻结；确认人：用户（本轮「可以」确认执行路线图 P2 `transport-hardening`；冲突处以本段为准，改标记前须先修订并重新冻结）。
