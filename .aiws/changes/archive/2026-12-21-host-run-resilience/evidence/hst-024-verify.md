# HST-024 验证证据（hostd 保活交付 + server 离线告警）

日期：2026-09-21（UTC）　分支：`change/host-run-resilience`
演练环境：临时端口 **18791**、临时 DB/日志（`/tmp/hst024/*`），未碰线上 `:8790` 与 `dev.EhYXyaN2`。
server 启动阈值：`RELAY_HOST_OFFLINE_STALE_SECS=20`（加速 watchdog，默认 60）。

## 1. 交付物

- `scripts/hostd-keepalive.sh`（可执行，`bash -n` 通过）：`run/start/stop/status`，
  崩溃指数退避重启（1s→2s→4s…上限 30s，稳定 60s 后清零），监督日志 + hostd 日志双落盘，
  secret 全经 env 传入（`HOST_TOKEN` 无默认值）。
- `scripts/relay-hostd.service`：systemd unit 模板（`Restart=always`，`RestartSec=5`，
  token 经 `EnvironmentFile` 注入，多实例 spool 隔离注释）。
- `docs/deploy.md`：新增「hostd 保活 + host 离线告警（HST-024）」一节
  （两种保活方式、env 表、spool 隔离警告、kill 预期现象）。
- `server/src/main.rs`：仅新增后台 watchdog 任务（读 `hosts.last_seen_at` 自判，
  超阈值且 WS 未连接时打一条 WARN/离线周期，不碰业务逻辑、不等 SRV-001）。

## 2. kill hostd 子进程 → 自动拉起 + 心跳恢复（实测）

```
SUP=289207 CHILD=289219 LS_BEFORE=2026-09-21T05:58:08.007004850+00:00
KILLED_CHILD            # kill -9 289219（只杀子进程，监督者 289207 存活）
CHILD_AFTER=289993      # 新子进程，PPID=监督者
[2026-09-21T05:58:14Z] keepalive WARN hostd exited (exit=137); restarting in 1s (log /tmp/hst024/hostd.log)
[2026-09-21T05:58:15Z] keepalive launch hostd (backoff ‖ reset after 60s stable)
[{"id":"hst024-probe","name":null,"last_seen_at":"2026-09-21T05:58:25.367475944+00:00","online":true}]
```

结论：SIGKILL 后 ~1s 拉起（exit=137 日志为证），server 侧 `last_seen` 从
05:58:08 推进到 05:58:25，`online:true` 恢复。快速恢复（< 阈值）未触发离线 WARN，无误报。

## 3. host 持续离线 → server WARN 告警（实测）

`hostd-keepalive.sh stop` 后 host 保持下线，server 日志出现（且 90 秒观察内仅一条，无刷屏）：

```
2026-09-21T05:59:04.563390Z  WARN relay_server: host offline: no heartbeat beyond threshold host_id=hst024-probe last_seen=2026-09-21T05:58:35.367336891+00:00 age_secs=29 stale_threshold_secs=20
```

含 `host_id` + `last_seen`，恢复连接后 warn 标记自动复位（代码：`warned.remove`）。

## 4. 修复记录

- 初版 `log()` 在 `start` 模式下重复落盘（stdout 已重定向到日志文件又 `>>` 一次）→
  引入 `KEEPALIVE_STDOUT_IS_LOG=1` 去重，复验通过（单行）。

## 5. 清理确认

- 临时 server（:18791）已停，端口关闭；`ps` 无残留 `target/debug/relay-hostd`；
- `/tmp/hst024` 已删；线上 `:8790` `/health` 正常；`4139664` hostd 进程未动。
- `cargo build -p relay-server -p relay-hostd` 通过；`cargo check` 干净
  （注：演练中途曾遇到并行 SRV-001 worker 的中间态 E0308，已确认非本变更引入，
  其修复后本变更编译通过）。
