# Quality Review — change opencode-serve-sdk

- 范围：`hostd/src/opencode_serve.rs`（新建，1050 行）、`hostd/src/run_manager.rs` serve-routing delta（约 +1232/−756）、`docs/hostd-local-api.md` serve 小节、`hostd/Cargo.toml`（tokio +io-util）、`hostd/src/main.rs`（mod 声明）
- 方法：只读审查（`git diff` + Read），未改代码、未跑构建/测试（已知：`cargo test -p relay-hostd` 23 passed，build/fmt/clippy clean）
- 结论：**通过（有条件）**——无 Critical 阻断；Warning 共 6 项，建议修其中 2 项（W1 字符串匹配 404、W3 catch-up 持锁）后再 finish；其余可在后续 change 跟进

## Verdict: PASS WITH WARNINGS

serve 常驻路径整体实现扎实：单例 `ServeManager`（refcount + linger 60s + health probe + crash restart）、SSE 重连退避、404 会话重建、`sessionID` 隔离、model blocklist 保留（`run_manager.rs:1843` 仍调 `validate_opencode_structured_model`）。回归风险最大的一次性 `opencode run` 删除是需求内行为（REQUIREMENTS 已写明移除），旧 `TempOpencodeConfigHome`/`signal_process_group`/`opencode_silent_timeout` watchdog 一并清理干净，无残留引用。

## Findings（按严重度排序）

### [Warning] W1 — `serve_send_prompt` 用字符串匹配判 404（`run_manager.rs` serve_send_prompt 内 `msg.contains("404")`）
- 现状：`prompt_async` 失败时把 anyhow 错误格式化成字符串再 `contains("404")`，成功才重试重建会话。`ensure_ok` 的错误形如 `session.prompt_async failed: http 404: ...`，目前能命中，但属于脆弱耦合——将来错误文案变化（或 body 里偶然出现 "404"）即误判/漏判。
- 最小修复：让 `prompt_async`/`http_request` 返回结构化状态码（或自定义 `ServeHttpError{status}`），按 `status == 404` 分支。测试：对 404→重建、非 404→stderr 各加一个单测（mock 层或抽函数判分支）。

### [Warning] W2 — stop/abort 路径错误被静默吞掉（`run_manager.rs:stop_run` serve 分支）
- 现状：`abort_session` / `delete_session` 均 `let _ =` 忽略结果；`signal=int` 时直接返回，无任何 `run.output/stderr` 反馈。serve 挂掉时用户点"中断"会无声失败，体验倒退（旧 PTY 路径 kill 失败至少返回 Err）。
- 最小修复：abort/delete 失败时发一条 `run.output(stderr, "opencode abort failed: ...")`；或至少 `tracing::warn!`（目前连 log 都没有）。

### [Warning] W3 — `serve_catch_up` 持有 `opencode_call_lock` 做网络 IO（`run_manager.rs:serve_catch_up` 首行 `_guard`）
- 现状：catch-up（`fetch_messages` 网络请求）全程持有 `opencode_call_lock`，与 `serve_send_prompt` 同一把锁。`session.status→idle` 每次触发 catch-up，若 serve 响应慢会阻塞用户发 prompt（最长达 rest 30s 超时）。
- 最小修复：catch-up 内只在读写 `opencode_session_id` 时短持锁，或拆分为"取 session 快照（持锁）→ 网络 fetch（放锁）→ 发事件"。注意 `ensure_serve_session` 无此问题（它不持锁）。

### [Warning] W4 — 并发 prompt 语义变化：旧"中断前一个"逻辑被丢弃，无替代说明
- 现状：旧 one-shot 路径在新输入到达且有 active pid 时先 SIGINT 中断再发新 prompt；新 `serve_send_prompt` 仅靠 `opencode_call_lock` 串行排队。若 serve 端对 busy session 的 `prompt_async` 是排队语义则无事，若是拒绝/并发混合语义则第二个 prompt 可能失败或交错，而代码无注释说明预期语义。
- 最小修复（二选一）：(a) 在 `serve_send_prompt` 注释中写明"依赖 serve 端排队语义，并发输入串行化"的假设；(b) 若 serve 实际拒绝 busy prompt，则在持锁等待前发一条 `stderr` 提示"上一条仍在执行，已排队"。建议至少做 (a)。

### [Warning] W5 — `permission_reply_validation` 是假测试（`opencode_serve.rs:990-998`）
- 现状：该测试只对字符串字面量做 `matches!` 断言，完全没有调用 `reply_permission` 的真实校验分支（真实校验在函数入口，需 endpoint；但可把校验抽成小函数 `validate_permission_reply` 后测它）。
- 最小修复：抽出 `fn validate_permission_reply(reply: &str) -> anyhow::Result<()>`，`reply_permission` 调用它，测试测该函数（含大小写 `ONCE` 被拒的用例）。

### [Warning] W6 — REQUIREMENTS 与实现接口名漂移
- 现状：`REQUIREMENTS.md` 新增段落写"发消息走 `POST /session/:id/message`（或等价 prompt 接口）；审批走 `POST /session/:id/permissions/:id`"；实际代码用 `POST /session/:id/prompt_async` 发消息、`POST /permission/:id/reply`（404 回退旧接口）审批。括号里"或等价"勉强覆盖前者，但审批接口主路径与文档完全对不上。
- 最小修复：把 REQUIREMENTS 两句改成实际接口名（`prompt_async` 主、`permission/:id/reply` 主 + legacy 回退）。归属上这是 spec-review 的事，此处仅从"文档准确性"角度记录。

### [Info] I1 — `split_sse_frames` 双扫描过复杂（`opencode_serve.rs:478-535`）
- 在 normalized 视图提 frame、又在原 buffer 二次扫描算 `consumed`，约 60 行。可简化为单次扫描（直接在原 buffer 上识别 `\n\n`/`\r\n\r\n` 边界）。当前实现有单测覆盖（partial 缓冲用例断言 `consumed==20`），逻辑正确，不必改，仅记录 AI-slop 嫌疑。

### [Info] I2 — `resize_run` 残留过时注释（`run_manager.rs` resize 内 `"Structured (MCP) runs don't have a PTY"`）
- serve 检查已在前面 return，该注释指向的分支实际是 codex-MCP。改一词即可，顺手修。

### [Info] I3 — 权限模式别名收窄（旧 `auto|allow|allow_all` → 新仅 `inherit|env` 反转判断）
- 默认行为一致（未设置即 AutoAllowAll），旧显式 `RELAY_OPENCODE_PERMISSION_MODE=auto` 用户在新代码走默认分支仍是 AutoAllowAll，结果相同。无实际回归，仅语义从"白名单"变"黑名单"，可接受。

### [Info] I4 — password env 快照不一致
- `serve_password()` 每次新建 endpoint 时读 env；serve 重启前后若 operator 改了口令，新旧 endpoint 混用。但口令运行时变更本就不在支持范围，且从不打日志/不落盘（`ensure_ok` 只 preview body，不碰 header），安全处理正确。

### [Info] I5 — 已知接受项确认
- `ApproveForSession→once` 映射、`question.*` 事件忽略（`map_serve_event` 末 `_ => {}`）：与任务上下文一致，不计为缺陷。
- `send_input` 空 prompt 静默丢弃：与旧路径行为一致，非回归。

## 回归风险评估（vs 旧 one-shot 路径）

| 维度 | 旧路径 | 新路径 | 风险 |
|---|---|---|---|
| 进程模型 | 每 prompt 一短进程 | 常驻 serve + refcount + linger 60s | 低：acquire/release 配对完整（start 失败回滚 `release`，stop 调 `release`）；hostd 崩溃残留 serve 进程是已知取舍 |
| 输出流 | JSONL stdout 解析 | SSE delta + idle catch-up 去重（`streamed_parts` 防复发） | 低：delta→`run.output`、已 stream 的 part 在 `part.updated` 去重，broadcast-Receiver 测试锁定该行为 |
| 工具调用 | `tool_use` 即 call+result | `called_tools`/`emitted_parts` 状态机拆 call/result | 低：`serve_tool_transitions` 单测覆盖 running/completed/error/首见 completed 四态 |
| 权限 | PTY 文本 y/n | `reply_permission` once/reject + legacy 404 回退 | 低：主/备接口双写；custom action 无映射时显式 Err（行为明确） |
| 中断/停止 | SIGINT 进程组 / SIGTERM+2s SIGKILL | `abort_session`（int 保留 run）/ abort+delete+finalize（term/kill） | 中：见 W2（错误静默）、W4（并发语义假设未写明） |
| 模型校验 | `validate_opencode_structured_model` | 保留，start 时仍调用 | 无 |
| share/plugin 隔离 | `TempOpencodeConfigHome` 强制 share=disabled 去 plugin | 移除（依赖 serve 侧配置/环境） | 需 spec-review 确认是否仍需保证；质量视角仅记录：旧测试 `opencode_structured_config_*` 已删，若隔离仍是需求则为测试缺口 |

## 测试充分性

- 现有覆盖（约 16 个新增/保留单测）：base64 向量、url_encode、split_model、SSE 切分/partial、frame data join + comment 跳过、properties/data 双 wrapper 解析、head/length 解析、Basic auth 头、tool 状态机、permission summary 双形状、delta 广播断言（`got.len()==1` 精确断言好）、permission 双事件断言、foreign session 忽略。质量高于平均 AI 测试。
- 缺口（按优先级）：
  1. `reply_permission` 真实分支：404 回退 legacy、非法 reply 拒绝——当前假测试 W5 未覆盖。
  2. `serve_send_prompt` 404→重建会话重试；非 404→stderr 不重试。
  3. stop_run：int 仅 abort 不 finalize；term/kill 走 abort+delete+finalize+release（需 mock endpoint 层）。
  4. SSE 断开→重连→`serve_restarted` 元数据；generation 变更后 `resume_serve_session` catch-up。
  5. catch-up 去重：streamed part 不复发（已有 broadcast 级覆盖一半，建议补 `fetch_messages` 驱动的集成级用例）。
  6. `question.*` / 未知事件忽略的显式断言（把"接受项"锁死，防止后人误删 `_ => {}`）。
  7. 并发两 prompt 串行化（`opencode_call_lock` 语义锁死）。
- 说明：任务称"13 new tests"，实际计数约 16（含保留的解析类测试）；live run 为隔离手工验证，仅覆盖 happy path，以上缺口均未被 live 覆盖。

## Docs 准确性（`docs/hostd-local-api.md` serve 小节）

- 准确：默认 serve、PTY 回退、`RELAY_OPENCODE_MODE` 别名（structured/json→serve，tui/pty→PTY）与代码 `opencode_mode_setting` 一致；env 列表（BIN/PASSWORD/PORT/HOST/HEALTH_MS/START_TIMEOUT_MS/PERMISSION_MODE）与 `opencode_serve.rs` 读取一致；"one-shot 已移除"属实。
- 可改进（非阻断）：未提 linger 60s、health 默认 5s/start 超时 15s、Basic 用户名固定 `opencode`、legacy permission 回退。建议补一行即可。

## Next（最小修复 + 重跑命令）

1. 修 W1：`prompt_async` 错误携带 `status`，按码分支；补 404/非 404 两单测。
2. 修 W3：catch-up 网络段放锁；或注释说明持锁有界（fetch 有 30s 超时，最坏阻塞 30s——若接受则降为 Info）。
3. 顺手（可选，不阻塞）：W5 抽函数真测；I2 改一词；REQUIREMENTS 接口名对齐（转 spec-review）。
4. 重跑：
```sh
cargo fmt --check && cargo clippy -p relay-hostd --all-targets && cargo test -p relay-hostd
```
