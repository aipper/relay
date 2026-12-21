# Design: opencode-real-smoke-fixes

> Title: OpenCode 真机 smoke 暴露的 SSE/上下文修复
>
> Created: 2026-12-21T01:25:03Z

## Context

- hostd 用自写 HTTP/1.1 客户端订阅 OpenCode `GET /event`。真实 OpenCode/Bun SSE 响应为 chunked，且多条事件经常在一次 read 中到达。
- context-events 的 estimate 语义要求取“已完成的主线程 assistant 响应” usage；创建中的零值占位不是有效快照。

## Goals / Non-Goals

**Goals:**
- 完整、增量地解析 chunked SSE 并保留同批所有事件帧。
- 忽略 in-progress 且全 0 usage 的 assistant 消息；完成后再发 estimate。
- `/runs/:id/messages` 与 `/threads/:id/messages` 的 visible kinds 对齐。

**Non-Goals:**
- 不修改协议 schema，不改 OpenCode v2 适配，不引入新依赖。

## Decisions

- `SseConn` 增加 `raw`（chunked 原始字节）、`buf`（解码后 SSE 字节）与 `pending: VecDeque<ServeEvent>`；`decode_chunked` 只消费完整 chunk，不完整留在 `raw` 等待下一次 read；`take_sse_events` 一次 drain 全部完整 frame 入队。
- `process_assistant_context_info` 仅当 `used_tokens == 0` 且缺少 `time.completed`/`finish`/`error` 时跳过，兼容现有 provider payload 与单测夹具。

## Risks / Trade-offs

- chunked 解码器需处理 chunk 边界切在帧中间/头中间；通过 partial chunk 单测与真实 OpenCode smoke 验证。
- 不做 gzip/deflate 解码（OpenCode `/event` 未压缩）。

## Migration / Rollback

- 无数据迁移；回滚为 revert 本次提交。
