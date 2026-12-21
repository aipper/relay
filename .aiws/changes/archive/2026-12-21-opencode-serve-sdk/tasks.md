# Tasks: opencode-serve-sdk

Bindings: Change_ID=opencode-serve-sdk / Req_ID=HST-023 / Problem_ID=PROB-001 / Contract_Row=HST-023

## 1.x 实现
- [ ] 1.1 hostd 新增 `opencode_serve.rs`：serve 拉起/探活/重拉 + SSE 订阅 + 事件映射（含单测）
- [ ] 1.2 `run_manager.rs` 模式路由：`serve` 为 opencode 默认，删短进程路径，`tui/pty` 保留 PTY
- [ ] 1.3 消息/审批/abort 走 serve REST；password 经 env 注入；docs 更新

## 2.x 验证
- [ ] 2.1 `cargo test -p relay-hostd` 全过
- [ ] 2.2 `cargo build -p relay-server -p relay-hostd` 成功
- [ ] 2.3 真机走查：serve 会话结构化渲染无刷屏；kill serve 验证自动重拉

## 3.x 交付
- [ ] 3.1 spec-review + quality-review 双审查
- [ ] 3.2 verify-bc + commit + MEM_SYNC + finish
