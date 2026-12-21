# Tasks: opencode-real-smoke-fixes

> Title: OpenCode 真机 smoke 暴露的 SSE/上下文修复
>
> Created: 2026-12-21T01:25:03Z

## 0. Preflight

- [x] 0.1 阅读 `AI_PROJECT.md` / `AI_WORKSPACE.md` / `REQUIREMENTS.md` 与 OpenCode hostd 实现
- [x] 0.2 创建 change、切 `change/opencode-real-smoke-fixes` 分支并记录基线

## 1. 问题合同

- [x] 1.1 在 `issues/problem-issues.csv` 新增 PROB-002，并在 Notes 关联 SRV-005/WEB-083
- [x] 1.2 写 proposal/design/tasks

## 2. 实现

- [x] 2.1 `hostd/src/opencode_serve.rs`：chunked SSE 解码 + 多帧批处理不丢事件 + 3 个单测
- [x] 2.2 `hostd/src/run_manager.rs`：跳过 in-progress 零 usage assistant，补单测
- [x] 2.3 `server/src/db.rs`：`list_message_events` 增加 context/compaction visible kinds
- [x] 2.4 更新 `docs/hostd-local-api.md` 与 `docs/protocol.md`

## 3. 验证（必须可复现）

- [x] 3.1 `cargo fmt --all -- --check && cargo test --workspace`（172 passed）
- [x] 3.2 隔离真实 OpenCode 1.18.31 + `aipper/qwen3.6` 两轮 smoke：输出完整、`run.context` estimate 正常递增且无 0 值、run/thread messages API 均含 context
- [x] 3.3 证据落盘 `evidence/verify-2026-12-21.md`

## 4. 交付与归档

- [x] 4.1 提交、ff 合并 `main`、归档 change、PROB-002 置 DONE
