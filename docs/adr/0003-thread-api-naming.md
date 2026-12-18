---
status: accepted
---

# 上线前将会话接口断式改名为 Thread

Relay 尚未上线，用户可见的持久会话已建模为 **Thread**，而现有 `/sessions*` 实际是 runs 的别名并与 App Session 混名；因此我们在 P3 落地时直接删除 `/sessions*` 兼容路由，改为 `/threads`、`/threads/recent`、`/threads/:thread_id`、`/threads/:thread_id/messages`，执行流保留 `/runs*`，数据库与 wire 字段统一为 `thread_id`（`runs.thread_id` 非空且不可变）。`/auth/session` 保留为 App Session 认证端点，不在本次改名范围内。

## Consequences

- 不保留旧 `/sessions*` 别名或过渡兼容层；server、web、CLI、e2e 与文档必须同一版本一起更新部署。
- 旧数据库迁移时每个既有 run 生成一个 thread 并回填 `runs.thread_id`。
- 中文 UI 仍可称“会话”，但它只对应 Thread；协议与代码不再用裸 `session` 指代工作历史或执行实例。
