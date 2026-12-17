# Change Proposal: pwa-push

> Title: 移动访问：PWA 配对会话 + Web Push + 深链审批（P4）
>
> Created: 2026-12-17T09:07:33Z

## Bindings

- `Change_ID:` pwa-push
- `Req_ID:` SRV-003
- `Problem_ID:` none
- `Contract_Row:` SRV-003, WEB-082
- `Plan_File:` .aiws/plan/2026-12-17_17-07-33-pwa-push.md
- `Evidence_Path:` .aiws/changes/pwa-push/evidence/
- `Change_Type:` full-stack

## 目标与非目标

**目标（路线图 P4 全部 7 项，预上线一次到位）：**
- 文档先行：`docs/deploy.md`（+ `.zh-CN`）写明 HTTPS 硬前提（Caddy / `tailscale serve`）；`docs/protocol.md` 定义配对/会话 Cookie、Push 订阅/VAPID、触发/coalesce/TTL/404·410 清理、声明式 payload 与深链。
- 配对与会话：保留单管理员密码登录 `/auth/login` + JWT（CLI/API）；新增一次性配对码 + 二维码 + `/#/pair?code=`，换取 30 天 HttpOnly `SameSite=Lax` `relay_session` Cookie（HTTPS 下 `Secure`）。浏览器 HTTP 与 `/ws/app` 用 Cookie 认证，不再把 token 写 localStorage 或 WS URL 查询；CLI 继续 Bearer JWT / query token。
- 服务端 Push：`push_subscriptions` 表 + `POST /push/subscribe` / `POST /push/unsubscribe`；VAPID 私钥入 env（`VAPID_PRIVATE_KEY`，可选 `VAPID_SUBJECT`），公钥 `GET /push/config`；使用 `sad-web-push 0.12`（纯 Rust HTTP/TLS 与声明式 Notification 构造）。
- 触发与载荷：仅对 `run.permission_requested` / `run.awaiting_input` / `run.exited{code≠0}` 触发；按 run 合并 + TTL 并在发送前复检当前 run/待审批状态（陈旧审批不推）；载荷 ≤4096 B，只带 `web_push: 8030`、`notification {title, body, navigate, app_badge}` 与最小 data（run_id/kind/seq），正文为脱敏单行摘要；push 端点 404/410 删订阅；日志仅聚合计数；push I/O 不阻塞 host/app WS。
- 前端：VitePWA `generateSW` → `injectManifest`，手写 `web/src/sw.ts`（`push` 必须带 `navigate`；`notificationclick` 聚焦已有窗口并导航）；manifest 补 192/512/maskable icons 与 `apple-touch-icon`；设置页配对卡片（二维码/复制链接/倒计时）与 Push 卡片（VAPID 公钥预取；订阅按钮在用户手势内同步 `pushManager.subscribe`；启动 `getSubscription()` 补订阅；Safari tab 未安装时显示安装提示而非订阅按钮）；配对路由与深链 `/#/r/<run_id>?focus=approval&req=<id>` 打开即定位 run 并预填审批。
- 文档/部署：根 `conf/env` 与 `docker/server.env.example` 注明 VAPID/Public base URL；`scripts/gen-vapid.sh`（若新增）产出 env 所需私钥；HTTPS 配置与真机手动验收步骤写入 docs。

**非目标：**
- P3 上下文层（真实 usage/compaction/clear/会话路径）；P5 以后清单；多用户/角色/团队；E2E 加密；原生 iOS/Android App、APNs/FCM 直接对接、自建 push gateway；内置 ntfy 客户端（仅文档给出可选 ntfy 一行 POST 捷径，不参与验收）；多设备管理 UI（仅当前会话退出/配对/过期清理）。
- 不重做既有 UI 布局/审批决策面/项目轴/性能；不改 server 传输限额实现（仅向 `RELAY_LIMITS` 增加 P4 常量并复用既有 close/限流/payload 机制）；不改 hostd 协议（P4 只依赖既有 host hello/凭据宽限）。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = SRV-003（服务端配对会话 + Push 订阅/触发/载荷），Contract_Row 同时覆盖 WEB-082（PWA 配对 UI + Cookie 会话 + injectManifest SW + 深链）。
- 问题修复：`Problem_ID` = none

## 验证计划

- Rust：`cargo fmt --check`、`cargo clippy --all-targets --all-features`、`cargo test --workspace`（含 protocol limits、db 迁移/配对/会话/push 订阅、WS cookie 认证、mock push endpoint 成功/404/410、payload 预算/合并 TTL/脱敏）。
- Web：`cd web && node node_modules/vitest/vitest.mjs run`、`node node_modules/vite/bin/vite.js build`、`node node_modules/@playwright/test/cli.js test`（desktop/tablet/mobile 全项目）。
- 证据：1440/768/390 配对/Push/深链截图与 DOM/对比度探针；真机 iPhone manual walkthrough 步骤与“未运行（无真机）”记录；遵循 `AI_WORKSPACE.md` 与 `REQUIREMENTS.md` 验收口径，并以 `AI_PROJECT.md` 为最高真值来源。
- 合同：`python3 .aiws/tools/requirements_contract.py validate`、`python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`。

## 已冻结决策

- **D1（用户确认 A）**：浏览器端采用「密码登录保留 + 配对码 + HttpOnly Cookie 应用会话」。配对码用于在手机上便捷把 PWA/设备关联到当前 relay server：桌面已登录后生成一次性码，二维码编码当前 server origin + `/#/pair?code=`；手机打开链接即向该 server 兑换 30 天会话，不把 token 放 URL/localStorage。CLI/API 继续 Bearer JWT。
- **D2 会话模型**：`app_sessions` 存 `id, token_hash, created_at, expires_at, last_seen_at, revoked_at`；cookie 值 32 字节随机 base64url，仅存 sha256；`/auth/logout` 撤销当前会话并清 cookie；`GET /auth/session` 返回 `{authenticated, username, expires_at}`；`/auth/login` 设置同一 cookie 并保留 `access_token` 响应体。`/ws/app` 优先 Bearer（query/header）否则 Cookie，会话过期 4401。Cookie `HttpOnly; SameSite=Lax; Path=/`，HTTPS 下 `Secure`。
- **D3 配对码**：32 字节随机 base64url 一次性码，仅存 sha256，TTL 5 分钟，使用后立即作废，`used_at` 记录；`POST /pair/start` 需已认证（cookie 或 Bearer），返回 `{code, url, qr_svg, expires_at}`；二维码由 server 用 `qrcode` crate 生成 SVG，不记日志；`POST /pair/complete {code}` 无认证但受 per-source 限流与单次校验，成功设置 Cookie 并返回 `{username, expires_at}`。配对 URL origin 取 `PUBLIC_BASE_URL`（可选 env）否则从请求 Host/Proto 推导。
- **D4 Push 表与 VAPID**：`push_subscriptions` 以 `endpoint` 唯一，关联 `app_session_id`（会话撤销/退出时删除该会话订阅）；`p256dh/auth` 仅存必要值，不记日志。`GET /push/config` 无需秘密返回 `{enabled, public_key, subject}`；`VAPID_PRIVATE_KEY` 为 32 字节 P-256 标量 base64url（`sad-web-push::from_base64_no_sub`），public_key 由私钥推导，避免双份配置不一致；缺失/非法私钥启动时报错（或按显式 `PUSH_ENABLED=0` 关闭？默认缺失即 `enabled=false` 且不启动发送，日志单行说明；**生产推荐必须配置**）。`VAPID_SUBJECT` 默认 `mailto:admin@localhost`。
- **D5 触发/合并/TTL**：仅 host 事件的 `run.permission_requested`、`run.awaiting_input`、`run.exited{code != 0}` 入队（同一事件序列内优先具体类型，去重）；`PushService` 内存按 run 合并，coalesce 窗口 1 s；flush 前查询 DB：审批/输入类要求 run 仍处于 `awaiting_approval`/`awaiting_input` 且待处理事件时间戳不超过 TTL（15 分钟）、request_id 仍匹配（陈旧/已处理不推）；`run.exited` 仅非 0 推一次。所有常量放 `protocol/src/limits.rs`（`pairing_code_ttl_secs=300`、`app_session_ttl_secs=2592000`、`push_payload_max_bytes=4096`、`push_coalesce_ms=1000`、`push_stale_ttl_secs=900`、`push_send_timeout_secs=10`）。队列有界，满时丢最旧并计聚合数；HTTP 发送在后台 worker（不阻塞 WS 循环）。`sad-web-push` 客户端 10 s 超时；`EndpointNotFound`(404)/`EndpointNotValid`(410) 删除订阅，成功更新 last_success_at；仅记录聚合计数（sent/failed/deleted/coalesced/skipped_stale/queue_dropped），不记 endpoint/keys/payload/标题正文。
- **D6 载荷**：`WebPushMessageBuilder::set_payload(ContentEncoding::Aes128Gcm, payload)`，`Notification::new(title, absolute_navigate_url)` + `body`（脱敏单行摘要 ≤200 字）+ `app_badge`（DB 统计 `awaiting_approval` 数）+ `tag = "relay-run-<run_id>"`；`data` 仅 `{run_id, kind, seq}`；取消设置默认 `dir/lang` 如需；序列化后若超 4096 B 再次截 body（保留 navigate 与标识）并重试直到 ≤4096 B，绝不截断/丢弃 `navigate`。`navigate` 绝对 URL `${PUBLIC_BASE_URL}/#/r/<run_id>?focus=approval&req=<request_id>`（exit 用 `?focus=exit&seq=<seq>` 或 `?focus=detail`）。`GET /push/config` 的 public_key 为 65 字节未压缩点 base64url 无 padding，客户端转 Uint8Array 传 `applicationServerKey`。
- **D7 SW 与订阅时序**：`VitePWA({ strategies: 'injectManifest', srcDir: 'src', filename: 'sw.ts', ... })`；`sw.ts` 处理 `push`：解析 Declarative payload，校验 `notification.title` 与 `notification.navigate` 必须存在（缺失则忽略并 **不**调用 `showNotification`，避免 WebKit silent-push 惩罚）；对标准/Chrome 路径调用 `showNotification(title, {body, tag, data:{navigate}, ...})`（若支持 declarative 重复调用会以相同 tag 替换，不产生双通知）；`notificationclick` 关闭、聚焦已有同源 window 后 `navigate` 到目标 URL，无窗口则 `openWindow`。Web 端订阅点击同步调用 `pushManager.subscribe({userVisibleOnly:true, applicationServerKey})`（key 必须提前从 `/push/config` 预取），再等待结果 POST `/push/subscribe`；每次启动若 push enabled 且支持则 `getSubscription()` 并静默重 POST 订阅；`Safari tab`（无 standalone）显示安装提示不显示订阅按钮；manifest 加 icons 192/512/maskable + `apple-touch-icon` 180，`index.html` 加 `viewport-fit=cover` 与 apple standalone 元标记。
- **D8 深链路由**：新增最小 hash router 解析 `#/pair?code=` 与 `#/r/<run_id>?focus=approval&req=<id>`（及其它已有 view 顶层不破坏）；未登录时记住 pending deep link，登录/配对成功后应用；加载会话列表后选中 run 并订阅，待 `selectedAwaiting` 满足 approval 且 `request_id == req`（或未带 req）时自动打开 ApprovalModal 且参数展开/预填；找不到 run/审批显示 toast 并回会话列表。不引入 Svelte 路由依赖。
- **D9 边界**：不改 `docs/protocol.md` 中既有字段语义；P4 新增字段/端点均为 additive 文档协议；预上线期可断式把浏览器认证从 localStorage JWT 迁到 Cookie，但 CLI/API Bearer 保持兼容；`/ws/app?token=` 仍支持 CLI 现有 `ws-approve`/`ws-deny`。
- **D10 测试策略**：server 单测/集成：cookie 会话、pair 单次/过期/限流、/ws/app cookie 认证与 4401、push_subscriptions 约束、payload 构造/≤4096/navigate 必填/摘要脱敏、触发合并/TTL/陈旧跳过、404/410 删除（本地 mock push endpoint + allow_insecure 测试开关）；web vitest（hash 解析、push helper、session 状态）；Playwright fixture 模拟 cookie 会话 + pair + push config/订阅 + SW/deep-link 路由；真机 iPhone walkthrough 记为 manual（本环境无真机，evidence 记录未运行原因与步骤）。
