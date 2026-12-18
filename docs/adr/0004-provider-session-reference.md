---
status: accepted
---

# Provider Session 是一等持久引用，由 host 校验可恢复性

一个 **Thread** 可以在生命周期内使用多个 **Provider Session**，每个 **Run** 引用其执行所附着的一个 Provider Session。Provider Session 作为独立记录持久化 relay 本地 id、唯一归属的 Thread、Host、provider、原生 session id、provider-specific locator 与可选原生句柄元数据；locator 区分通过 provider API 恢复（如 OpenCode serve）与需要可读 transcript 文件的文件型 provider，SQLite 行引用只作为 provider API 标识，绝不当作可读 transcript。恢复能力以拥有文件系统的 Host 为唯一真值校验者，locator 不可恢复时返回明确错误，不静默新建 Provider Session。

## Considered Options

- 在每个 Run 的事件/列里内嵌 `provider_session` JSON：同一原生会话跨 Run 重复、无法保证一个原生会话只归属一个 Thread，host 扫描与搜索时需要在多处归并。
- 保留 `opencode_session_id` 字符串并追加 `session_file_path`：把 provider 特有字段焊进通用协议，后续每加一个 provider 都要改字段。

## Consequences

- `runs.provider_session_id` 指向 `provider_sessions`；同一 `(host_id, provider, native_session_id)` 只能绑定一个 Thread。
- `rpc.sessions.resume` 的请求携带 Provider Session 引用，由 hostd 校验 locator 后恢复；失败不得退化为新建会话。
- Server 只存储和转发引用，不访问 Host 文件系统，也不从原生 session id 推断文件路径。
