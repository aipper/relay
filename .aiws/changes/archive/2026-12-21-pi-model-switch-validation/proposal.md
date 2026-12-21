# Change Proposal: pi-model-switch-validation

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

## 目标与非目标

**目标：**
- 补做 `rpc.host.set_default_model` 的 Pi 真机验证（隔离 `PI_CODING_AGENT_DIR`，不触碰真实配置），并修复真机验证发现的问题：未知模型未被拒绝，直接写入 `settings.json`。
- 与 OpenCode 默认模型切换保持一致：模型必须出现在可用模型列表中，未知模型不写文件、不生成备份。

**非目标：**
- 不改 OpenCode 路径、不改 `settings.json` 结构（只写 `defaultProvider`/`defaultModel` 并保留其余字段）。
- 不改协议或前端；不修改真实 `~/.pi/agent/settings.json`。

## 现状与问题

- `set_pi_default_model_at_path` 只校验 `provider/model` 格式与写后回读一致；`set_pi_default_model` 直接调用它，未对照 `pi_model_choices()` 校验。
- 真机验证发送 `new_default_model:"aipper/not-a-model"` 时返回 `ok:true` 并覆盖设置，而 OpenCode 分支会拒绝未知模型。

## 方案概述（What changes）

- `hostd/src/pi_rpc.rs`：新增 `ensure_pi_model_is_available(&[String], wanted)`；`set_pi_default_model` 先取 `pi_model_choices()`，再校验（空值、空列表、未知模型均拒绝并列出可选模型），通过后才写 `settings.json`。
- 新增单测 `validates_pi_default_model_against_available_models`。
- 隔离环境真机复测无效/有效模型、备份、字段保留、host info 与新 run 默认模型，并落证据。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `hostd/src/pi_rpc.rs`
  - `.aiws/plan/**`、`.aiws/core/changes/pi-model-switch-validation/**`、`.aiws/changes/pi-model-switch-validation/**`
- 可能影响的外部接口/使用方：
  - `rpc.host.set_default_model {tool:"pi"}`：未知模型从“写入成功”变为返回错误（预期收紧）；有效模型行为不变。

## 风险与回滚

- 风险：宿主 `pi --list-models` 失败或为空时切换会被拒绝（避免写入无效配置，错误可回显到前端 toast）。
- 回滚方案：`git revert` 本次提交；无 DB/协议迁移，已写 settings 可通过已有 `.bak-*` 恢复。

## 验证计划（必须可复现）

> 从 `AI_WORKSPACE.md` 选择验证入口。

- 命令：
  - `cargo fmt --all -- --check`
  - `cargo test --workspace`
  - `python3 .aiws/tools/requirements_contract.py validate`
  - `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`
  - 隔离 server/hostd（`PI_CODING_AGENT_DIR=/tmp/relay-pi-model-test/pi-agent`、`RELAY_PI_BIN=/home/ab/.local/share/pnpm/pi`）通过 WS 调 `rpc.host.set_default_model` 与 `rpc.host.info`，并新建 Pi run
- 期望结果：
  - 全套 Rust/契约校验通过。
  - 无效 `aipper/not-a-model` 返回 `ok:false` 且 `settings.json` 字节不变、无备份；有效 `aipper/glm` 返回 `ok:true`、备份存在、`keepKey:123` 保留；host info 与新 run 的 model 均为 `aipper/glm`；真实 `~/.pi/agent/settings.json` 未被修改。

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：不需要
- `requirements/CHANGELOG.md`：不需要
- `requirements/requirements-issues.csv`：不需要（复用 SRV-006，补充验证证据）
- `issues/problem-issues.csv`：不需要
- 证据落盘：`.aiws/changes/pi-model-switch-validation/evidence/verify-2026-12-21.md`
