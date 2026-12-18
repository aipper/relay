---
status: accepted
---

# Context 层由 Host 上报状态快照与边界事件

hostd 是上下文计量唯一上报者；server 不自行估算 token，也不修改 host 上报的数值。上下文值归属具体 **Run** 的事件流，协议新增：

- `run.context`：状态联合快照，含 `captured_at`、可选 `model` 与 `state`：`report`（provider 精确汇总，`used_tokens`、`window_tokens`、可选 `auto_compact_at_tokens`、`categories[]`，类别含名称/token/`deferred`）、`estimate`（最新主线程响应 `input + cache_read + cache_creation`，表示模型本次读入的上下文大小而非累计账单）、`percentage`（仅占比 provider，`percent` 保持未截断、允许 >100，UI 条形可视觉截断但文本如实显示）、`unknown`（新 Run、模型切换、compaction/clear 后或 provider 重启等无可靠值）。事实相同的重复快照（忽略 `captured_at`）不重复落库/广播。
- `run.compaction`：`trigger`（`auto`/`provider_command`/`relay_command`）、可选 `tokens_before`/`tokens_after`/`turns_covered`；记录后上下文状态转为 `unknown` 直到新的 `run.context` 到达；hostd 必须在 turn 终态前收口未终结的压缩项。
- `run.context_cleared`：按 ADR 0006 作为新 Run 事件流首事件，携带前序 Run/Provider Session 引用，新 Run 上下文初始为 `unknown`。

Thread 顶部显示当前活动或最新 Run 的上下文值，历史值随旧 Run 保留；UI 删除基于 `uiBlocks.length` 的假仪表，只显示真实值或“未知/待上报”，绝不以旧 Run 值冒充当前值。

## Consequences

- `model` 字符上限、`categories` 数量与类别名长度等预算统一进入 `RELAY_LIMITS` 并由协议文档固定。
- 客户端渲染必须同时支持 `report`/`estimate`/`percentage`/`unknown` 四态，不能假设总有百分比。
- 事件落库/转发仍经过 P2 有界 payload 预算，但上下文提取失败不能中断普通输出流或改变 Run 终态。
