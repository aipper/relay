---
status: accepted
---

# Thread 与 Run 分离的会话模型

Relay 的 `run` 同时承担执行实例、事件流和 UI 会话三种角色，而浏览器登录会话与 provider 原生会话也都叫 session；在 P3 引入会话搜索、恢复和上下文边界前，我们决定把持久工作历史建模为 **Thread**（归属 **Project**，跨 provider 进程退出存在），把一次执行实例及其事件流保留为 **Run**，把 provider 原生可恢复句柄称为 **Provider Session**，把登录会话称为 **App Session**。不引入独立的 Turn 实体，直到未来需要逐轮 checkpoint/rewind 时再建模。

## Considered Options

- 保持 `run` 即 `session` 的别名：改动最小，但持久工作历史与进程执行永远同名，后续恢复、fork、跨 run 历史和编排都要再次拆分。
- 只在 UI 层增加 run 折叠分组：协议与搜索/审批目标仍需在 run 与分组两套身份间二选一。
- 引入 **Thread** 聚合 **Run**（采纳）：与 t3code 的 Thread/Session 以及 paseo 的 Agent session/PersistenceHandle 方向一致，pre-launch 一次改清术语与协议。

## Consequences

- 现有 runs 迁移时一个 run 生成一个 thread；`run.started` 等协议需携带 thread 关联。
- 事件确认、回放与分页仍以 `run_id` 与 `seq` 为执行流身份，Thread 是用户可见工作历史身份。
- 继续/恢复 provider 会话与 fork 必须在 Thread 语义下分别定义，不能再简单复用“复制 opencode_session_id 新建 run”。
