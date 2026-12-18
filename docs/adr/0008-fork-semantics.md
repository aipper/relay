---
status: accepted
---

# Fork 创建新 Thread 与全新 Provider Session，不做 provider 分支

Fork 在同一个 **Project** 下创建新的 **Thread**，源 Thread 与其 **Provider Session** 保持不变；新 Thread 使用全新的 Provider Session 和新的 **Run**，绝不恢复、复制或分支源 Provider Session。新 Run 以有界只读上下文交接获得源 Thread 在所选边界之前的可见历史，新 Thread 的时间线从新 Run 开始，不复制源事件行，只记录来源元数据。现有 `WEB-073` 中面向 OpenCode 原生会话的 fork 措辞随 Thread/Provider Session 模型更新。

## Considered Options

- Provider 原生 fork：只有部分 provider 支持，分支语义、权限和底层存储共享方式因 provider 而异，无法形成统一协议。
- 复制源 Thread 事件行为新 Thread 历史：重复存储并伪造 run 归属，违反 ADR 0002 的事件单一事实来源。

## Consequences

- 所有 provider 使用同一 Fork 语义：新 Thread + 新 Provider Session + 新 Run + 只读上下文交接。
- 源 Thread 在 Fork 后仍可继续运行和变化，不受新 Thread 影响；fork 元数据只记录来源边界，不建立共享可变状态。
