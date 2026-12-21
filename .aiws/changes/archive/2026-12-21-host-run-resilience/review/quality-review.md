# Quality Review — change/host-run-resilience

- 日期：2026-09-21（UTC）
- 范围：SRV-001（server 410 契约 + stale 标记/恢复）/ HST-024（keepalive 脚本 + watchdog）/ WEB-076（PWA 死会话提示 + 一键新建）
- 证据输入：`evidence/srv-001-verify.md`、`evidence/hst-024-verify.md`、`evidence/web-076-verify.md`（只读，未跑长测试）
- 结论：**通过（附 2 Warning + 3 Info 跟进项），无 Critical blocker。**

## 审改动

### server/src/main.rs — classify_input_target / is_host_offline / 410 分支
- 三分支契约兑现：未知→410 `unknown_run`，stale 或 host 离线→410 `stale_run`（附带 `mark_stale_runs_for_host`），正常→204 转发。`Unknown` 分支不触发 mark（`if let Some` 守卫）✓。
- 边界：
  - host 在 live 边缘抖动：`is_host_offline` 先查 `hosts_tx` 在线连接，有连接即判在线（fail-open），抖动窗口内不会误标 stale ✓。反之连接刚断、last_seen 仍新鲜时也判在线，直到超阈值——符合"阈值即 grace period"语义。
  - run 表无行：`get_run → None → Unknown → 410 unknown_run` ✓。
  - last_seen 解析失败：`is_host_offline` 返回 false（判在线）；watchdog 侧 `unwrap_or(-1)` 同样判在线。两处一致，fail-open 可接受（见 Info-2）。
  - 阈值 0/非法值：`config.rs` `.filter(|v| *v > 0).unwrap_or(60)`，`""`/非数字/0 均回默认 60 ✓。watchdog 用启动时快照 `watchdog_stale_secs`，与 `is_host_offline` 的实时读在运行期改 env 会不一致——env 本来就是启动时读，无实际影响。
- 并发写安全：`mark/unstale` 均为单条 `UPDATE ... WHERE`，SQLite 语义原子；`http_send_input` 的 Stale 分支每次命中都 fire 一次 UPDATE（即使已 stale），幂等但多余写——可接受，未记 finding。

### server/src/db.rs — mark/unstale
- `mark_stale_runs_for_host` 只动 `running/awaiting_input/awaiting_approval`，不碰 `exited` ✓。
- `unstale_runs_for_host` 把 `stale→running` 一刀切（见 Warning-1）。

### server/src/config.rs — 阈值解析
- `trim + parse::<u64> + >0 + 默认 60`，四种非法输入（空/空格/非数字/0）全覆盖。无单测直测该函数（见 Gaps）。

### scripts/hostd-keepalive.sh
- 退避：1s 起指数翻倍、上限 30s（`KEEPALIVE_BACKOFF_MAX` 可配）、稳定 60s 清零；可中断 sleep 响应 TERM/INT ✓。
- 日志：监督日志 + hostd 日志双落盘，`KEEPALIVE_STDOUT_IS_LOG=1` 去重已复验 ✓。
- secret 经 env：`HOST_TOKEN` 无默认值、空值只 WARN 不写死 ✓。`SPOOL_DB_PATH` 多实例隔离注释到位 ✓。
- 小瑕疵：`BACKOFF_MAX`/`STABLE_SECS` 未校验非数字输入（`KEEPALIVE_BACKOFF_MAX=abc` 会算术报错），见 Info-3。

### web — 410 集中处理
- `postRunInput()` 是唯一 HTTP 410 处理点；`sendChatInput` / `sendQuickInput` / `sendInputModalText` 三条发送链路发送前均经 `ensureRunAliveForSend()` 确认框，实际发送均收敛到 `#sendInput → postRunInput` ✓。"唯一入口"宣称对 **HTTP 文本输入链路**成立。
- 漏网点：`sendDecision`（审批 approve/deny）与 `queueStdin` 仍走 WS（`run.permission.*` / WS stdin），死会话下被服务端静默丢弃、无 410 反馈——见 Warning-2。
- 附带两处兼容修正（evidence 已声明，复核通过）：`startRun()` 回退读 `data.result.run_id`；删除 `run.started` 事件里无读取方的 `this.status = "running"` 写操作（该写操作曾永久禁用发送按钮）。

## Findings

- [Warning] QUALITY — `unstale_runs_for_host` 状态丢失：恢复时 `stale→running` 一刀切，原 `awaiting_input` / `awaiting_approval` 的等待语义丢失（pending_request_id 行还在，但 status 不再是等待态）。建议恢复时只改"本次标 stale 的行"，或恢复为标 stale 前的原 status（需加列/日志记录）。
- [Warning] QUALITY — WS 审批/stdin 链路无死会话反馈：`sendDecision` / `queueStdin` 走 WS，死会话下静默丢弃，与 HTTP 链路的 410 横幅体验不一致。建议二选一：(a) 审批/中断按钮在 `isSelectedRunStale` 时同样弹确认；(b) 文档注明 WS 链路不在 410 契约内。
- [Info] QUALITY — `target_name()` 测试 helper 仅为 panic 文案服务，可用 `panic!("expected Live")` 代替；无害，不改也行。
- [Info] REGRESSION — `SessionsPage` 活跃计数只算 `status === "running"`，stale 会话不再计入"活跃"——语义正确（stale 即已结束），但若产品口径要求"活跃=非 exited"，需同步改。
- [Info] QUALITY — `is_host_offline` 与 watchdog 对 `last_seen` 解析失败均 fail-open（判在线）。当前一致、可接受；若未来 last_seen 格式变更，两处会同时静默放行，建议加一条 WARN 日志。

## AI-Slop 检查
- 过度抽象：无。`InputTarget` 三变体枚举 + 4 行 match，恰好够用；db 新增三函数均为单 SQL，无 wrapper 套娃。
- 伪注释：无。watchdog 大段注释说明了"只 log 不 mutate + 与 SRV-001 并行"的关键不变式，有信息量；脚本头注释是运维必需的 env 表。
- 过度防御：无。`resp.json()` 的 `try/catch` 默认 stale_run 是合理的（410 body 不可信）；`hostId` 回退链 `runs → startHostId` 合理。
- 货舱崇拜：无。未引入新依赖；systemd unit 是模板文件非代码依赖。
- 唯一可议：`target_name()`（已记 Info），不构成 slop。

## 测试覆盖（读 evidence）
- server 13 单测：`classify_unknown/stale/live/offline_stale` 覆盖三分支 + `stale_mark_and_unstale_roundtrip` 覆盖往返 ✓。`cargo fmt/test/build/clippy` 均过（clippy 12 warnings 均为 pre-existing）。
- Playwright dead-session 4 用例：stale 文案区分（会话已结束）+ unknown 文案区分（会话不存在）+ 新建跳转（含列表 stale 置灰、新会话可发消息）+ 204 零打扰 ✓。37 例全过。
- 注意：410 用 mock（`window.__e2eInputGone` + fetch 桩）覆盖，未打真实死会话——对契约测试可接受，E2E 层未验证 server 真实 410 body 形状。

## Gaps（非 blocker，跟进项）
1. `host_offline_stale_secs()` 无单测（0/非法/空格/正常四值，一行即可）。
2. `is_host_offline` 无集成测试（在线连接优先 / last_seen 新鲜 / 超阈值 / 解析失败四分支）。
3. `unstale` 状态丢失（即 Warning-1）无测试锁定当前行为，改时先补。
4. E2E 未覆盖"确认框→仍要发送"路径（只测了取消关闭）；`stale-confirm-send` 按钮无用例点击。
5. E2E 未覆盖审批按钮在死会话下的行为（即 Warning-2 的表现现状无基线）。

## Next
- 本 change 可 finish（无 Critical）。
- 建议后续小 change 跟进 Warning-1（unstale 状态保留）与 Warning-2（WS 审批链路提示），各补对应单测/E2E（Gaps 1–4）。
