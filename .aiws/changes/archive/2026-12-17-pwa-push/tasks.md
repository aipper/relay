# Tasks: pwa-push

> Title: 移动访问：PWA 配对会话 + Web Push + 深链审批（P4）
>
> Created: 2026-12-17T09:07:33Z

## 0. Preflight

- [x] 0.1 阅读路线图 P4、`docs/protocol.md`、server/web/PWA 配置现状；确认 worktree clean，基于 `main` 切 `change/pwa-push`
- [x] 0.2 基线数字落盘 `.aiws/changes/pwa-push/evidence/baseline-2026-12-17.md`
- [x] 0.3 SRV-003 + WEB-082 合同行、REQUIREMENTS.md、CHANGELOG、proposal/tasks/plan（含冻结 `## Frontend plan`）落盘

## 1. 文档先行

- [x] 1.1 `docs/protocol.md` 更新：配对码/`app_sessions`/HttpOnly cookie 会话与 `/ws/app` 双认证、`/auth/session`/`/auth/logout`、`/pair/start`/`/pair/complete`、`push_subscriptions`、`/push/config`/`subscribe`/`unsubscribe`、触发/合并/TTL/404·410、Declarative Web Push payload 与深链、P4 limits 常量
- [x] 1.2 `docs/deploy.md`（+ `.zh-CN.md`）、`docker/server.env.example`、`scripts/gen-vapid.sh`：HTTPS 硬前提（Caddy/tailscale serve）、VAPID 私钥/Subject/Public base、本机/真机验证步骤与 ntfy optional 一行捷径

## 2. protocol limits 与共享契约

- [x] 2.1 `protocol/src/limits.rs` 增加 P4 单表常量（pairing TTL 5 min、session TTL 30 d、push payload 4096 B、coalesce 1 s、stale TTL 15 min、send timeout 10 s）并锁定单测
- [x] 2.2 需要时新增 `protocol` 共享纯函数/类型（deep-link 构造/解析或 push payload budget 辅助）与 round-trip 单测

## 3. server 数据/认证/Cookie 会话

- [x] 3.1 `server/src/db.rs`：`app_sessions`、`pairing_codes`、`push_subscriptions` 表迁移（幂等、外键/唯一/索引）；helper：pair 创建/消费（单次+hash+过期）、session 创建/查找/撤销/清理、push 订阅 upsert/list/删除/按 session 清理、pending approval 计数
- [x] 3.2 `server/src/config.rs`：`PUBLIC_BASE_URL`、`VAPID_PRIVATE_KEY`（P-256 base64url，缺失则 push disabled）、`VAPID_SUBJECT`（默认 mailto）；构造并校验 VAPID public key（`sad-web-push` 派生）
- [x] 3.3 `server/src/main.rs` HTTP/auth：`/auth/login` 加 HttpOnly cookie 并保留 `access_token`；新增 `/auth/session`、`/auth/logout`、`/pair/start`（认证+QR SVG）、`/pair/complete`（无认证+限流+单次）；统一 HTTP handler 接受 cookie session 或 Bearer JWT；`/ws/app` 支持 cookie 或 Bearer query（CLI 保留），会话过期/撤销 4401
- [x] 3.4 server 单测/集成：pair 单次/过期/重放/非法码、cookie 会话 30d TTL/logout 撤销、cookie 认证 HTTP+WS、Bearer 兼容、QR SVG 生成、限流

## 4. server push

- [x] 4.1 `server/src/push.rs`（或同模块）：`PushService`/worker + 注入式 HTTP transport 或 `sad-web-push` client（测试 allow_insecure）、payload builder（`web_push:8030`、必填 title/navigate、脱敏单行正文、app_badge、`data {run_id,kind,seq}`、≤4096 B、navigate 不截断）与聚合 metrics
- [x] 4.2 `GET /push/config`、`POST /push/subscribe`（校验 https endpoint/keys 长度/upsert）、`POST /push/unsubscribe`；订阅与会话绑定并在 logout/撤销/过期清理时删除
- [x] 4.3 触发接线：`handle_host_socket` 仅对 permission_requested/awaiting_input/exited{code≠0} 入队；per-run coalesce 1s；flush 前 DB 复检 run 状态/待审批 request_id/15 min TTL；404/410 删除订阅；不阻塞 WS；日志只聚合计数
- [x] 4.4 server 测试：mock push endpoint 接收 (aes128gcm + VAPID auth) 成功/404/410 行为、payload ≤4096/强制 navigate/脱敏、coalesce/TTL/陈旧审批跳过、exit 0 不推、队列满/发送失败计数、日志不含 endpoint/keys/正文

## 5. web 会话、配对、SW、深链

- [x] 5.1 前端会话改造：`relay-store` 去除 token localStorage 持久化（保留 username/rememberPassword 可选兼容）；启动调用 `/auth/session` 恢复 Cookie 会话；所有 fetch `credentials:"same-origin"`（或默认）；`/ws/app` 不带 token query；401/4401 清会话回登录并保留 deep link；`/auth/logout`
- [x] 5.2 配对 UI + 路由：Settings 配对卡片（生成码、QR SVG、复制链接、倒计时/过期、错误/loading）；`#/pair?code=` 路由展示配对页并自动 `/pair/complete`，成功进会话、失败给重试/返回登录；登录页保留密码/pair 入口切换
- [x] 5.3 Push + SW：VitePWA `injectManifest` + `web/src/sw.ts`（push 校验 navigate、showNotification fallback、notificationclick 聚焦/导航，缺失 navigate 忽略）；manifest icons 192/512/maskable + apple-touch-icon；Settings Push 卡片（预取 `/push/config`、同步 `pushManager.subscribe`、启动 `getSubscription()` 补订阅、Safari tab 安装提示、权限拒绝/服务端 disabled 状态）
- [x] 5.4 深链审批：hash 解析 `#/r/<run_id>?focus=approval&req=<id>`，未认证保留，恢复后选 run+订阅，匹配 waiting request 自动打开 ApprovalModal 预填；缺失 toast 回列表；不新增路由依赖
- [x] 5.5 web 单测 + Playwright：fixture 模拟 cookie session/pair/push 配置与订阅；vitest hash/push helper；新 e2e 覆盖配对、cookie 恢复、SW 文件约定、订阅同步调用 stub、Safari tab 安装提示、深链审批；适配既有 auth/localStorage 测试断言
- [x] 5.6 `cd web && node node_modules/vitest/vitest.mjs run`、`node node_modules/vite/bin/vite.js build`、Playwright 全项目 desktop/tablet/mobile 全绿

## 6. 验收、截图与交付

- [x] 6.1 1440/768/390 截图 + DOM/对比度/可访问性探针：设置配对/Push 卡片、配对页（含过期/错误）、深链审批打开态；ui-gate 不适用说明
- [x] 6.2 全门禁：`cargo fmt --check`、`cargo clippy --all-targets --all-features`、`cargo test --workspace`、`cd web` unit/build/Playwright、`requirements_contract.py validate`
- [x] 6.3 写 `evidence/verify-2026-12-17.md`、真机 iPhone manual walkthrough 记录（未运行原因）、`review/spec-review.md`、`review/quality-review.md`
- [x] 6.4 `ws_change_check.py --strict --check-evidence --check-scope` 通过；提交、ff 合并 main、归档、SRV-003/WEB-082 翻 DONE
