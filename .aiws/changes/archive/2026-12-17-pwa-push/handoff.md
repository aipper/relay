# Handoff — pwa-push（P4 移动访问）

- 状态：**已归档 / 完成自动化验收**；分支 `change/pwa-push` 已 ff 合并到本地 `main`（d5a5912，未 push）。
- 需求：`SRV-003`（移动访问服务端）+ `WEB-082`（移动访问前端）；归档后由单独提交翻 `Impl_Status=DONE`，Evidence 指向 `.aiws/changes/archive/2026-12-17-pwa-push/evidence/verify-2026-12-17.md`。
- 交付：
  - 配对码/QR（5 min 单次 sha256）+ 30 天 HttpOnly/SameSite=Lax `relay_session` Cookie（https 时 Secure）；`/auth/login` 保持 Bearer access_token 并同设 Cookie；`/auth/session`、`/auth/logout`；HTTP 与 `/ws/app` Cookie/Bearer 双认证；CLI/API Bearer 兼容。
  - `push_subscriptions` 绑定 app session；`sad-web-push 0.12` + VAPID 私钥 env；`/push/config`、`subscribe`/`unsubscribe`；仅 `run.permission_requested` / `run.awaiting_input` / `run.exited{code≠0}` 触发；256 队列、1 s coalesce、15 min 陈旧/DB 复检、404/410 删除、聚合日志。
  - Web：cookie 会话（无 token localStorage/无 `?token=` WS）、PairPage、Settings 配对/Push 卡片、VitePWA `injectManifest` + `web/src/sw.ts`（必填 `web_push:8030`/`navigate`，notificationclick 读扁平 data.navigate）、192/512/maskable/apple-touch-icon、hash 深链审批。
  - 测试：Rust workspace 113 passed（protocol 18 / hostd 44 / server 50 / cli 1）；web vitest 7 files / 134；全项目 Playwright 175 passed / 56 skipped / 0 failed；对比度五态×明暗 ≥4.5；截图 12 张 + `ui-probes.json`。
- 未运行 / 上线前必做：
  1. **真机 iPhone HSWA + APNs 人工 walkthrough** 未跑（无真机 + 需 HTTPS 线上环境）；步骤见 `docs/deploy.md`（HTTPS 硬前提、Home Screen 安装、配对扫码、通知授权、点通知直达审批、过期/重装后启动补订阅）。
  2. 生产 `docker/server.env` 需配置 `PUBLIC_BASE_URL`、`VAPID_PRIVATE_KEY`（`scripts/gen-vapid.sh`）、`VAPID_SUBJECT`；无 HTTPS/公网基址与 VAPID 时 push `enabled=false`。
  3. 当前运行中的容器/服务仍是旧版本（P2/P4 均未部署）：部署时需重建 web + `docker compose build relay-server && up -d`（包含 P2 传输硬化）**并**重建/安装 `relay-hostd` 到 `~/.relay/bin`（P2 `host.hello` 首帧握手与 server 必须成对发布），否则旧 hostd 会被新 server 关闭。
- 后续：按路线图剩余 **P3 上下文层**（`context-events`，docs-first 协议草案待写）；P1/P2/P4 已完成归档。
- 关键文件：`docs/protocol.md`（P4 章节）、`docs/deploy.md`（HTTPS 硬前提 + VAPID）、`server/src/push.rs`、`server/src/db.rs`（app_sessions/pairing_codes/push_subscriptions）、`web/src/sw.ts`、`web/src/lib/pages/PairPage.svelte`、`web/tests/e2e/refresh-push-pair.spec.ts`。
