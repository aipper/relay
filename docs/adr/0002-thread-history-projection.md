---
status: accepted
---

# Thread 历史是 Run 事件的查询投影

一个 **Thread** 包含多个 **Run**，但执行事件只保存一份：事件仍按 `run_id` 与 `seq` 归属 Run，用于执行、确认与回放；Thread 时间线是按 Run 归属与全局事件 `id` 排序的查询投影，跨 Run 分页使用全局事件 `id` 作为稳定游标，UI 在 Run 边界显示分隔。实时同步仍以当前活跃 Run 的事件流为准。

## Considered Options

- Thread 级自有事件流（类似 paseo 的 timeline/epoch）：未来做 rewind 更自然，但需要复制现有事件并维护两套顺序、分页与失效规则。
- Thread 只展示当前 Run、旧 Run 作为独立历史列表：实现最简单，但用户可见的对话在 provider 进程退出或重启后就断裂，与三家参考项目不一致。

## Consequences

- 不新增线程级事件表；`events` 保持单一事实来源，`(run_id, seq)` 的 spool/ack/replay 语义不变。
- Thread 级 Messages API 需要按 `runs.thread_id` 联表并按全局事件 `id` 分页，且必须稳定处理同 Thread 内新 Run 追加时的游标。
- 若未来引入逐轮 rewind 或线程内失效区间，再增加 Thread 级 epoch/retirement 记录，不改写现有事件行。
