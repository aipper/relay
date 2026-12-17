# Quality Review — pwa-push

## 结果

**QUALITY PASS**（无 HIGH；无遗留调试文件）

## 代码与安全审查

- **认证边界**：Cookie 为 256-bit 随机 token 的 sha256 入库；Cookie `HttpOnly; SameSite=Lax; Path=/`，`X-Forwarded-Proto: https` 时加 `Secure`；logout 事务撤销并删除其 push_subscriptions；过期/撤销在 `/auth/session`、HTTP API、`/ws/app` 全部被拒；CLI 的 Bearer（query/header）保留。
- **XSS/注入面**：配对 QR 为服务端 `qrcode` SVG（`currentColor`/transparent，无脚本）；前端 `{@html pairingResult.qr_svg}` 仅接受服务端响应；`PairPage` 不渲染任意 HTML；push body 仅由 DB 的 `pending_op_tool`（净化工具名）或固定 exit_code 拼接，不含 prompt/args；`data` 仅 `{run_id, kind, seq}`。
- **推送 DoS/边界**：触发队列 256 满丢最旧并计数；coalesce 1 s 防突发；每订阅 HTTP 10 s 超时且 worker 串行发送，不阻塞 host/app WS；payload 构建时先按 200 字截 body，再循环缩短至 ≤ min(4096,3993)，title/navigate 不截断；`allow_insecure` 仅测试/显式 env。
- **日志隐私**：`push.rs` 无 endpoint/keys/payload/title/body 日志；配对/订阅 handler 无敏感日志；只在 disabled 原因与聚合计数输出（sent/failed/deleted/coalesced/skipped_stale/queue_dropped）。
- **前端会话**：已全仓 grep 确认无生产代码读取/写入 `relay.token`、`Authorization: Bearer`、`?token=`（仅 store 构造器清理旧 localStorage 字段与 fixture 兼容 Bearer）；HTTP 401 与 WS 4401 统一 `#expireSession` 回登录页并保留 deep link。
- **SW 正确性**：`parsePushPayload` 对缺 `title`/`navigate` 或非 8030 返回 null，push handler 不调用 `showNotification`；`notificationclick` 已修复为直接读扁平 `notification.data.navigate`（不再误用入站解析器）；构建产物为经典脚本无 import/export。
- **深链**：`selectSession` 在无 awaiting 缓存时由 run 的 pending_* 合成 awaiting，避免仅依赖最后一条消息 hydrate 的早退缺陷；`?focus=approval` 设 `approvalModalShowArgs` 展开参数，超时/缺失给 toast 并清理状态。
- **测试质量**：
  - 服务端新增 `mobile_session_and_push_helpers_migrate_idempotently`、`push::tests` 6 项、集成 `pairing_creates...`、`login_sets_http_only_cookie...`、`pair_complete_is_rate_limited`、`push_config_subscribe...`、`host_triggers_push...`（含 404/410/500、脱敏头断言、exit 0/2、stale 跳过）。
  - 前端新增 `sw-push.test.ts` + utils P4 用例（134 tests）；e2e 适配 Cookie 并新增 8 个 P4 用例 + 启动补订阅。
  - 全项目 Playwright 175 pass / 56 skip / 0 fail。

## 审查中发现并已修复的问题

1. `hostd` rpc / `server` 测试 fixture 漏字段：`test_cfg`/`AppState` 新增 push 配置与 `PushService` 后编译失败 → 同步更新并让 `spawn_test_server_with_cfg` 启动 worker。
2. 测试订阅 key 为伪随机（非法 ECE）导致发送失败 → 改用 `sad-web-push` 测试 fixture 的合法 p256dh/auth。
3. `push::trigger_queue_drops_oldest_when_full` 初次插入落在前一个测试函数体内（nested fn 未运行）→ 移到顶层测试模块后确认执行并通过。
4. 404/410 集成测试未覆盖其它失败保留订阅与 `failed` 计数 → MockPush 增加 `/fail` 500 路径并断言订阅保留、`failed>=1`，同时验证 404/410 被删。
5. SW `notificationclick` 误用 `parsePushPayload(event.notification.data)` 永远 null → 改为直接读取 `data.navigate`。
6. 4401 e2e 断言旧 `.conn-badge[data-issue=auth]` 与 P4 清会话回登录页语义冲突 → 改为断言登录表单 + 登录已过期 + badge 消失；并修复“登录已过期”仅走 Toast（登录页已卸载 PageShell 不可见）→ `#expireSession` 写入 `lastError` 由 LoginPage 错误横幅展示。
7. `SessionSelector` 重写丢失 `.session-item` class 导致 `session-switch.spec` 超时 → 恢复 class。
8. `refresh-contrast.spec` 设置态未覆盖 pairing QR 展开 → 扩展点击生成配对码后审计。
9. 文档中 push TLS 术语写成 `ALPN` 与 navigate 说明不准确 → 修正为 Proxy/X-Forwarded-Proto 与 permission/prompt/exit 三类 URL。

## 已知限制 / 后续

- 单进程内存 push 队列/限流器，不支持多实例共享（当前单容器部署匹配）；未来多节点需外置队列/limiter。
- 真机 iOS HSWA + APNs 人工 walkthrough 未运行（无真机/HTTPS 线上环境），已列 verify 未运行项与部署手册步骤。
- 推送订阅在 VAPID 公钥轮换时不会主动清理，需等 provider 404/410（文档已注明；未做轮换 UI）。
- 任务 5.2 的登录页额外配对入口未做（需求/冻结计划均无此 slot）；配对通过设置页卡片与 `/#/pair?code=` 链接完成。
