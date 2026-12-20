# Quality Review — context-events（SRV-005 / WEB-083）

## 结论

**QUALITY PASS**（无阻断项；仅记录背景后续项）

## 代码与边界

- **日志/隐私**：protocol/hostd/server 均不打印 raw usage、transcript 或 token 明细；server 坏事件/重复仅原子聚合计数（warn/debug），hostd 仅 state/reason/聚合计数；UI 只渲染协议数值/摘要，不渲染 provider 原始 usage/transcript/截图；无外链图片/字体/图表库/新 npm 依赖/颜色 hex。
- **健壮性**：校验与归一化集中在 `protocol/src/context_events.rs` 共享，避免 server/hostd 漂移；hostd 所有 provider 形状异常走 closed-set unknown 降级而非猜测/中断；server 坏事件仍推进 ack，防止 spool 无限重放；per-run fingerprint map 有 ≥4096 清空上限；web helper 对非法 payload 返回 null 忽略，unknown/clear/compaction 清旧值不泄露旧 Run；WS live map 按 key/seq 去重并在重连 reset 清空。
- **性能/增量**：context 事件不引入额外表/索引；server 校验线性 payload ≤8 KiB；web `resolveThreadContext` 仅扫描当前 Run 的已载消息（分页窗口内），ContextMeter 无图表/动画/重型依赖；既有 Playwright 性能门禁（1500 事件/4×CPU 390×844）通过。
- **可维护性**：context helper/组件独立，SessionDetail 仅传 props；BlocksRenderer 复用既有系统块样式模式；server 事件处理新增 `ack_seq!` 局部宏消除重复 ack 路径；任务/证据/评审/截图齐全。
- **回归**：既有全项目 Playwright 211 passed / 68 skipped / 0 failed；Rust workspace 168 passed；vitest 146 passed；build 成功；requirements/change 校验通过。

## 遗留（非阻断）

1. 真实 OpenCode provider 真机部署 smoke 未跑（thread-model 背景遗留，本 change 无真机新增验收项）。
2. `cargo clippy --all-targets --all-features` 仍有仓库既有 dead_code/style warnings（如测试 `let_unit_value`），exit 0 / 0 error；本次新增代码的 clippy warning 已清零。
3. `ui-gate.mjs` 不适用于既有 Svelte PWA token 体系，已记录替代探针说明。
