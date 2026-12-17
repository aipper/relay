# P4 后端证据：配对码 / Cookie 会话 / Web Push（2026-12-17）

## 范围

- `docs/protocol.md`、`docs/deploy.md`、`docs/deploy.zh-CN.md`：新增配对、`app_sessions`、`pairing_codes`、`push_subscriptions`、`/auth/session`、`/auth/logout`、`/ws/app` Cookie/Bearer 双认证、`/pair/*`、`/push/*`、触发/合并/TTL/404·410、Declarative Web Push payload、P4 limits 表与 HTTPS 硬前提。
- `docker/server.env.example` 增加 `PUBLIC_BASE_URL`、`VAPID_PRIVATE_KEY`、`VAPID_SUBJECT` 注释样例；`scripts/gen-vapid.sh` 生成 32 字节 P-256 标量 base64url（43 字符，本地执行验证）。
- `protocol/src/limits.rs`：`pairing_code_ttl_secs=300`、`app_session_ttl_secs=2592000`、`push_payload_max_bytes=4096`、`push_coalesce_ms=1000`、`push_stale_ttl_secs=900`、`push_send_timeout_secs=10`、`push_queue_capacity=256` 与 Duration 辅助方法，单测锁定。
- `server/src/config.rs`：`PUBLIC_BASE_URL`、`VAPID_PRIVATE_KEY`、`VAPID_SUBJECT`、测试用 `RELAY_PUSH_ALLOW_INSECURE`。
- `server/src/db.rs`：新增 `app_sessions`（仅存 token sha256）、`pairing_codes`（仅存 code sha256、5 分钟、单次）、`push_subscriptions`（endpoint UNIQUE，绑定 `app_session_id`）及索引；配对创建/事务消费、session 校验/撤销/过期数据清理、订阅 upsert/按会话删除/列表、pending approval 计数。迁移幂等。
- `server/src/push.rs`：`PushService` 仅当合法 VAPID 私钥与 `PUBLIC_BASE_URL` 同时存在时启用；公钥由 `sad-web-push 0.12` `PartialVapidSignatureBuilder::from_base64_no_sub().get_public_key()` 推导（65 字节 SEC1）；有界队列 256 + 满丢最旧计 `queue_dropped`；每 run 合并 1 s；发送前 DB 复检（审批需 `awaiting_approval` + `request_id` 匹配；输入需 `awaiting_input`；exit 仅 `exit_code != 0`），事件年龄 >15 min 计 `skipped_stale`；AES128GCM + VAPID（hyper-rustls，10 s 超时）；404/410 删除订阅并计 `deleted`，其它失败计 `failed`，成功更新 `last_success_at`；日志仅聚合计数。
- `server/src/main.rs`：`/auth/login` 保留 `access_token` 并设置 `relay_session` HttpOnly/SameSite=Lax/Path=/（`X-Forwarded-Proto: https` 时加 Secure）；`GET /auth/session`、`POST /auth/logout`（撤销 session + 删除其订阅 + 清 Cookie）、`POST /pair/start`（认证；QR SVG 由 `qrcode 0.15` 生成，`currentColor` 自适应主题）、`POST /pair/complete`（公开 + pre_auth 限流 + 单次消费 + 30 天 Cookie，返回 `{username, expires_at}`）、`GET /push/config`、`POST /push/subscribe`（仅 Cookie 会话，https endpoint/长度/空白校验，upsert 绑定当前会话）、`POST /push/unsubscribe`（仅当前会话 endpoint）；全部既有 HTTP handler 改为 Cookie 或 Bearer 双认证；`/ws/app` 接受 query Bearer / Authorization Bearer / `relay_session` Cookie；`handle_host_socket` 在事件预算与状态更新后接 `state.push.trigger_from_envelope`。
- `server/Cargo.toml` / `Cargo.lock`：新增 `sad-web-push = 0.12`（hyper-rustls）与 `qrcode = 0.15`；server dev-dependencies 沿用 `tokio-tungstenite` 做真实 WS/HTTP 集成测试。

## 验收对照（SRV-003）

| 项 | 实现/测试 |
|---|---|
| 配对码 5 分钟单次 + sha256 + 限流 + QR SVG | `pairing_creates_cookie_session_and_logout_revokes_it`（含重放/过期/非法码、QR `<svg`、`/#/pair?code=`、TTL）、`pair_complete_is_rate_limited`（401 → 429） |
| 30 天 HttpOnly SameSite=Lax Cookie（HTTPS Secure） | 同配对/login 测试断言 `HttpOnly`、`SameSite=Lax`、`Max-Age=2592000`；`login_sets_http_only_cookie_and_keeps_bearer_token` 断言 `X-Forwarded-Proto: https` 时含 `Secure` |
| `/auth/session`、`/auth/logout`、Cookie/Bearer 双认证、`/ws/app` 双认证 | `pairing_creates_cookie_session_and_logout_revokes_it`、`login_sets_http_only_cookie_and_keeps_bearer_token`；既有 38 个 server 测试继续通过 |
| 会话撤销/过期不可再用 | logout 后 WS 重连带撤销 Cookie 被拒；DB `find_valid_app_session_by_token_hash` 过滤 `revoked_at` 与 `expires_at` |
| `/push/config` 不泄密、拒绝私钥/非法输入 | `push_config_subscribe_and_session_binding`（`public_key` 87 字符、无 `private_key`；Bearer 不能订阅；ftp 拒绝；key 过短拒绝；跨会话 unsubscribe 无效）；`push::tests::push_disabled_when_key_or_base_missing_or_invalid` |
| 订阅 upsert/清理/按会话删除 | `mobile_session_and_push_helpers_migrate_idempotently`、`push_config_subscribe_and_session_binding`、404/410 测试 |
| 触发仅 3 类 / coalesce / 15 min 陈旧跳过 / exit 0 不推 | `host_triggers_push_coalesces_and_deletes_404_410_subscriptions`：permission+awaiting_input 合并、stale 事件（ts -1000 s）跳过、exit 0 不推、exit 2 推送；`push::tests::trigger_queue_drops_oldest_when_full` 队列满计数 |
| payload：`web_push:8030`、必填 title/navigate、body ≤200 脱敏、app_badge、data、≤4096 B / 3993 plaintext | `push::tests::payload_keeps_navigate_and_caps_body_and_size`、`payload_requires_absolute_navigate_and_title`、`token_and_base64url_lengths`；集成测试断言 mock 收到 `content-encoding: aes128gcm` 与 `Authorization: VAPID ...`，且请求头不含 prompt/args 秘密文本 |
| 成功更新 last_success_at；失败保留订阅并计数 | 集成测试 `/ok` 更新 `last_success_at`、`/missing`（404）与 `/gone`（410）被删除、`/fail`（500）保留且 `failed >= 1` |
| 日志无敏感数据 | 代码审计：`server/src/push.rs` 仅有 disabled 原因与聚合计数 `tracing::info!`，无 endpoint/keys/正文/标题；`server/src/main.rs` 配对/订阅 handler 无敏感日志 |

## 已跑门禁

- `cargo fmt && cargo fmt --check` → exit 0
- `cargo clippy --all-targets --all-features` → exit 0（仅 warning，既有风格类 + 测试中一处 `useless_format`；无 error）
- `cargo test --workspace` → **113 passed / 0 failed**：`relay-cli` 1、`relay-hostd` 44、`relay-protocol` 18、`relay-server` 50；doc-tests 0
- `scripts/gen-vapid.sh` 本地执行 → 输出 43 字符 base64url（可解码为 32 字节）
- `python3 .aiws/tools/requirements_contract.py validate` → OK（随总体验证复跑）

## 未运行/限制

- 未对真实 Apple/Google/FCM 推送服务发送：本地使用 `MockPush` TCP endpoint 验证 HTTP 请求、AES128GCM 头、VAPID Authorization、404/410/500 行为；真实推送需要 HTTPS 部署 + 真机订阅。
- 未做 VAPID 密钥轮换流程（当前重启读取 env；私钥不落库；轮换需重新生成并重启，订阅不会自动失效直到 provider 返回 404/410）。
- 未实现跨实例共享限流/推送队列（单进程内存队列与 limiter，符合当前单节点 relay-server 部署模型）。
