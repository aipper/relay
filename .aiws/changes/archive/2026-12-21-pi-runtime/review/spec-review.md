# Spec Review: pi-runtime

- [x] `tool:"pi"` 启动使用 `pi --mode rpc`，可选 `--model provider/model`，新建与恢复 session 参数符合 docs/rpc.md
- [x] 事件映射复用既有 `run.output`/`tool.call`/`tool.result`/`run.context`/`run.compaction`/`run.exited`，未改协议 schema
- [x] `run.context` estimate 口径 `input + cacheRead + cacheWrite`（排除 output），0 值/aborted 不伪造
- [x] `provider_session` 为 `provider:"pi"` + `locator_kind:"transcript_file"`，扫描/恢复/包含性校验完整
- [x] CLI 与 PWA 均能选择 pi、使用 Pi 模型列表/默认模型、导入 Pi Provider Session
- [x] 文档（protocol / hostd-local-api / README / REQUIREMENTS / changelog）与实现一致
