# Plan: pi-model-switch-validation

> Title: Validate Pi default model switch
>
> Created: 2026-12-21T02:09:00Z

## Bindings

- `Change_ID:` pi-model-switch-validation
- `Req_ID:` SRV-006
- `Problem_ID:` none
- `Contract_Row:` SRV-006
- `Plan_File:` .aiws/plan/2026-12-21_10-09-00-pi-model-switch-validation.md
- `Evidence_Path:` .aiws/changes/pi-model-switch-validation/evidence/
- `Change_Type:` backend-fix

## Goal

- 在隔离 `PI_CODING_AGENT_DIR` 下真机验证 `rpc.host.set_default_model { tool: "pi" }`，并修复验证暴露的问题：Pi 分支未校验模型是否存在于可用模型列表，导致未知模型也会写入 `settings.json`。

## Non-goals

- 不改动 OpenCode 模型切换逻辑、不修改真实 `~/.pi/agent/settings.json`。
- 不新增协议或数据库字段。

## Scope

- `hostd/`
- `.aiws/plan/`
- `.aiws/core/changes/pi-model-switch-validation/`
- `.aiws/changes/pi-model-switch-validation/`

## Plan

1. 构造隔离 `PI_CODING_AGENT_DIR`（复制 `models.json`/`auth.json`，使用带 `keepKey` 的临时 `settings.json`），启动隔离 server/hostd。
2. 通过 WS `rpc.host.set_default_model {tool:"pi"}` 实测未知模型与合法模型；发现未知模型未被拒绝且覆盖临时 settings。
3. 在 `hostd/src/pi_rpc.rs` 增加 `ensure_pi_model_is_available` 校验（空/无可选模型/未知模型拒绝），`set_pi_default_model` 先经 `pi_model_choices()` 校验再写文件；补单元测试。
4. 重编译 hostd、真机复测无效/有效模型、备份与保留字段、`rpc.host.info` 默认模型、新建 Pi run 的默认模型；跑全套校验、归档合并。

## Verify

- `cargo fmt --all -- --check` → 无输出，退出码 0。
- `cargo test --workspace` → 全部通过（预期 179 passed）。
- `python3 .aiws/tools/requirements_contract.py validate` → `OK: contract validated`。
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → exit 0。
- 真机隔离验证：无效模型返回 `ok:false` 且 settings 字节不变；有效 `aipper/glm` 返回 `ok:true`、生成备份、保留 `keepKey`；`rpc.host.info` 的 pi `default_model=aipper/glm`；不传 model 新建 Pi run 时 `run.started.data.model=aipper/glm`。

## Risks & Rollback

- 风险：若宿主 `pi --list-models` 不可用将无法切换默认模型（符合“拒绝未知模型”的严格安全策略，错误会回传前端）。
- 回滚：`git revert` 本次提交即可恢复旧行为；无数据/协议迁移。

## Evidence

- `.aiws/changes/pi-model-switch-validation/evidence/verify-2026-12-21.md`
- `.aiws/changes/pi-model-switch-validation/review/spec-review.md`
- `.aiws/changes/pi-model-switch-validation/review/quality-review.md`
