---
status: accepted
---

# 每个 Thread 至多一个活动 Run

一个 **Thread** 可以包含多个历史 **Run**，但同一时刻只允许一个处于 `running`、`awaiting_input` 或 `awaiting_approval` 的活动 Run；旧 Run 进入终态后才成为历史。对已有活动 Run 的 Thread 执行继续/恢复时聚焦该活动 Run，不另起 Run；清空上下文等需要新 Run 的操作必须先停止并等待旧 Run 退出。该不变量由 server 创建 Run 的事务与 hostd 共同校验，CLI/API 不能绕过；并行工作使用独立 Thread。

## Considered Options

- 同一 Thread 并发多个活动 Run：Thread 时间线需要交错合并实时事件、审批与输入目标，上下文归属和 clear 边界产生多义；并行代理天然应是不同 Thread。
- 只在 UI 禁止并发：CLI/WS 仍可制造同 Thread 多个活动 Run，属于临时妥协。

## Consequences

- `thread → 当前活动 Run` 唯一，输入、停止、审批与上下文展示都有确定目标。
- 清空上下文/切换 Provider Session 必须经历“停旧 Run → 等待终态 → 起新 Run”的顺序。
- 未来 queue/steer 等能力只针对 Thread 的当前活动 Run 设计。
