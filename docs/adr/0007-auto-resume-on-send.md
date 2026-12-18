---
status: accepted
---

# 无活动 Run 的 Thread 发送输入时自动恢复当前 Provider Session

当 **Thread** 没有活动 **Run** 但存在可恢复的最新 **Provider Session** 时，用户在输入框直接发送即触发“创建新 Run → host 校验 locator 并恢复 Provider Session → 投递输入”，输入区提前显示“发送将恢复上次上下文”的状态提示。恢复校验失败时返回明确错误，不创建空 Run、不静默新建 Provider Session，并提供显式的“开启新上下文”入口（走 clear 语义）。若最新 Provider Session 为空或不可恢复，发送前明确提示用户选择开启新上下文或显式新建，不猜测。

## Considered Options

- 必须先点“继续”按钮再输入：语义显式但切回旧会话多一次操作，也增加输入框禁用状态复杂度。
- 自动恢复、失败时静默新建 Provider Session 并继续发送：用户会误以为接上旧上下文，实际丢失上下文，违反“恢复失败不静默新建”的原则。

## Consequences

- 发送链路必须先完成 Run 创建与 Provider Session 恢复校验，再投递输入，任何失败都不能留下半成品或空 Run。
- UI 需要在无活动 Run 的 Thread 输入区展示恢复提示，并在恢复失败时给出“开启新上下文”入口。
