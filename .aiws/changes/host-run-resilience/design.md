# Design: host-run-resilience

> Title: host-run-resilience
>
> Created: 2026-09-21T05:43:39Z

## Context

- 线上事故：hostd（host-dev）进程死亡约 20 小时无人知晓；旧 run 进程已死但 server 仍标 `running`；`POST /runs/:id/input` 转发即回 204，hostd 丢弃未知 run 消息（204 陷阱）。
- 约束：Rust（server/hostd）+ Svelte PWA（web）；不改 spool/ack/事件协议；事件类型为稳定 API（只增字段/状态值，不删改）。

## Goals / Non-Goals

**Goals:**
- hostd 崩溃自恢复 + 离线可见告警（HST-024）。
- 心跳超时标 stale + 死 run input 回 410（SRV-001）。
- PWA 死会话提示 + 一键新建（WEB-076）。

**Non-Goals:**
- 不做 daemon 侧终端网格快照/断线画面续接；不改 spool/ack 协议；不做离线合并。

## Decisions

- stale 判定用懒检查 + 心跳恢复自动 unstale：避免后台扫表任务，写放大最小；`server/src/db.rs` 新增 `mark_stale_runs_for_host` / `unstale_runs_for_host`。
- 阈值走 env `RELAY_HOST_OFFLINE_STALE_SECS` 默认 60s：可配、默认宽松防抖动误伤。
- 410 body 用 `{"reason": "unknown_run"|"stale_run", ...}`：additive，旧客户端忽略即可。
- 保活用 systemd unit + 无 systemd 备选 wrapper 脚本：覆盖测试机与生产机。
- PWA 410 处理收敛到 `postRunInput()` 唯一入口：不漏调用点。

## Risks / Trade-offs

- 阈值误伤抖动 host → 缓解：默认 60s + 恢复自动去 stale。
- 410 语义收紧影响 CLI/其他调用方 → 缓解：`docs/deploy.md` 注明；之前 204 是假成功，属 bugfix。
- `unstale` 一刀切丢失原等待语义 → 接受（quality review Warning，已记录后续跟进）。

## Migration / Rollback

- 无数据迁移；`runs.status` 新增 `stale` 取值（只增不改）。
- 回滚：finish 前 `git switch main`；finish 后 `git revert`；stale 位可 SQL 批量清零：`UPDATE runs SET status='running' WHERE status='stale'`（先核对 host 已恢复心跳）。
