# Phase 3 后端验证（backend-verify）

- 日期：2026-10-15（UTC）；分支：`change/pwa-piweb-batch2`
- 范围：hostd 写默认模型 local API + 单测、server WS-RPC 透传、`docs/protocol.md`

## 1. 自动化验证

| 命令 | 结果 |
|---|---|
| `cargo test -p relay-hostd` | ok：37 passed, 0 failed（含 12 个新增：splice/备份/拒绝/恢复/插入/重复键/wrapper） |
| `cargo test -p relay-server` | ok：13 passed, 0 failed |
| `cargo clippy --all-targets --all-features` | exit 0；与 HEAD 基线（worktree 对比）警告分类逐项一致，零新增警告 |
| `cargo fmt` + `cargo fmt --check` | clean |

## 2. 本地 API 活体冒烟（temp XDG/HOME，隔离用户真实配置）

- `POST /opencode/default_model {"new_default_model":"cch-oai/glm-5"}` →
  `{"previous_default_model":"cch-oai/gpt-5.4","new_default_model":"cch-oai/glm-5","backup_file":"opencode.json.bak-<ts>","serve_restarted":false}`；
  文件仅 `model` 值变化，其余字节一致；同目录产生备份且内容为写前字节。
- 非法模型 → HTTP 400 `unknown model …`，文件不动、无新增备份。
- last-write-wins：连续两次切换均生效。
- hostd 审计日志（`RUST_LOG=info`）仅含 `backup_file` + `serve_restarted`，无模型值。
- 有 serve 子进程存活时切换 → `"serve_restarted":true`（复用 `start_now` + generation 自增）。
- 清理：smoke 进程/`/tmp/smoke-*` 已删；用户常驻 serve/hostd 未动（仅按 PID 杀掉本次 smoke 拉起的随机端口 serve）。

## 3. 说明与缺口

- `opencode_model_choices()` 原逻辑原样下沉为 `opencode_model_choices_from_value()` 复用，行为不变。
- server 对 `rpc.host.set_default_model` 只做不透明转发：无落库（无 run_id 的 `rpc.response` 不持久化）、无新增日志（无模型值日志）。
- WS-RPC hostd 侧分支与 local 路由共享同一 core；WS 全链路（经 server）未做活体联调，留 Phase 5 门禁覆盖。
- 写失败恢复：`restore` 助手直测 + 校验/拒绝路径单测覆盖；备份后写入 EIO 的真实故障注入未做（需故障注入缝，不值得）。
- 偶发：冒烟时 `POST /runs` 走到 `session.create` 报 HTTP 405（本机 opencode 二进制 serve API 与 hostd 预期不一致，Phase 3 前已存在，与本次变更无关，未发送任何 prompt）。
