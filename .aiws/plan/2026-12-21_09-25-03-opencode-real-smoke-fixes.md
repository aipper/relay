# Plan: opencode-real-smoke-fixes（OpenCode 真机 smoke 暴露的 SSE/上下文修复）
Plan_Projection_ID: PLAN-PROJ-2026-12-21-opencode-real-smoke-fixes
Goal: none (user-directed)
Status: DONE

## Bindings

- `Change_ID:` opencode-real-smoke-fixes
- `Req_ID:` none
- `Problem_ID:` PROB-002
- `Contract_Row:` PROB-002, SRV-005, WEB-083
- `Plan_File:` .aiws/plan/2026-12-21_09-25-03-opencode-real-smoke-fixes.md
- `Evidence_Path:` .aiws/changes/opencode-real-smoke-fixes/evidence/
- `Change_Type:` backend-fix

## Goal

修复真实 OpenCode serve 真机 smoke 暴露的 3 个问题：SSE chunked/批处理丢帧、assistant 创建阶段误发 `estimate 0`、`/runs/:id/messages` 漏投 context/compaction。

## Non-goals

不新增 pi runtime，不改协议 schema，不升级 OpenCode v2 适配，不改变 Context/Compaction 状态机语义。

## Scope

- `hostd/src/opencode_serve.rs`
- `hostd/src/run_manager.rs`
- `server/src/db.rs`
- `docs/protocol.md`
- `docs/hostd-local-api.md`
- `.aiws/issues/problem-issues.csv`
- `.aiws/plan/**`
- `.aiws/core/changes/opencode-real-smoke-fixes/**`
- `.aiws/changes/opencode-real-smoke-fixes/**`

## Plan

1. 在 `hostd/src/opencode_serve.rs` 实现 chunked 增量解码与多帧入队，新增 `cargo test -p relay-hostd opencode_serve` 单测。
2. 在 `hostd/src/run_manager.rs` 跳过未完成且 0 usage 的 assistant 消息，新增 `context_message_updated_skips_in_progress_zero_estimate`。
3. 在 `server/src/db.rs` 的 `list_message_events` 增加 `run.context_cleared`/`run.context`/`run.compaction`。
4. 更新 `docs/protocol.md` 与 `docs/hostd-local-api.md`，跑 `cargo fmt --all -- --check && cargo test --workspace`。
5. 用隔离 server/hostd + legacy OpenCode 1.18.31 + `aipper/qwen3.6` 两轮 smoke 并落证据。

## Verify

- `cargo fmt --all -- --check && cargo test --workspace` → 期望：exit 0，172 tests passed。
- 真机 smoke → 期望：输出完整、`run.context` estimate 递增且无 0 值、run/thread messages 均包含 context。

## Risks & Rollback

- 手写 chunked 解码风险由 partial chunk 单测与真机 smoke 覆盖；回滚直接 `git revert` 本 change 提交，无数据迁移。

## Evidence

- `.aiws/changes/opencode-real-smoke-fixes/evidence/verify-2026-12-21.md`
- `.aiws/changes/opencode-real-smoke-fixes/review/spec-review.md`
- `.aiws/changes/opencode-real-smoke-fixes/review/quality-review.md`
