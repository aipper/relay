# Spec Review: pi-model-switch-validation

- [x] `rpc.host.set_default_model {tool:"pi"}` 在写入前按 `pi_model_choices()` 校验模型
- [x] 未知/空/无可选模型均返回错误且不改动 `settings.json`、不产生备份
- [x] 有效模型仍写 `defaultProvider`/`defaultModel` 并保留其余字段，生成备份
- [x] `rpc.host.info` 与新建 Pi run 使用更新后的默认模型
- [x] 真实 `~/.pi/agent/settings.json` 未改动
