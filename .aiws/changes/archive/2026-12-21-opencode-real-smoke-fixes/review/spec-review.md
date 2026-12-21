# Spec Review: opencode-real-smoke-fixes

- [x] 变更仅修复 PROB-002 的 3 个真机回归问题，未改 context/compaction 协议字段
- [x] SSE chunked + 批处理覆盖真实 OpenCode 1.18.31 行为
- [x] in-progress 0 usage 被跳过，完成态仍发 estimate
- [x] `/runs/:id/messages` 与 `/threads/:id/messages` visible kinds 对齐
- [x] 验证计划可复现，证据已落盘
