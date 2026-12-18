---
status: accepted
---

# Fork 边界默认到最新可见事件，并支持可选事件游标

Fork 请求以源 **Thread** 与可选的 `through_event_id`（源 Thread 时间线中的全局事件 `id`）确定边界：省略时冻结到请求到达时源 Thread 的最新可见事件，不等待活动 **Run** 结束；指定时 server 校验该事件属于源 Thread 且可见。边界落在 Run 中间或工具调用中间时，**Handoff Snapshot** 显式标注进行中状态；越界、非本 Thread 或不可见事件返回明确错误。UI 首先在 Thread 头部提供“Fork 当前会话”（省略游标），协议为后续逐消息 Fork 保留游标能力。

## Consequences

- Thread Messages API 必须向客户端暴露稳定的全局事件 `id` 作为 Fork 边界游标。
- Fork 请求快速失败规则明确：不能把其他 Thread 的 id 或不可见事件当作边界。
- 活动 Thread 在 Fork 后继续流式更新，不受快照冻结影响。
