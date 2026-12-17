# P4 前端证据：配对 UI / Cookie 会话 / injectManifest SW / 深链审批（2026-12-17）

## 范围

- 认证 store（`web/src/lib/stores/relay-store.svelte.ts`）
  - 去除 token/keepSignedIn 持久化；`relay.auth.v1` 只保留 username / rememberPassword（可选 password），迁移时清理旧 token 字段。
  - 启动 `bootstrap()` 调 `GET /health` → `GET /auth/session` 恢复 Cookie 会话；`#openAppWebSocket()` 固定连接 `/ws/app`（无 `?token=`）；所有 HTTP 请求同源带 Cookie（`fetchWithTimeout` 默认 `credentials: "same-origin"`）。
  - 401/4401 `#expireSession()` 清会话回登录页并保留 pending deep link；登录页错误横幅显示“登录已过期”（不再依赖已卸载 PageShell 的 Toast）。
  - 组件 `token` prop 统一改为 `authenticated: boolean`（App/SessionsPage/SessionDetail/SessionList/EventLog/HostDiagnostics/HostDiagnostics/SessionSelector）；`SessionSelector` 去掉唯一真实 Bearer fetch，改为同源 Cookie。
  - 新增 `logout()`（POST /auth/logout）、`startPairing()`、`completePairing(code)`、`clearPairingRoute()`，以及 push 状态/动作 `initPush()`/`loadPushConfig()`/`bootstrapPushSubscription()`/`subscribePush()`/`unsubscribePush()`；`subscribePush` 在用户手势内同步调用 `pushManager.subscribe({userVisibleOnly:true, applicationServerKey})`。
  - 深链：`parseHashRoute` 解析 `#/pair?code=` 与 `#/r/<run_id>?focus=approval|input|exit&req/seq`；`selectSession` 在无 awaiting 缓存时按 run 的 pending_* 合成 awaiting，支持 `?focus=approval&req=<id>` 打开既有 ApprovalModal 并展开参数；缺失 run/审批给 toast 并清 hash。
- 页面/组件
  - `web/src/lib/pages/PairPage.svelte`：`data-testid="pair-route"`，loading/success/error 状态，错误文案“配对码无效或已过期”，返回登录清 hash。
  - `SettingsPage.svelte`：新增 `data-testid="pairing-card"`（生成配对码 / QR `role=img aria-label=配对二维码` / 复制链接 / 剩余有效期 / 过期重生成 / 错误）与 `data-testid="push-card"`（不支持 / 服务端 disabled / iOS Safari tab 安装提示 / 权限拒绝 / 已订阅 / 订阅中 / 错误）；账号卡片注明 30 天 HttpOnly Cookie；退出登录调用 `/auth/logout`。
- PWA / Service Worker
  - `vite.config.ts`：VitePWA 切 `injectManifest`，`srcDir: src`、`filename: sw.ts`，manifest 名称/主题/standalone/192+512+maskable 图标；dev proxy 增加 `/pair`、`/push`。
  - `web/src/sw.ts`：预缓存、导航 fallback、`push` 经 `parsePushPayload` 校验 `web_push:8030` + 必填 `title`/`navigate` 才 `showNotification`（缺失忽略）；`notificationclick` 读取扁平 data 中的 `navigate` 聚焦/导航或 `openWindow`；`pushsubscriptionchange` 重新读取 `/push/config` 并重订阅；可选 `setAppBadge`。
  - `web/src/lib/sw-push.ts`：纯函数 `parsePushPayload` + 单测 `sw-push.test.ts`。
  - `web/index.html`：`viewport-fit=cover`、apple-mobile-web-app 元标记、theme-color、favicon/apple-touch-icon；`web/public/icons/*` 生成 192/512/maskable/apple-touch-icon。
- e2e fixture / specs
  - `web/tests/e2e/fixtures/app.ts`：Bearer-only 改为 `relay_session` Cookie 会话模型，同时兼容 Bearer header；新增 `/auth/session`、`/auth/logout`、`/pair/start`、`/pair/complete`、`/push/config`、`/push/subscribe`、`/push/unsubscribe`；`?e2e_push=1` 注入 mock serviceWorkerRegistration/pushManager（记录 `__e2ePushCalls` / `__e2ePushSubscribes` / `__e2ePushUnsubscribes`，强制 Notification.permission=granted）；`?e2e_push_existing=1` 启动即存在订阅以验证静默重绑定。
  - 新增 `web/tests/e2e/refresh-push-pair.spec.ts`（desktop-only 8 用例）：配对卡片生成 QR/链接/倒计时；配对深链成功进会话且 localStorage 无 token；无效码错误；Push 订阅同步手势 + 65 字节 key + POST；iOS Safari tab 只显示安装提示；深链审批展开参数；启动静默补订阅；退出登录撤销 Cookie。
  - `refresh-connection.spec.ts` 的 4401 用例适配为“清会话回登录页 + 登录已过期”；`auth.spec.ts` 改为 Cookie 刷新恢复且 localStorage 无 token；`refresh-contrast.spec.ts` 设置态点击生成配对码后审计。

## 已跑门禁

- `cd web && bun run test:unit` → **7 files / 134 tests passed**（新增 sw-push 与 P4 utils 用例）。
- `cd web && bun run build` → 153 modules；CSS **101.02 kB**（gzip 14.10）、JS **509.68 kB**（gzip 100.78，map 949.98）；`dist/sw.mjs` 4.98 kB（gzip 1.72）→ 经典脚本 `dist/sw.js`（`parsePushPayload` 内联，无 import/export），`dist/registerSW.js` 注册 `/sw.js`，manifest 3 图标；precache 13 entries 609.48 KiB。仅保留既有 SessionDetail 未使用 output-* props 警告。
- `node node_modules/@playwright/test/cli.js test` 全项目 → **175 passed / 56 skipped / 0 failed**（7.1m；desktop 全量 + tablet/mobile 非跳过用例；跳过项为 desktop-only viewport-matrix/perf/contrast/connection/push 用例在 tablet/mobile 的 `test.skip`）。
- 截图/DOM 探针（`.aiws/changes/pwa-push/evidence/shots/` 12 张 + `ui-probes.json`）：1440×960 / 768×1024 / 390×844 × {settings pairing+push、pair error、deep-link approval}
  - 所有状态 document == viewport，无整页溢出。
  - 1440/768 pairing 卡 520×487 / 520×490，390 为 366×490；QR 220px（390 为 200px）；按钮高 44px；pair error 卡 410×256（390 358×256）；approval dialog 550×360（390 358×360），`.approval-details` 展开，初始焦点“取消”。
  - Pair 页 0 `.brand` / 0 searchbox；深链 detail 1 `.brand` / 1 searchbox。
- 对比度：`refresh-contrast.spec.ts` 五态 × 明暗主题 ≥4.5 通过（settings 态含 pairing QR 展开；push 卡片默认态同屏被审计）。
- ui-gate：**未运行**（`ui-gate.mjs` 是静态 HTML 页形状，本应用为 Svelte CSR SPA；以 Playwright DOM/对比度探针与截图为证据）。
- 真机 iPhone HSWA（Home Screen Web App）+ APNs Web Push 人工 walkthrough：**未运行**（本环境无真机；需 HTTPS 部署后按 `docs/deploy.md` 验证，见 `verify-2026-12-17.md`）。

## 视觉计划对照要点

- 4 个 slot 均落地：`pairing-card`（Settings）、`pair-route`（`#/pair?code=`）、`push-card`（Settings）、`deep-link-approval`（复用 ApprovalModal）。
- 复用既有 light/dark token，无新增 hex/依赖（新增仅 PWA 图标资源与纯 SVG/QR 服务端输出）。
- 可测状态：pairing idle/loading/ready/copied/expired/error；pair-route loading/success/error；push unsupported/server-disabled/install-hint/denied/subscribed/default/busy/error 均有中文文案与可定位元素；错误态 `role=alert`。
- 键盘/读屏：配对 QR `role=img` + `aria-label=配对二维码`；倒计时 `aria-live=polite`；push 按钮 `aria-busy`；ApprovalModal 既有 focus trap/Esc/焦点归还；390/768/1440 无横向溢出。
