---
title: 'Plan: opencode serve + SDK structured (opencode-serve-sdk)'
created: '2026-09-21T06:36:36.765Z'
updated: '2026-09-21T06:36:36.765Z'
summary: >-
  - ChangeID: opencode-serve-sdk - ReqID: HST-023 - ProblemID: PROB-001 - ContractRow: HST-023, PROB-001 - PlanFile:
  .aiws/plan/2026-09-2014-51-18-opencode-serve-sdk.md - EvidencePath: .aiws/changes/...
tags:
  - seed:plan
---
# Plan: opencode serve + SDK structured (opencode-serve-sdk)

_Source: `.aiws/plan/2026-09-20_14-51-18-opencode-serve-sdk.md`_

# Plan: opencode serve + SDK structured (opencode-serve-sdk)

## Bindings
- Change_ID: opencode-serve-sdk
- Req_ID: HST-023
- Problem_ID: PROB-001
- Contract_Row: HST-023, PROB-001
- Plan_File: .aiws/plan/2026-09-20_14-51-18-opencode-serve-sdk.md
- Evidence_Path: .aiws/changes/opencode-serve-sdk/evidence/
- Change_Type: backend-api (hostd Rust; Change_Type 判定理由：改动集中在 hostd 进程管理与事件映射，需 cargo test/build + 真机走查验证)

## Goal
hostd 托管 `opencode serve` 常驻进程，经 SSE 消费结构化事件替代短进程/PTY，使 PWA 主视图不再出现 ANSI/prompt 刷屏（PROB-001 根因级修复）。

## Non-goals
- 不动 server 落盘/spool/ack/5ms coalescer；不动 web 渲染逻辑
- 不做 pi 集成；保留 `RELAY_OPENCODE_MODE=tui` PTY fallback
- 不引入新持久化模型

## Scope
- `hostd/src/run_manager.rs`（模式路由 + serve 生命周期接入）
- `hostd/src/opencode_serve.rs`（新增：进程管理 + SSE 订阅 + 事件映射 + 单测）
- `hostd/Cargo.toml`（按需新增 SSE 客户端依赖）
- `docs/`（`RELAY_OPENCODE_MODE=serve` 说明）
- `.aiws/requirements/requirements-issues.csv`（HST-023 已加）、`REQUIREMENTS.md` + `requirements/CHANGELOG.md`（HST-023 条款待补）

## Plan
1. 新增 `hostd/src/opencode_serve.rs`：serve 拉起/探活/重拉 + `GET /event` SSE 订阅 + 事件映射 + 单测（subagent 实现）。
2. 改 `hostd/src/run_manager.rs`：serve 默认路由，删短进程 `opencode run` 路径，`tui/pty` 保留 PTY。
3. 接 REST（`prompt_async`/permission reply/abort）+ `OPENCODE_SERVER_PASSWORD` env 注入 + 写 `docs/hostd-local-api.md` serve 小节。
4. 跑 `cargo test -p relay-hostd`：期望全过（25 passed）。
5. 跑 `cargo build -p relay-server -p relay-hostd` + `cargo fmt --check` + `cargo clippy`：期望成功且无新增警告。
6. 落盘双审查：`review/spec-review.md` + `review/quality-review.md`，修 B1/W1/W2 与代码 W2/W4。
7. 同步需求：HST-023 条款进 `REQUIREMENTS.md` + `.aiws/requirements/CHANGELOG.md`，合同 Evidence 列指向证据目录。
8. 跑 `aiws verify-bc` + commit + MEM_SYNC（memory write/seed/rebuild-index）+ `aiws change finish`（stash 噪音模式）。

## Verify
```bash
cargo test -p relay-hostd
cargo build -p relay-server -p relay-hostd
aiws change validate opencode-serve-sdk --strict
```
- 期望：单测全过；构建成功；validate 干净；PWA 无刷屏；serve 崩溃 1 个探活周期内重拉

## Risks & Rollback
- serve API 版本漂移 → `/global/health` 探测，失败回落短进程 + 事件告警
- SSE 断线 → spool seq + `GET /session/:id/message` 补拉
- 回滚：`RELAY_OPENCODE_MODE` 切回 structured/tui；`git revert`；混跑兼容
- intake Error States / Rollback Plan 已纳入（见 plan/2026-09-20_14-40-23-opencode-serve-sdk.intake.md）

## Evidence
- Plan file（本文件）；
- `.aiws/changes/opencode-serve-sdk/proposal.md`、`tasks.md`；
- intake：`plan/2026-09-20_14-40-23-opencode-serve-sdk.intake.md`
