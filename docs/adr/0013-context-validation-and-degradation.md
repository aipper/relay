---
status: accepted
---

# Context 事件由 Host 归一化并在异常时显式降级为 unknown

`run.context` 的字段预算统一进入 `RELAY_LIMITS` 与协议文档：`model` ≤256 字节、`categories` ≤64 项、类别名 ≤80 字节，超出时保留顺序、只丢弃类别尾部并记录 `categories_omitted` 数量，序列化仍受结构化 payload 8 KiB 上限约束。`report` 必须同时有合法 `used_tokens` 与 `window_tokens > 0`；`estimate` 必须有合法 `used_tokens`（`window_tokens` 可选）；`percentage` 必须有合法 `percent`；`unknown` 必须剔除数值字段；所有 token 数必须是非负有限整数。

hostd 在发出前做校验、UTF-8 安全截断与归一化；server 落库/转发前按同一 schema 再校验，坏事件不持久化不广播、只记聚合计数，且不打断普通输出流、工具事件或改变 Run 终态。provider 不支持、格式解析失败、字段非法、模型切换、compaction/clear 后统一降级为 `run.context {state:"unknown", reason}`，`reason` 为 closed set（`unsupported`/`extraction_failed`/`model_changed`/`after_compaction`/`after_clear`/`new_run`），同一 `reason` 不重复刷事件；UI 显示“未知/待上报”，直到下一次合法 `run.context`。`run.compaction` 缺 `tokens_before`/`tokens_after`/`turns_covered` 时省略字段，不填 0；不使用本地字符估算兜底。

## Consequences

- 提取失败只记录聚合计数/原因分布，绝不打印 provider 原始 usage 片段或 transcript；连续异常不产生每帧一条 unknown 事件。
- `run.context` 即使在 `unknown` 状态也保留去重语义，避免日志和事件表污染。
- 协议 schema 与 `RELAY_LIMITS` 的 pin 测试必须覆盖新增字段上限与状态必填项校验。
