# Tasks: pi-model-switch-validation

> Title: Validate Pi default model switch
>
> Created: 2026-12-21T02:09:00Z

## 0. 复现与修复

- [x] 0.1 构造隔离 `PI_CODING_AGENT_DIR` 与临时 server/hostd，真机复现未知模型被接受
- [x] 0.2 `hostd/src/pi_rpc.rs` 增加模型可用性校验并补单测
- [x] 0.3 重编译 hostd，真机复测无效/有效模型、备份/保留字段、host info、默认模型新 run

## 1. 验证与交付

- [x] 1.1 `cargo fmt --all -- --check` 与 `cargo test --workspace`
- [x] 1.2 `requirements_contract.py validate` 与 `ws_change_check.py --strict --check-evidence --check-scope`
- [x] 1.3 证据与 review 落盘，清理隔离进程/临时目录
- [x] 1.4 提交、归档、ff 合并 `main`
