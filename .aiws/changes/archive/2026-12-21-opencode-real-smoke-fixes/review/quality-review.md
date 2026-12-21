# Quality Review: opencode-real-smoke-fixes

- [x] 无新增依赖、无 secret 写入
- [x] 新增单测覆盖 chunked/批处理/partial chunk/in-progress 零值
- [x] 缓存上限仍生效，不完整 chunk 留待下次 read
- [x] `cargo fmt --check` 与 workspace tests 全绿
