# WEB-076 验证证据：PWA 死会话提示 + 一键新建

- Change: host-run-resilience（分支 `change/host-run-resilience`）
- Req: WEB-076；契约：SRV-001（`POST /runs/:id/input` 未知 run → 410 `unknown_run`；stale run → 410 `stale_run`）
- 日期：2026-09-21；范围：仅 `web/`（实现 + 用例），未碰 server/hostd/scripts/docs，未 commit

## 实现要点

- 发送链路：PWA 文本消息原走 WS `run.send_input` fire-and-forget（死会话被服务端静默丢弃——WS 版 204 陷阱）。
  现经 store 集中入口 `postRunInput()` 走 `POST /runs/:id/input`（成功 204 下发语义与原来一致：服务端同样转发 `run.send_input` 给 host）。
  410 处理只在这一处：`unknown_run` → “会话不存在”，`stale_run` → “会话已结束”，记入 `deadSessionByRun[runId]`。
- 会话视图：`deadSessionByRun` 命中 → `SessionDetail` 顶部 `role=alert` 横幅（`data-testid=dead-session-banner`）+ “新建会话”按钮
  （`data-testid=dead-session-new`），调用既有 `startRun()`（`rpc.run.start`，未新增接口），成功后选中新会话、可直接发消息。
- stale 视觉：`statusLabel` 新增 `stale → 已结束 / kind=stale`（`app.css` 虚线 amber 徽标）；
  列表卡片 `data-stale="1"` 置灰（服务端 `status=stale` 与 410 标记的会话都覆盖）。
- 发送前确认：stale/已标记死亡会话的聊天/快捷/Modal 发送先弹确认框（`data-testid=stale-confirm`：仍要发送 / 新建会话 / 取消），正常会话零打扰。
- 附带两处兼容修正（均为 WEB-076 验收所必需）：
  1. `startRun()` 取新建 run id 时回退读 `data.result.run_id`（此前只读顶层 `run_id`，mock/部分 hostd 回包会选中空会话）。
  2. 删除 `run.started` 事件里对连接状态的写操作（`this.status = "running"` 无任何读取方，只会永久禁用发送按钮，导致新建会话后无法发消息）。

## 验证命令与结果

```sh
cd web && bun run build
# ✓ built in ~2.6s（vite build + PWA precache 5 entries）

cd web && bun run test:unit
# Test Files 5 passed (5) / Tests 105 passed (105)

cd web && ./node_modules/.bin/playwright test --project=desktop
# 37 passed (1.7m)，含新增 tests/e2e/dead-session.spec.ts 4 例：
#  - stale_run 410 → 会话已结束提示 → 点新建跳转到新会话（含列表 stale 置灰断言、新会话可直接发消息）
#  - unknown_run 410 → 会话不存在提示
#  - 死会话再次发送 → 先确认（取消关闭对话框）
#  - 正常会话 204 → 零打扰（无横幅、无确认框）
```

410 用 mock 覆盖，不依赖真实死会话：`tests/e2e/fixtures/app.ts` 的 fetch 桩新增
`POST /runs/:id/input`（默认 204；`window.__e2eInputGone` 可按 run 指定 410 reason），
`rpc.run.start` 桩同步把新建会话并入列表（支撑“跳转到新会话”断言）。
