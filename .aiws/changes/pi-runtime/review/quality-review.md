# Quality Review: pi-runtime

- [x] 无 secret/token/transcript 正文写入日志或 provider_session 候选；tool args/result 经 hostd redaction
- [x] Pi 子进程在 term/kill 路径被终止并发出 `run.exited`；abort(int) 保活后可继续输入
- [x] 启动失败（get_state 超时/失败）会杀子进程并返回错误
- [x] settings 默认模型写入有备份与写后校验，失败恢复备份
- [x] 新增单测覆盖 RPC framing/request 路由、模型解析、usage 计算、settings 原子备份与重写
- [x] `cargo fmt`、hostd tests、web unit/build 与真实 Pi smoke 均通过
