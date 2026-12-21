# Tasks: pi-runtime

> Title: Add Pi RPC runtime integration
>
> Created: 2026-12-21T01:57:08Z

## 0. Preflight

- [x] 0.1 阅读 Pi RPC 文档（`rpc.md`/`rpc-commands.md`/`json.md`/`compaction.md`/`session-format.md`）与现有 hostd/CLI/Web 架构
- [x] 0.2 创建 change `pi-runtime`、切 `change/pi-runtime` 分支并记录基线

## 1. 设计与合同

- [x] 1.1 写 proposal/design/tasks/plan
- [x] 1.2 新增需求 SRV-006 并更新 `REQUIREMENTS.md`、requirements CSV、CHANGELOG

## 2. 实现

- [x] 2.1 `hostd/src/pi_rpc.rs`：JSONL RPC 子进程传输、事件/usage/model 解析、模型发现、settings 默认模型写入与单测；`hostd/Cargo.toml` 增加 tokio `process`
- [x] 2.2 `hostd/src/run_manager.rs`：`tool=="pi"` 启动/输入/中止/停止分支、Pi 事件 pump（output/tool/context/compaction/exited）、provider_session 校验/恢复/catch-up、session file 归一化
- [x] 2.3 `hostd/src/provider_sessions.rs`：Pi transcript 元数据扫描（list/search）
- [x] 2.4 `hostd/src/main.rs` / `local_api.rs`：`pi` 工具状态/模型发现、`rpc.host.set_default_model` `tool:"pi"`、provider resume 按 descriptor.provider 选择 tool/cmd
- [x] 2.5 `cli/src/index.ts`：允许 `opencode|pi`，新增 `relay pi` 与 usage
- [x] 2.6 `web/`：Pi 启动/模型选择/默认模型切换/Provider Session 导入/run.output 渲染

## 3. 验证（必须可复现）

- [x] 3.1 `cargo fmt --all -- --check` 与 `cargo test --workspace`
- [x] 3.2 `cd web && bun run test:unit && bun run build`
- [x] 3.3 隔离 server/hostd + 真实 Pi 1.10.0 RPC smoke：启动/两轮输入/stop term/resume/工具调用/abort 后继续输入/context estimate/0 值检查/Provider Session list/host info 模型列表
- [x] 3.4 证据落盘 `evidence/verify-2026-12-21.md`，完成 spec/quality review

## 4. 交付与归档

- [x] 4.1 文档同步、requirements/ws_change_check 校验通过
- [x] 4.2 提交、ff 合并 `main`、归档 change
