---
status: accepted
---

# 清空上下文会在同一 Thread 内换新 Provider Session 和新 Run

在 **Thread** 内执行清空上下文时，若存在活动 **Run** 先停止并等待其进入终态，失败则中止且不产生新记录；随后在同一 Thread 下创建新的 **Provider Session** 并启动引用它的新 Run。旧 Run 与旧 Provider Session 保留为不可变历史，不删除 provider 原生会话数据；新 Run 事件流开头记录携带前序 Run/Provider Session 引用的边界事件（暂名 `run.context_cleared`，最终字段以协议文档为准），Thread 时间线在该处显示分界线，旧消息仍保留可分页，上下文使用量在新 Run 上报前为 `unknown`。Thread 的当前 Provider Session 取最近 Run 的引用，清空前的旧 Provider Session 只作只读历史，不在同 Thread 被隐式恢复。

## Considered Options

- 在同一 Run 内向 provider 发送 clear/reset：要求改变 Run 到 Provider Session 的不可变引用，且各 provider 的 in-place clear 能力不一致，事件流会混用两个 provider 上下文。
- 清空时新建 Thread：会话历史断裂，旧 Thread 还要归档和命名，无法在同一时间线上保留清空分界线。

## Consequences

- 清空是“停旧 Run → 新 Provider Session → 新 Run”的有序操作，任何一步失败都不能留下半成品。
- 旧 Provider Session 若以后需要继续分支，必须走未来独立 fork 到新 Thread 的语义。
