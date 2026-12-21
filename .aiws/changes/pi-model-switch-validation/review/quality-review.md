# Quality Review: pi-model-switch-validation

- [x] 校验逻辑复用 `pi_model_choices()`，错误信息列出可选模型
- [x] 新增纯函数单测覆盖合法/未知/空白/空列表
- [x] 无协议/DB/依赖变更，无 secret 写入
- [x] `cargo fmt --check` 与 workspace tests 通过
- [x] 隔离真机验证通过并清理临时进程/目录
