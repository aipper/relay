---
status: accepted
---

# Provider 原生会话的列表、搜索与恢复 API

原计划的 `rpc.sessions.list/search/resume` 更名为 `rpc.provider_sessions.list/search/resume`，全部为 host-level RPC，针对 **Provider Session** 而非 **Thread**。`list/search` 由 hostd 对 provider 原生存储做有界扫描与搜索，返回不含 transcript 内容的摘要（provider、native_session_id、可选 locator、provider 自报标题/cwd/时间、`resumable` 与不可恢复原因）；server 按 `(host_id, provider, native_session_id)` 关联本地 `provider_sessions`，为已绑定条目注入 `thread_id`、Thread 标题、Project 与归档状态，未绑定标记 `unbound`。

`resume` 已绑定时解析回现有 Thread，不创建重复 Thread，若已有活动 Run 则聚焦该 Run；未绑定时必须显式携带 `project_id`（UI 可用 hostd 解析出的 provider 会话 cwd 对应 Project 预填并允许用户修改），server 校验 Project 属于同一 Host，在事务中创建新 Thread、绑定 Provider Session 并启动新 Run。不可恢复或 locator 校验失败返回明确错误，绝不静默新开。唯一绑定约束防止并发恢复产生两个 Thread。

## Considered Options

- 继续使用 `rpc.sessions.*`：把 bare session 歧义重新带入 capabilities、协议和前端，违反术语模型。
- 只返回未绑定会话：API 无法按 provider native id 找到已绑定 Thread，搜索能力被拆成两套。

## Consequences

- Host 是原生会话扫描、搜索与恢复校验的唯一执行者；server 不接触 Host 文件系统，只存储/转发引用和绑定关系。
- UI 默认突出未导入会话，但可选择打开已绑定 Thread，避免与侧栏 Thread 列表重复。
- 协议暴露稳定的 `(host_id, provider, native_session_id)` 关联键与 `project_id` 显式归属要求。
