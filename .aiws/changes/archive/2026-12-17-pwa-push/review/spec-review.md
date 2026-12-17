# Spec Review — pwa-push (SRV-003 / WEB-082)

## 结论

**SPEC PASS WITH NOTES**（无 HIGH 阻断）

## 对照

- **需求来源与绑定**：proposal `Contract_Row: SRV-003, WEB-082`，单 `Req_ID: SRV-003`；`REQUIREMENTS.md` 411–438 行新增两段验收文本；`requirements-issues.csv` 追加两行 READY/TODO（收口翻 DONE）；`CHANGELOG.md` 记录 2026-12-17。
- **文档先行**：`docs/protocol.md` 已更新认证、路由、P4 表/常量/触发/payload/深链；`docs/deploy.md` 与 `.zh-CN.md` 强化 HTTPS 硬前提与 VAPID/PUBLIC_BASE_URL 步骤；`docker/server.env.example` 与 `scripts/gen-vapid.sh` 到位。
- **SRV-003**：所有条目在代码与测试中可定位（见 `evidence/backend-push-2026-12-17.md` 对照表）。测试覆盖配对单次/过期/重放/限流、Cookie HttpOnly/SameSite/Lax/Secure/Max-Age、logout 撤销及订阅删除、WS Cookie/Bearer、push config 无秘密、subscribe 校验/upsert/会话绑定、404/410 删除、500 保留与 failed 计数、payload 4096/3993/强制 navigate/脱敏/app_badge、coalesce/TTL/stale/exit 0 不推、队列满丢弃计数。
- **WEB-082**：4 个冻结 Frontend plan slots 均落地；e2e 覆盖配对卡生成/QR/链接/倒计时、配对深链成功、无效码、Push 同步手势订阅、iOS Safari tab 安装提示、深链审批展开、启动补订阅、退出登录；auth/connection/contrast 既有 spec 已按 Cookie 模型适配。全项目 Playwright 0 failed。
- **需求逐条偏差检查**：
  - 任务 5.2 字面提到“登录页保留密码/pair 入口切换”，实现为登录页保留密码登录、配对入口为设置页卡片与 `/#/pair?code=` 深链；SRV-003/WEB-082 正文未要求登录页额外配对 tab，且冻结 Frontend plan 的 4 slots 未包含登录页切换，故不算遗漏；如需要可在后续增加登录页输入配对码入口。
  - `docs/protocol.md`/`requirements` 中退出通知 navigate 使用 `?focus=exit&seq=<seq>`，审批通知 `?focus=approval&req=<request_id>`；对带 `request_id` 的 `run.awaiting_input`（含 hostd prompt 场景）分类为审批型 await，与既有 server 将带 request_id 的 awaiting_input 落为 `awaiting_approval` 一致；无 request_id 的输入走 `?focus=input&seq=<seq>`。
  - 真机 iPhone HSWA/APNs 手工 walkthrough 未运行（无真机与 HTTPS 线上环境），已列入 verify 的“未运行”并写入部署文档步骤；属人工验收，不伪造通过。
- **非目标**：未引入多用户、区域/多节点 relay、ntfy 强依赖、WebAuthn/passkey；未新增运行时依赖到 web（仅 PWA 图标资源）；服务端新增 crate 限定为 `sad-web-push`/`qrcode`。

## 收口建议

归档前保持 evidence 路径与 requirements 翻转一致；归档后 SRV-003 / WEB-082 `Impl_Status=DONE`、`Evidence` 指向本 change 归档后的 `verify-2026-12-17.md`。
