---
title: 'Plan: host-run-resilience（host 保活 + 死会话 410）'
created: '2026-09-21T06:36:36.770Z'
updated: '2026-09-21T06:36:36.770Z'
summary: >-
  - ChangeID: host-run-resilience - ReqID: SRV-001 - ProblemID: none - ContractRow: SRV-001, HST-024, WEB-076 -
  PlanFile: .aiws/plan/2026-09-2111-50-00-host-run-resilience.md - EvidencePath: .aiws/ch...
tags:
  - seed:plan
---
# Plan: host-run-resilience（host 保活 + 死会话 410）

_Source: `.aiws/plan/2026-09-21_11-50-00-host-run-resilience.md`_

# Plan: host-run-resilience（host 保活 + 死会话 410）

## Bindings

- Change_ID: host-run-resilience
- Req_ID: SRV-001
- Problem_ID: none
- Contract_Row: SRV-001, HST-024, WEB-076
- Plan_File: .aiws/plan/2026-09-21_11-50-00-host-run-resilience.md
- Evidence_Path: .aiws/changes/host-run-resilience/evidence/
- Change_Type: full-stack

## Goal

修掉 2026-09-20 线上事故暴露的三连问题：hostd 静默死亡 20h 无人知、死 run 仍标 running、往死 run 发消息 204 假成功。做到：崩溃自恢复、死会话明确报错、一键重建。

## Non-goals

- 不做 paseo 式终端网格快照/断线画面续接；不改 spool/ack/协议；不做离线合并策略。

## Scope

- `server/src/`：心跳超时→stale 标记；`POST /runs/:id/input` 410 分支；单测。
- `scripts/` + `docs/`：保活脚本（systemd unit 或 wrapper）+ 部署说明；server 离线告警日志。
- `web/src/`：410 捕获、死会话提示条、一键新建按钮（复用既有 rpc.run.start 入口）。
- TBD 精确文件：ws-dev 阶段由 explore 定位（input 路由在 server/src/main.rs:131-179 附近；runs 状态机随 DB schema）。

## Plan（每步 ≤3 原子操作）

1. explore 定位 `server/src/main.rs` 心跳/host 状态/runs 写入点（只读 3 文件内）→ 输出 seam 清单。
2. ws-req-change 落盘 `REQUIREMENTS.md` 三条款 + `CHANGELOG` 一笔 → `aiws change sync`。
3. 实现 SRV-001：stale 标记 + 410 分支 + server 单测 → `cargo test -p relay-server` 绿。
4. 实现 HST-024：`scripts/hostd-keepalive.sh` + `docs/deploy.md` + 离线告警日志 → `kill` 实测拉起。
5. 实现 WEB-076：`SessionDetail.svelte` 410 提示 + 一键新建 → `bun run build` 成功。
6. E2E：`playwright test tests/e2e/dead-session.spec.ts`（410 断言 + 新建跳转）→ 用例过。
7. 双审查 spec+quality 落盘 `review/` → 无 Critical blocker。
8. `aiws verify-bc` + commit + finish 门禁 → 合入 `main`（含 MEM_SYNC）。

## Verify

- `cargo test -p relay-server`：期望全绿，含“未知 run 410 / stale run 410 / 正常 run 204”三单测。
- `cargo build -p relay-server -p relay-hostd`：期望成功（改 server 后重启，遵 AI_PROJECT 重启条款）。
- `cd web && bun run build`：期望成功；`./node_modules/.bin/playwright test`：期望 410 相关用例过。
- kill hostd：期望 60s 内进程恢复，server 日志出现重连 heartbeat，证据落盘。
- `aiws change validate --strict --check-evidence`：期望 ok。

## Risks & Rollback

- 阈值误伤抖动 host → 默认 60s 宽松 + 心跳恢复自动去 stale；单测锁定。
- 410 语义收紧影响 CLI/其他调用方 → docs 注明；属 bugfix（之前 204 是假成功）。
- 回滚：finish 前 `git switch main`；finish 后 `git revert`；stale 位可 SQL 批量清零（语句放 evidence）。

## Evidence

- Plan file: `.aiws/plan/2026-09-21_11-50-00-host-run-resilience.md`
- 工件：`.aiws/changes/host-run-resilience/`（proposal/tasks/evidence/review）
