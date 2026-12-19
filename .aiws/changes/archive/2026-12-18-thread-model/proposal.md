# Change Proposal: thread-model

> Title: Thread / Provider Session 模型 + 恢复 / clear / Fork（ADR 0001–0011）
>
> Created: 2026-12-18T03:30:42Z

## Bindings

- `Change_ID:` thread-model
- `Req_ID:` SRV-004
- `Problem_ID:` none
- `Contract_Row:` SRV-004, WEB-073
- `Plan_File:` .aiws/plan/2026-12-18_11-30-42-thread-model.md
- `Evidence_Path:` .aiws/changes/thread-model/evidence/
- `Change_Type:` full-stack

## 目标与非目标

**目标：**
- 按已确认的 `GLOSSARY.md` 与 `docs/adr/0001`–`0011` 完成预上线断式会话模型改造：Thread（Project 下持久工作历史，UI“会话”）/ Run（执行实例与事件流）/ Provider Session（provider 原生恢复句柄）/ App Session（仅认证）彻底分离。
- server 新增 `threads` 与 `provider_sessions` 模型及迁移（每既有 run 一个 Thread）、`runs.thread_id NOT NULL` 不可改、`runs.provider_session_id`、唯一 `(host_id, provider, native_session_id)` 绑定与单 Thread 单活动 Run 约束；`/threads*` 取代 `/sessions*`，Thread 消息按全局 `events.id` 跨 Run 投影并可分页。
- hostd `rpc.provider_sessions.list/search/resume` 真实扫描/校验/恢复 provider 原生会话，未绑定恢复显式 Project；发送自动恢复最新 Provider Session（失败硬错不静默新建）；clear 同 Thread 新 Provider Session + 新 Run 并保留旧历史；Fork 同 Project 新 Thread + 新 Provider Session + Host 状态目录 Handoff Snapshot 路径。
- web 侧栏一 Thread 一行、跨 Run 时间线/Run 边界/清空分界、自动恢复提示与错误入口、clear/Fork 状态、Provider Session 导入 UI（替换裸 `Session ID` 输入）；按 ws-frontend-design 先冻结 `## Frontend plan` 再动标记。

**非目标：**
- `context-events` 的数值上下文事件 `run.context`/`run.compaction` 与真实上下文仪表（ADR 0012–0013，后续 change）；本 change 仅落地 `run.context_cleared` 边界事件 schema/时间线。
- 多用户/角色/组织；E2E 加密；原生 iOS/Android 应用；自建 push gateway；多 agent 并行/queue/steer/subagent；多 worktree 管理；P5 以后清单。
- 不做旧路由兼容垫片：预上线期直接删除 `/sessions*` 别名并同步改 docs/code/tests；不保留 cwd 猜项目或静默新建 provider session 的旧行为。
- 不修改 P2 传输限额语义与 P4 配对/Web Push 机制（仅因 run→thread 关联做必要的语义对接）。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = SRV-004（Thread/Provider Session 后端与协议）+ WEB-073（PWA Thread 生命周期重写）
- 问题修复：`Problem_ID` = none

## 现状与问题

- 术语与数据模型冲突：`GET /sessions` 只是 runs 别名，`opencode_session_id` 是字符串字段；server 无 Thread/Provider Session 表，无法表达“一个 Thread 多个 Run/多次上下文”。
- 静默丢上下文缺陷：web“继续此会话”携带 `opencode_session_id` 发起 `rpc.run.start`，但 hostd 从不解析该字段，始终 `create_session` 新建 provider 会话；旧 `session-fork.spec.ts` 只测裸 `Session ID` 输入框。
- UI 以 Run 为单位：继续会话在侧栏产生重复条目；无跨 Run 时间线、无 Run 边界/clear 分界、无自动恢复提示、无 Fork/Handoff Snapshot、无 Provider Session 导入 UI。
- 设计真值与基线分别见仓库根 `GLOSSARY.md` / `docs/adr/0001`–`0013` 与 `.aiws/changes/thread-model/evidence/baseline-2026-12-18.md`。

## 方案概述（What changes）

- 数据层：server `init` 增量迁移创建 `threads`、`provider_sessions`（`ps_` id、唯一绑定 `(host_id, provider, native_session_id)`、provider-specific locator、属于唯一 Thread）、给 `runs` 加 `thread_id NOT NULL`（触发器不可改）与可空 `provider_session_id`；一次性为既有每个 run 建 Thread 并尽量回填旧 `opencode_session_id` 的 Provider Session 绑定；事务/DB 约束保证每 Thread 至多一个活动 Run（running/awaiting_input/awaiting_approval）。
- 协议与 API：断式改 `/threads`、`/threads/recent`、`/threads/:thread_id`、`/threads/:thread_id/messages` 并删除 `/sessions*` 别名；`/runs*` 保留执行流；Thread 消息投影返回稳定全局事件 `id` 与 Run 归属；新增 Thread clear/Fork 与 Host Handoff Snapshot/Provider Session RPC（名称/字段在 docs-first 协议改造设计中先定稿）；`rpc.provider_sessions.list/search/resume` 由 host 扫描/校验、server 注入绑定信息；新 Run 首事件 `run.context_cleared`（clear 场景）携带前序引用。
- 编排语义：发送到无活动 Run 的 Thread 自动恢复最新 Provider Session（先完成 Run 创建/host 校验/恢复再投递输入，失败无空 Run 不静默新建）；clear 停旧 Run→等终态→新 Provider Session→新 Run（失败无半成品、旧历史只读保留）；Fork 由 server 生成有界只读 Handoff Snapshot，hostd 原子写 Host relay 状态目录（仅属主可读、不写工作区、可读校验失败即失败不内联），新 Run 只拿路径与固定安全说明；边界默认请求时最新可见事件，可选 `through_event_id`（校验本 Thread/可见性，半截项显式标注）。
- hostd：provider session 原生存储扫描/搜索与 resumable/locator 校验（OpenCode API/SQLite 行引用不得冒充可读 transcript 文件）；`rpc.run.start` 支持显式新建或恢复已有 Provider Session（失败不回落新建）；Handoff Snapshot 写入/权限/可读校验；clear 的新 Provider Session 路径；所有新 RPC 进入 `supported_rpc`/capabilities。
- web：Thread 侧栏/详情时间线（Run 边界、清空分界、全局事件游标分页、活动 Run 唯一目标）、自动恢复提示与硬错误 + “开启新上下文”、clear/Fork 入口与状态、Provider Session 导入 UI（绑定/未绑定标记、显式 Project 选择、不可恢复原因），并适配 Playwright fixture/e2e、自由深链/审批流程到 Thread/Run 关联。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `protocol/**`（新增 Thread/Provider Session/Handoff/context_cleared 共享类型与限额/校验）
  - `server/**`（db 模型/迁移/约束、HTTP `/threads*`、Thread 消息投影、RPC 编排、Handoff 调用）
  - `hostd/**`（provider session scan/search/resume、Handoff Snapshot 写入、rpc.run.start 恢复语义）
  - `cli/**`（如调用 `/sessions*` 或旧 run.start 字段则同步到新路由/参数）
  - `web/**`（store、侧栏/详情/时间线/LaunchPage、fixture/e2e/单测）
  - `docs/protocol.md`、`docs/hostd-local-api.md`（docs-first）与 `docs/**` 相关更新
  - `GLOSSARY.md`、`.aiws/requirements/**`、`.aiws/core/**`、`Cargo.lock`（如依赖变动）
- 可能影响的外部接口/使用方：
  - 断式移除 `/sessions`、`/sessions/recent`、`/sessions/:id`、`/sessions/:id/messages` 别名；新增 `/threads*`；WS/app HTTP/CLI 均需使用 Thread/Run/Provider Session 语义。
  - `runs.thread_id` 为 NOT NULL 不可改、`provider_session_id` 绑定；旧 `opencode_session_id` 仅作为 provider 元数据/历史迁入绑定，不再承担 Session 模型。
  - 旧“继续此会话”静默新建 provider session 的行为被移除，改为真实恢复或显式失败。

## 风险与回滚

- 风险：
  - R1 迁移/约束：既有 runs 迁移建 Thread 与 provider_sessions 绑定必须幂等；`runs.thread_id` 不可变触发器、唯一绑定、单活动 Run 事务需覆盖旧 SQLite 数据。
  - R2 hostd provider 恢复/native locator：OpenCode API/SQLite 行为、serve 重启/会话不存在/权限错误必须硬失败而非回落 `create_session`；需要测试可注入 provider client。
  - R3 clear/Fork 多步编排：停旧 Run 等待终态、hand-off 写文件、启动新 Run 均可能失败；需定义明确状态机/幂等与无半成品保证，防止悬挂空 Run/重复 Thread。
  - R4 web 大面积 e2e：侧栏/详情时间线/旧继续入口/深链审批/推送导航与 fixture 选择器需同步调整但保留既有断言语义；Playwright 桌面/平板/移动全绿。
  - R5 Handoff Snapshot 安全：路径必须位于 Host relay 状态目录（非工作区）、仅属主可读、固定安全模板；不得在日志/事件中泄露 transcript 内容。
  - R6 预上线断式兼容：旧 hostd/client 调 `/sessions*` 或旧 `rpc.run.start` 语义直接失败/不可用；部署时 server+hostd 同批重建，不写兼容垫片。
- 回滚方案（必须可执行）：
  - 未合并前直接废弃 `change/thread-model` 分支；所有文档/需求修改在单 change 内可整体回退。
  - 合并后回滚：`git revert <change commits>`；预上线数据库由备份恢复或重建（无生产数据承诺），hostd/server 二进制同批回退。
  - 部署回滚：备份 `server.db` 与旧 server/hostd 二进制；旧镜像/二进制与旧 web dist 同时恢复，避免跨版本协议不匹配。

## 验证计划（必须可复现）

- 依据 `AI_WORKSPACE.md` 与 `AI_PROJECT.md`：docs-first 更新 `docs/protocol.md` / `docs/hostd-local-api.md`；随后按顺序跑 `cargo fmt --check`、`cargo clippy --all-targets --all-features`、`cargo test --workspace`、`cd web && node node_modules/vitest/vitest.mjs run`、`cd web && node node_modules/vite/bin/vite.js build`、`cd web && node node_modules/@playwright/test/cli.js test`（desktop/tablet/mobile 全项目）、`python3 .aiws/tools/requirements_contract.py validate`、`python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`。
- 视觉/交互验收：1440/768/390 Thread 列表、跨 Run 时间线（Run 边界 + clear 分界）、自动恢复提示/错误、clear/Fork 状态、Provider Session 导入；截图与 DOM/对比度/A11y 探针按冻结 `## Frontend plan`；`ui-gate.mjs` 因 Svelte CSR SPA 不适用时记录原因。
- 证据路径：`.aiws/changes/thread-model/evidence/`（baseline、backend/frontend/verify/review/shots）。

## 验收摘要

- 迁移/模型：旧库幂等迁为每 run 一 Thread；`runs.thread_id` 改值被拒绝；同一 Thread 并发第二个活动 Run 被 server/DB 拒绝；`provider_sessions` 唯一键防重复绑定。
- API/投影：`/threads*` 工作且 `/sessions*` 返回 404；Thread Messages 跨 Run 按全局 `events.id` 分页稳定并暴露事件 id；Thread 详情/列表正确带 Run 状态与绑定信息。
- hostd：`rpc.provider_sessions.list/search/resume` 扫描/校验/恢复测试；未绑定恢复需显式 Project；恢复失败不静默新建；Handoff Snapshot 写入 Host 状态目录、权限/可读校验、失败即 Fork 失败；`run.context_cleared` 首事件正确。
- web：一 Thread 一行无重复；切换 Thread 选中唯一活动 Run/最近历史 Run；跨 Run 时间线显示边界与 clear 分界；自动恢复提示/成功/失败错误与“开启新上下文”；clear/Fork 操作与错误状态；Provider Session 导入 UI 显式 Project/未绑定高亮/不可恢复不可点；既有登录/审批/推送深链/布局/性能回归全绿。
- 门禁：Rust/Web 单测/构建/Playwright 全项目全绿；需求合同与 change 校验通过；证据/review 完整后 ff 合并归档并翻 SRV-004/WEB-073 DONE。
