# relay — REQUIREMENTS

<!-- AIWS_MANAGED_BEGIN:requirements:contract -->
本文件是工作区需求的唯一真值来源。AI 在制定计划与执行测试时必须以此为准。

约束：
- 不写入任何 secrets（token、账号、内网端点等）
- `aiws update` 只维护本托管块；其余内容由项目自由编辑

相关合同：
- `requirements/requirements-issues.csv`：需求拆解执行合同（校验：`python3 tools/requirements_contract.py validate`）
<!-- AIWS_MANAGED_END:requirements:contract -->

本文件用于把当前项目在文档中已经明确写出的“目标/范围/约束/验收方式”固化为可执行的需求清单，便于后续迭代与回滚。

## 需求来源（当前唯一来源）

- `README.md`
- `AGENTS.md`
- （新增对齐来源）`tiann/hapi` 的公开文档（README、cli/README、server/README、WHY_NOT_HAPPY）
- （新增对齐来源）`slopus/happy` 的公开文档（DeepWiki 汇总；用于能力拆解与术语对齐）

## 术语

- **server**：中心服务（认证、路由、存储、WebSocket），供 PWA 与 hostd 连接。
- **hostd**：宿主机守护进程（PTY 进程运行器、事件 spooling，出站 WS 连接 server）。
- **cli**：本地命令行封装（通过 hostd 启动 runs，不直接拥有/管理工具进程）。
- **web**：Svelte PWA（runs 列表、实时日志、approve/deny/input）。
- **spool**：hostd 本地 SQLite 事件队列/重放机制，用于离线与断线重连。
- **hapi 对齐**：本项目的目标能力集合，参考 `https://github.com/tiann/hapi` 的功能与使用体验，并以本文件为唯一落地需求清单（避免每次回看 GitHub）。
- **run.tool**：会话的后端工具/模型标识（当前为 `opencode`），来自 `run.started.data.tool`，并体现在 sessions 列表的 `tool` 字段。
- **op_tool**：待审批的“操作工具名”（如 `rpc.fs.read` / `rpc.fs.write` / `bash`），用于审批相关 UI 展示与风险提示。

## 当前运行时范围（优先于历史规划文字）

- 当前 build 支持 `opencode`（hostd 托管 serve）与 `pi`（hostd 托管 `pi --mode rpc`）作为可启动的 run tool。
- `pi` 集成范围（SRV-006）：`tool:"pi"` 启动/输入/abort/停止、`run.context` estimate（`input + cacheRead + cacheWrite`）、`run.compaction`、`tool.call`/`tool.result`（`actor:"pi"`）、`provider_session`（`provider:"pi"` + `locator_kind:"transcript_file"`，位于 `<relay_state_dir>/pi-sessions`）扫描与恢复、模型发现与默认模型切换、CLI `relay pi` 与 PWA 选择/模型/会话导入。
- `codex` 属于后续计划，不属于当前验收范围，也不应在当前 UI / CLI / host capability 中作为已支持工具暴露。
- `claude`、`iflow`（以及其他非 `opencode`/`pi` tool）已不属于当前产品范围。
- 本文件后续若仍出现旧的多后端规划文字，应视为历史背景，不覆盖本节对当前运行时范围的约束。

## 目标（Goals）

- 在宿主机上运行 OpenCode，并通过移动端友好的 PWA 远程监控与控制。
- 以多组件方式交付：Rust workspace（server/hostd）+ Bun CLI（cli）+ Svelte PWA（web）。
- 基于事件模型通过 WebSocket 串联：PWA ↔ server ↔ hostd，并支持远程输入（remote input）。
- hostd 支持离线/断线重连后的事件重放（spool replay）。

## 非目标（Non-goals）

- 该仓库处于 active development；文档中标注为 “skeleton” 的部分不承诺完整功能，只要求能按 README 的方式启动/演示。
- cli 不直接拥有/管理工具进程（由 hostd 负责 PTY/进程相关能力）。
- 事件类型作为稳定 API：不允许在无版本升级的情况下删除/重命名既有事件字段（仅允许兼容性新增字段）。

## hapi 功能对齐（Alignment Requirements）

本节把 `tiann/hapi` 的能力拆解为本项目的需求清单，并按阶段逐步达成。

### 对齐原则

- **单用户 self-host（local-first）**：默认假设为个人使用；无需 Happy 那种多用户/云端复杂度。
- **远程可控**：从手机/浏览器远程监控与控制本机/多台机器上的会话。
- **当前收敛范围**：当前阶段只支持 `opencode`；其他后端后续按需恢复。
- **最小可信配置**：
  - 鉴权 token 可通过环境变量或本地配置文件设置；环境变量优先。
  - hostd ↔ server 使用 TOFU（Trust On First Use）：首次连接将 `host_id` 绑定到 `sha256(host_token)`；后续必须匹配。
  - 开箱即用：hostd 首次启动可自动生成并保存 `host_id/host_token`，用户只需配置 server 地址即可连接。

## happy 功能对齐（补充对齐清单）

本节用于把 `slopus/happy`（Happy Coder）的能力拆解为可执行需求清单，避免每次回看 GitHub。

> 注：Happy 的官方实现以多端客户端（React Native/Expo）为主，并包含端到端加密与跨端同步。
> 本项目当前阶段以 `hapi` 的“remote workflow layer + PWA 控制”路径为主，因此会把部分能力标为后续或 NON-GOAL。

### happy 的关键模型（我们应对齐的“概念”）

- **Session 是一等公民**：会话绑定 `machine + working directory`，围绕 session 管理 UI/状态/历史。
- **Tool system + 权限控制**：会话可以触发工具调用（fs/git/rg/bash 等），用户可审批/拒绝。
- **Machine 管理**：多机器在线状态、能力、远程操作（RPC）。
- **实时同步**：客户端能实时看到 session 的输出/状态变化（不要求照搬 Happy 的同步实现）。

### happy 对齐原则（本项目落地口径）

- **保持现有架构**：继续使用 `server/hostd` + WS fan-out + HTTP API；不引入 Happy 的 React Native 体系。
- **认证维持单管理员**：保留 `/auth/login` 密码登录 + JWT（CLI/API 继续 Bearer）；浏览器端按 WEB-082 使用一次性配对码/登录换取 30 天 HttpOnly Cookie 应用会话（不再把 token 写 localStorage 或 WS URL），不引入 Happy 的多用户体系。
- **不做 E2E 加密**（后续可选）：当前 `events` 存储与消息模型只保证 redaction（避免 secrets 落库），不承诺端到端加密。

### happy 能力拆解（按模块）

#### H1：Session 模型（对齐 Happy 的 session-based model）

- 目标：
  - 使用统一模型：**Thread**（Project 下持久工作历史，UI“会话”仅指 Thread）/ **Run**（一次执行实例与 `(run_id, seq)` 事件流）/ **Provider Session**（provider 原生可恢复句柄）/ **App Session**（仅认证）；术语真值见 `GLOSSARY.md`，决策见 `docs/adr/0001`–`0013`。
  - Thread 列表/历史时间线可在 PWA 查看与切换：跨多个 Run 以全局 `events.id` 游标投影，并显示 Run 边界与 `run.context_cleared` 清空分界；同一 Thread 至多一个活动 Run。
  - 上下文状态由 Host 以 `run.context` 状态快照与 `run.compaction` 压缩边界上报，PWA 展示真实四态上下文仪表与压缩记录（详细条款见 `SRV-005` 与 `WEB-083`）。
  - 支持无活动 Run 的 Thread 发送时自动恢复最新 Provider Session（失败明确报错、不静默新建）、clear（同 Thread 换新 Provider Session + 新 Run、旧历史只读保留）与 Fork（同 Project 新 Thread + 新 Provider Session + 只读 Handoff Snapshot 路径）。
- 非目标：
  - 不实现 Happy 的跨端加密同步与离线合并策略。
- 验收（dev）：
  - `/threads`、`/threads/recent`、`/threads/:thread_id`、`/threads/:thread_id/messages` 提供 Thread 列表、详情与跨 Run 消息投影；`/sessions*` 别名被移除；`/runs*` 继续作为执行流接口；`/auth/session` 仅作为 App Session 端点。
  - web 端能按 Thread 选择/切换并展示对应历史，无活动 Run 时发送自动恢复（或硬失败），可 clear 与 Fork；详细条款见 `SRV-004` 与 `WEB-073`。
  - hostd 从 provider 原生 usage/context 上报 `run.context`（`report`/`estimate`/`percentage`/`unknown`）与 `run.compaction`，server 二次校验/去重/透传，web 用真实上下文仪表替换消息数估算；详细条款见 `SRV-005` 与 `WEB-083`。

#### H2：Messages / Rendering（对齐 Happy 的 “chat interface + markdown”）

- 目标：
  - messages 线程展示（已具备基础），并支持基本的 markdown 渲染（MVP：代码块/链接）。
- 非目标：
  - 不对齐 Happy 的完整富文本/语法高亮栈；先保证可读、可用。
- 验收（dev）：
  - web 中 Messages 视图可读（至少：换行、code block 不挤压）。

#### H3：Tool system（对齐 Happy 的 tool execution）

- 目标：
  - 工具调用要有明确的“工具名/参数/结果/错误”结构（避免仅靠 output 文本解析）。
  - 工具权限：需要审批的工具调用产生 `permission_requested`，并可在 web 上 approve/deny。
  - Codex/Claude：通过 MCP（`relay mcp`，stdio）把工具调用转发到 hostd local API，形成 `tool.call/tool.result` 事件；其中写入与执行类操作需要 PWA 审批。
- 非目标：
  - 不引入 Happy 的插件系统；工具清单固定/可扩展即可。
- 验收（dev）：
  - 至少覆盖只读工具：`fs.read/fs.search/git.status/git.diff`（已有雏形：local + ws-rpc）。
  - 覆盖可审批工具：`rpc.fs.write` 与 `rpc.bash`（或等价），能在 web 的会话详情中 approve/deny，并在 approve 后继续执行、deny 后返回错误。
  - 工具调用具备可审计事件（events 中可追踪一次调用的 request_id 与结果）。

#### H4：Machine 管理（对齐 Happy 的 machine list + remote operations）

- 目标：
  - host 列表、在线状态、last_seen（已具备基础）；并扩展为“机器能力”可发现（MVP：支持哪些 tools）。
- 非目标：
  - 不做复杂的机器注册/租户管理。
- 验收（dev）：
  - `GET /hosts` 返回 `online + last_seen_at`，并额外包含 `capabilities`（MVP 可 hardcode 或由 hostd 上报）。

#### H5：Task/TODO（对齐 Happy 的任务管理/Zen）

- 目标：
  - web 端提供 per-session 的 todo 列表（已具备 localStorage 版本的基础），并允许从输出提取建议。
  - 当 `tool=opencode` 时，todo 应优先基于 OpenCode 的结构化 session todo / task 状态展示，而不是仅依赖 `run.output` 文本提取。
  - 当 OpenCode 任务完成后，PWA 中对应计划项应自动刷新为 completed；文本提取只允许作为结构化状态缺失时的兜底。
- 非目标：
  - 非 OpenCode runner 暂不强制切到 server-backed todo；可继续使用浏览器本地版本。
- 验收（dev）：
  - web 端 todo 刷新后仍存在；可一键把 `TODO:` 建议加入列表。

#### H6：Sync/Encryption（Happy 的核心差异点）

- 当前状态：NON-GOAL（明确不做）。
- 后续可选：若未来要支持多端同步，优先考虑：
  - 明确消息/工具调用结构后再做同步；
  - 先做 server-side 同步（受控）再考虑端到端加密。

### 功能矩阵（按组件归类）

#### CLI（对齐 hapi CLI）

- **会话启动**：提供 `relay codex|claude|gemini|iflow`（或等价子命令）在本机启动会话，并自动注册/关联到 server（无需手写 curl）。
- **远程控制**：提供发送输入、停止会话等命令（对齐“手机端操作”与“命令行兜底”两种路径）。
- **鉴权管理**：提供 `auth status/login/logout`（或等价）用于配置/保存 token（环境变量优先）。
- **诊断与自检**：提供 `doctor`（或等价）输出版本、连接性、daemon 状态、日志位置、常见依赖检查。
- **后台守护（daemon）**：支持将长会话托管到后台进程，提供 start/stop/status/list/logs 等管理命令。
- **多后端 runner**：根据后端选择不同的启动/交互策略（至少保证 PTY 交互、输出上报、远程输入可用）。
- **MCP bridge（Codex/Claude）**：提供 stdio MCP server（`relay mcp`）把 Codex/Claude 的工具调用转发到 hostd local API；其中 `fs_write`/`bash` 等写入/执行类操作必须走 `run.permission_requested` 并在 web 中审批。

#### Server（对齐 hapi-server）

- **统一鉴权**：提供供 CLI 与 web 使用的鉴权入口（当前为 `/auth/login` + JWT；后续可补 token 直登/单用户模式优化）。
- **会话与机器管理**：可查询 runs/sessions 与在线机器（hosts），并具备“在某机器上发起新会话”的能力。
- **实时更新通道**：web 端能实时看到输出、状态变化、审批请求等（当前为 WS fan-out；后续可补更稳定的订阅/重连策略）。
- **持久化**：SQLite 持久化 runs/events/权限请求等必要状态，支持审计/回放最小信息。
- **安全边界**：默认不存 raw input；存储 redacted + sha256；禁止 secrets 进入日志/持久化。

#### hostd

- **多会话 PTY 托管**：为每个 run 创建 PTY，捕获 stdout/stderr，上报事件；接收远程输入写入 stdin。
- **离线/断线重连**：spool 事件持久化与 replay，支持 `run.ack` 清理已确认事件。
- **本地控制面**：提供本地 unix socket API（创建 run、输入、停止、列出运行中会话）。
- **权限审批（后续阶段）**：将需要用户确认的动作上报为可审批事件，并支持 remote approve/deny。
- **文件与 git 能力（后续阶段）**：为 web/cli 提供文件浏览、搜索、git status/diff 等（默认只读、严格路径限制）。

#### Web / PWA

- **远程监控**：runs 列表、状态、实时日志。
- **远程控制**：发送输入、停止会话；展示 awaiting_input/权限请求并提供 approve/deny。
- **日志查看（排障）**：在 web 中可查看 server 日志（`/server/logs/tail`）与 hostd 日志（`rpc.host.logs.tail`）。
- **文件与 git（后续阶段）**：浏览文件、查看 git diff、搜索文件内容。
- **todo（后续阶段）**：对会话输出/消息提取 todo 并可跟踪进度。

## 功能需求（Functional Requirements）

### server（Rust）

- 提供认证（auth）。
- 提供路由（routing）。
- 使用 SQLite 作为存储（storage）。
- 提供 WebSocket：
  - 支持 PWA 连接。
  - 支持 hostd 连接。
- 提供会话消息 API（用于 web 的结构化消息视图）：`GET /sessions/:id/messages?limit=200`
  - 返回按时间排序的消息列表（MVP：events 表的视图）。
  - 对 `tool.call` / `tool.result` / `run.permission_requested` 等事件，响应中可选携带结构化 `data` 字段（来自 events.data_json 的解析结果）。
  - 支持可选 `include_output=false`，用于事件/卡片视图抑制海量 `run.output` 回放，仅保留结构化事件。
- 提供 server 日志 tail（排障）：`GET /server/logs/tail?lines=200&max_bytes=200000`（需要 JWT；默认 docker 写入 `/data/relay-server.log`，可用 `SERVER_LOG_PATH` 覆盖）。
- 提供密码哈希生成能力（Argon2），用于创建可登录的凭据（见 README 的 `--hash-password` 用法）。
- [Req_ID: SRV-001] host 心跳超 `RELAY_HOST_OFFLINE_STALE_SECS`（默认 60s）其 running runs 标 stale；`POST /runs/:id/input` 对未知 run 回 410 `{"reason":"unknown_run"}`、stale run 回 410 `{"reason":"stale_run"}`、正常 run 204 不变（成功 204 仍不入库，保持 host 回显语义）。

### hostd（Rust）

- 作为宿主机守护进程：
  - 运行 PTY 交互进程（PTY runner）。
  - 以出站方式通过 WebSocket 连接 server（outbound WS）。
  - 支持 `run.stop` 的 `signal`：`int | term | kill`（其中 `int` 语义等价“Ctrl+C 中断”，用于取消当前生成/操作；`term/kill` 用于结束进程）。
  - Codex 运行模式（可选增强）：
    - 支持通过 `RELAY_CODEX_MODE=tui|structured|auto` 控制 codex 启动方式（默认 `tui`）。
    - `structured`：使用 `codex mcp-server`（兼容探测 `codex mcp serve`）启动 Codex MCP server，并通过 MCP `tools/call`（`codex` / `codex-reply`）驱动会话；输入仍走 `run.send_input`（按行作为 prompt）。
    - `auto`：自动探测 Codex MCP server 的启动参数并持久化到 `~/.relay/tool-mode-cache.json`；默认满足“运行 5 次或 24 小时”触发再次探测（可用 `RELAY_TOOL_MODE_AUTO_RUNS` / `RELAY_TOOL_MODE_AUTO_TTL_SECS` 覆盖）。
    - 探测超时可通过 `RELAY_CODEX_PROBE_TIMEOUT_MS` 配置（默认 5000ms）。
  - OpenCode 运行模式（MVP，结构化消息优先）：
    - 支持通过 `RELAY_OPENCODE_MODE=structured|tui` 控制 opencode 启动方式（默认 `structured`）。
    - `structured`：
      - hostd 在收到 `run.send_input` 后调用 `opencode run --format json`（必要时带 `--session <id>` 续聊）。
      - structured 调用必须与用户全局 `opencode` 配置隔离：使用临时 `XDG_CONFIG_HOME`，强制 `share=disabled`，移除 `plugin`，并避免继承交互式 stdin，防止只返回 share 链接或挂起。
      - 解析 opencode 的 JSONL 事件并映射为 relay 事件：
        - `text` → `run.output`（markdown 原文）
        - `tool_use` → `tool.call` + `tool.result`（args/result 存在 `data_json`，供 web 富渲染）
        - `error` → `run.output`（stderr）
      - 为避免非 TTY 下的交互式权限提示，hostd 默认注入 `OPENCODE_PERMISSION={"*":"allow"}`（若用户已显式设置则不覆盖）。
        - 可通过 `RELAY_OPENCODE_PERMISSION_MODE=inherit` 禁用注入，仅继承环境变量（默认：auto allow-all，保持兼容）。
      - `run.started`（opencode structured）需携带权限模式元信息（用于 web 展示，不提供编辑）：
        - `permission_env_set`：布尔值，表示是否用户显式设置了 `OPENCODE_PERMISSION`。
        - `permission_mode`：`env | relay_auto_allow_all | inherit`。
        - `model`：当本次运行显式指定模型时，记录本 run 使用的 `provider/model`。
        - `opencode_session_id`：当本次 structured 运行已创建或续接 OpenCode session 时，记录稳定的 OpenCode session 标识，供 server/web/cli 做 session 级操作。
      - hostd 应能从宿主机 `opencode` 配置读取可用模型清单与默认模型，并通过 host info 暴露给 web/cli；读取失败时返回错误摘要而不是伪造模型列表。
      - hostd 应把 OpenCode session identity 持久化并向 server/web/cli 暴露，避免 hostd 进程重启后只剩 relay `run_id` 而丢失 OpenCode session 语义。
      - 结构化事件的敏感信息处理：
        - `tool.call.args` 与 `tool.result.result.raw_part/title/output` 需经过 redaction 后再进入事件流/落库（避免 secrets 泄露）。
        - `tool.result.duration_ms` 可选；未知时不应伪造为 0。
      - `run.stop`：
        - `signal=int`：尝试 SIGINT 当前 opencode 子进程（取消当前生成），run 继续可输入。
        - `signal=term|kill`：结束 run 并发出 `run.exited`。
    - `tui`：按 PTY 方式启动（类似直接在终端里运行 opencode），输出以 xterm.js 渲染为主。
    - 二进制路径解析：支持 `RELAY_OPENCODE_BIN=/path/to/opencode` 与 shims 的 `~/.relay/bin-map.json`。
  - OpenCode 运行模式（serve 常驻，默认结构化路径，HST-023）：
    - hostd 自行拉起并托管 `opencode serve` 常驻进程（默认结构化路径）：懒启动、经 `/global/health` 探活、崩溃后自动重拉、随 run 启停。
    - 订阅 `GET /event` SSE 并映射到现有事件包络：文本类事件 → `run.output`；工具类事件 → `tool.call`/`tool.result`；`permission.asked` → `run.permission_requested`；会话状态类 → 对应状态事件；未知事件忽略。
    - 发消息走 `POST /session/:id/prompt_async`；审批走 `POST /permission/:id/reply`（legacy `POST /session/:id/permissions/:id` 仅 404 回退）；中断走 `POST /session/:id/abort`。
    - 一次性 `opencode run` 短进程路径已移除；PTY 仅保留为 `RELAY_OPENCODE_MODE=tui` 回退路径。
    - server/web 无需变更：事件形状复用现有包络，spool/ack/coalescer 与事件视图渲染逻辑不变；`opencode_session_id` 沿用现有元数据字段。
    - serve 认证口令仅经环境变量（如 `OPENCODE_SERVER_PASSWORD`）注入，不入 git、不写盘、不打日志。
- 事件 spooling 与重放：
  - 将待发送事件持久化到本地 SQLite spool DB。
  - 断线后重连时重放未送达事件。
  - 可通过 `SPOOL_DB_PATH` 配置 spool DB 路径（默认：`data/hostd-spool.db`）。
- [Req_ID: HST-024] hostd 保活交付（`scripts/hostd-keepalive.sh` + `scripts/relay-hostd.service` + `docs/deploy.md`）；server 对超阈值离线 host 写 WARN 告警（联动 SRV-001 的 stale 标记；默认阈值可配；不改 spool/事件协议）。

### cli（Bun）

- 作为本地命令包装层，通过 hostd 启动 runs。
- 远程/本地启动 run 时，CLI 应支持透传可选 `model` 字段到 hostd local API / WS RPC；当前至少用于 `opencode` structured runs 的 per-run model override。
- 提供登录能力（示例：`bun run dev login ...`）。
- 提供通过 WebSocket 发送远程输入能力（示例：`bun run dev ws-send-input ...`）。
- 安装体验（macOS/Linux）：
  - `npm i -g @aipper/relay-cli` 在 `postinstall` 阶段 best-effort 下载并安装 `relay-hostd` 到 `~/.relay/bin`（失败不阻断安装，可手动 `relay hostd install`）。
  - `--yes/-y` 或 `RELAY_YES=1` 可跳过确认（用于自动安装/提示场景）。
  - Linux（systemd）：打包目录内置的 `client-init.sh` / `install-hostd-systemd-user.sh` 安装 user service 时，应能兼容 `XDG_CONFIG_HOME` 与 systemd user manager 环境不一致的场景（避免 `Unit relay-hostd.service does not exist`）。
- 常驻体验：
  - 运行 `relay codex/claude/iflow/gemini` 或本地 `relay runs/fs/git/local ...` 时，若本地 unix socket 不存在则自动拉起 `relay-hostd`（等价 `relay daemon start`）并等待就绪。
- 开箱即用（个人使用）：
  - `relay init --server http://<vps>:8787 --start-daemon` 可一条命令完成“写入 server 配置 + 常驻启动 hostd”（也可通过 `RELAY_START_DAEMON=1` 启用）。
  - Linux（systemd）：`relay init --server http://<vps>:8787 --install-systemd-user` 可一条命令完成“写入 server 配置 + 安装并启用 systemd user service”（也可通过 `RELAY_INSTALL_SYSTEMD_USER=1` 启用）。

### web（Svelte PWA）

- 提供移动端友好的 UI。
- 支持：
  - runs 列表与状态查看；
  - 实时日志（live logs）；
  - 审批与输入流转：approve/deny/input。
- 交互与信息展示（MVP）：
  - 浏览器登录（`/auth/login`）或一次性配对码（`/#/pair?code=`）成功后由服务端设置 HttpOnly `SameSite=Lax` `relay_session` Cookie（30 天 TTL），刷新/重启 PWA 通过 `GET /auth/session` 恢复会话；不再将 token 持久化到 localStorage 或放入 `/ws/app?token=` 查询（取代旧 localStorage token 持久化，见 WEB-082）。
  - 提供“记住密码（本机）”开关；开启后将密码存入 localStorage，并在 token 失效时可自动重登（个人使用；共享设备不建议开启）。
  - 认证失败（HTTP 401 / WS 4401 / Cookie 会话过期或撤销）时清除客户端会话态并回到登录页，提示“登录已过期”；未完成的深链（如审批通知）在重新登录/配对后恢复。
  - 首页以 Thread 维度展示列表（Project 分组；同一 Thread 的多个 Run 不重复占侧栏行），待审批时每条显示“等待原因 + 会话工具/模型（run.tool）+ 待审批操作工具名（op_tool）”。
  - 列表仅展示状态，不提供 approve/deny，避免误操作。
  - 会话详情以消息流为主视图，并显示 `run_id`、`status`、`host_id`、`cwd`、host 在线状态（圆点 + 文本）、工具/模型（简单 SVG 图标，品牌色）、权限模式元信息；不展示 host 名称。
  - 工具/模型图标不提供点击说明。
  - 权限模式在详情页仅展示，不提供编辑。
  - 会话详情不展示开始/结束时间。
  - 会话详情显示最后活动时间（相对时间）。
  - 会话详情的状态标签颜色与列表保持一致。
  - 手机单列模式下，详情页提供“返回列表”按钮。
  - 输出页提供“全屏查看”按钮（横屏或大屏使用），全屏采用当前页覆盖层而非新路由，并提供“退出全屏”按钮；不支持 ESC/手势关闭；不隐藏顶部状态与 tabs。
  - 会话详情不提供复制 run_id/cwd 的快捷按钮。
  - 会话详情提供手动刷新消息/输出的按钮。
  - 会话详情空消息时不显示提示文案。
  - WebSocket 断开时，会话详情显示离线提示条，并提供“重连/刷新”按钮。
  - 会话处于错误状态时，详情页显示错误原因摘要（优先：exit_code + 最后 stderr 片段，stderr 截断 200 字符）。
  - 会话详情提供“停止会话”按钮（需要二次确认）。
  - 会话详情提供“中断（Ctrl+C）”按钮（不需要二次确认），用于发送 `run.stop signal=int`，尽量只中断当前生成而不结束会话。
  - 待审批时，以弹窗/浮层方式展示 approve/deny，弹窗展示会话工具/模型（run.tool）+ 待审批操作工具名（op_tool），并提供“查看完整参数”展开区与风险提示（读/写/执行类型）。
  - 风险类型可基于待审批操作工具名（op_tool）的静态映射（例如 `rpc.fs.read`=读，`rpc.fs.write`=写，`bash`=执行；允许带/不带 `rpc.` 前缀）。
  - 输入默认通过按钮触发弹出输入框；在“消息”tab 下提供底部输入框（Enter 发送 / Shift+Enter 换行），并保留“更多/弹窗”入口用于多行编辑。
  - 输入弹窗提供快捷输入按钮（固定：`y` / `n` / `continue`）。
  - 输入弹窗不保存输入历史。
  - 会话列表按机器分组展示；分组标题显示“在线状态圆点 + 机器名（缺失时用 host_id） + last_seen（始终显示）”。
  - 机器在线圆点不提供 tooltip。
  - 机器分组支持折叠/展开。
  - 机器分组折叠状态需要持久化（刷新后保持）。
  - 不提供“全部折叠/全部展开”快捷操作。
  - 分组内按最近活跃时间降序排序。
  - 会话状态展示为“文字 + 颜色标签”，包含：运行中 / 待审批 / 待输入 / 已结束 / 错误。
  - 错误判定：`exit_code != 0` 或出现 `tool.result ok=false`。
  - 会话列表仅在待审批时显示会话工具/模型（run.tool，品牌色 SVG 图标）与待审批操作工具名（op_tool）；`cwd` 仅在宽屏展示。
  - 会话列表覆盖全部历史会话，支持滚动触底加载更多（每页 20 条）。
  - 加载更多时显示加载中指示。
  - 会话列表空状态不显示文案（留空）。
  - 会话列表支持搜索/过滤（仅按会话标题/摘要；若无标题/摘要，临时按 `run_id` 过滤）。
  - 会话列表优先显示会话标题（若 server 提供）；无标题时不显示占位。
  - 会话列表显示摘要（优先使用 server 提供的摘要，最多 60 字符；缺失时不显示；待审批时隐藏摘要）。
  - 会话列表不单独显示“待输入”提示（由状态标签表达）。
  - 会话列表不展示 run_id。
  - 会话列表显示最后活动时间（相对时间），放在摘要下方小字。
  - 会话列表高亮当前选中会话（背景色 + 左侧彩色条）。
  - 待审批状态使用警示色（黄/橙系）。
  - 待输入状态使用橙色提示。
  - 错误状态使用红色提示。
  - 运行中状态使用绿色提示。
  - 已结束状态使用灰色提示。
  - 状态标签不提供 tooltip。
  - 会话列表不显示未读更新提示。
  - 顶部显示连接状态（圆点 + 文字）；WebSocket 断开时启用 10s 轮询刷新 runs/hosts。
  - 会话详情提供“事件 / 终端”顶部标签切换；默认进入“事件”视图；终端仅用于查看原始上下文。
  - 事件视图与终端视图必须分离 output 订阅策略：对 TUI 工具（如 `codex/claude/iflow/gemini`），事件视图默认不请求/不订阅海量 `run.output`；仅在终端视图或明确需要 output 的模式下才回放/订阅输出。
  - 移动端（<=640）打开会话时，默认始终进入“事件（会话卡片流）”视图（对齐 hapi 的 structured-first 体验），不得自动进入“终端”视图。
  - 移动端在以下场景必须回到“事件（会话卡片流）”作为优先视图：首次进入会话、刷新后恢复会话、从列表切换到其他会话。
  - 移动端“终端”入口为次级入口，仅在用户主动点击“终端/输出”入口后进入；再次切换会话时不继承到新会话。
  - 移动端会话卡片流中，`run.permission_requested`、`run.awaiting_input`、`tool.call/tool.result` 等结构化卡片优先展示，不应被原始终端输出默认淹没。
  - 响应式断点：<=640（手机单列，列表→详情全屏切换）；641–1024（平板双栏，列表+详情）；>=1025（桌面双栏，列表宽度固定 320–360px）。
  - 输出页保留最近内容按可视高度动态裁剪：`visibleLines = floor(viewHeight / lineHeight)`，`bufferLines = clamp(visibleLines * 4, 200, 2000)`。
  - 输出页自动滚动暂停时显示“跳到最新”按钮。
  - 输出页提供“暂停/继续”自动滚动的显式控制按钮。
  - 输出页默认处于“继续（自动滚动）”状态。
  - 点击“跳到最新”会同时恢复自动滚动。
  - 自动滚动关闭时显示“已暂停”状态提示（输出区域右上角），点击可恢复自动滚动。
  - 输出页暂停自动滚动后，从最后一次手动滚动起 10 秒无动作则自动恢复（即使通过“暂停”按钮触发）；自动恢复不提示。
  - 输出页空内容不显示提示文案。
  - 输出页提供“复制全部输出”按钮。
  - 复制输出成功后显示简短 toast 提示。
  - 输出页不提供下载为文件功能。
  - 对 TUI 工具（`codex/claude/iflow/gemini`），输出页默认以“终端屏幕快照（方案 B v1）”展示：只展示当前屏幕（默认 80x24），不追加日志；不提供历史回看（后续再做 scrollback/transcript）。
  - 输出页提供搜索功能（仅本页搜索，不请求后端）。
  - 输出搜索支持高亮命中。
  - 输出搜索提供“上一处/下一处”跳转。
  - 输出搜索为大小写不敏感匹配，不提供切换。
  - 输出搜索不支持正则表达式。
  - 输出搜索显示命中数量（如 3/12），搜索框在输出页顶部，并带清空按钮。
  - 输出搜索框不显示占位提示文本。
  - 输出搜索高亮颜色为橙色。
  - 当前命中使用更深色强调。
  - 清空搜索不自动滚动回顶部。
  - 输出搜索不做实时匹配，需手动触发（按钮或 Enter 均可）；Enter 不用于跳转下一处。
  - 输出搜索支持键盘快捷键切换上一处/下一处（↑/↓），搜索框聚焦时仅用于搜索跳转。
  - 进入输出页时搜索框自动聚焦（含手机端），不影响自动滚动。
  - 待审批时，消息流内插入“审批请求卡片”（与弹窗并存）；卡片展示会话工具/模型（run.tool）+ 待审批操作工具名（op_tool）+ 参数摘要（最多 80 字符） + 发起时间。
  - 事件流以“turn（用户输入）→ parts（工具/系统/assistant 输出）”的结构展示（对齐 opencode share 的观感）；`tool.call/tool.result` 优先展示结构化 JSON（来自 messages API 的 `data` 字段），并可展开查看详情。
  - 事件视图默认不展示海量 `run.output`（避免淹没结构化事件）；默认仅对 `tool=opencode` 的会话保留 `run.output` 作为结构化 text 的承载。
  - 事件视图顶部提供“输出摘要（tail）”与“打开终端”入口；TUI 输出默认仅在终端视图查看。
  - “启动运行”页应根据所选 host 动态展示当前可用的受支持工具（至少 `codex` / `claude` / `iflow` / `opencode`）；若 host 提供 `opencode` 模型列表，则 UI 提供模型下拉，否则沿用 host 默认模型。
  - PWA 应提供 Thread lifecycle 入口：按 Project 新开 Thread、切换已有 Thread、无活动 Run 自动恢复 Provider Session、clear 开启新上下文、Fork 当前 Thread，并可查看跨 Run 历史对话（见 WEB-073 / SRV-004）。
  - “启动运行”页应记住每个 host 最近一次成功启动的 `cwd`，并在路径不存在/不是目录时给出面向用户的明确错误提示。
  -（hapi 对齐：卡片可操作性）移动端会话卡片流中，结构化卡片需要提供可操作 footer（参考 hapi 的 ToolCard/PermissionFooter/AskUserQuestionFooter 体验）：
    - `tool.call` / `tool.result`：以 ToolCard 展示 tool 名称、参数摘要、运行状态（pending/success/error）、耗时；支持“展开/折叠详情”和“复制 JSON/文本”。
    - `run.permission_requested`：以 PermissionCard 展示 `op_tool` / `op_args_summary` / 风险提示；footer 提供 approve/deny。
    - `run.permission_requested` 若携带结构化问答（新增字段 `questions`，详见协议扩展条款），web 必须在卡片内渲染表单并随 approve 一并提交 `answers`（而不是要求用户去终端复制粘贴）。
    -（hapi 对齐：会话级允许）web 的 approve 支持可选决策字段 `decision=approve_for_session`，并可携带 `allow_tools=[...]`（操作工具白名单）。hostd 在同一 run 生命周期内缓存该白名单，对匹配的后续 `op_tool` 自动通过审批（仍需生成可审计事件）。
    - 审批决定（decision/allow_tools/answers）必须可回放：server 落库并在 messages API 中返回（MVP：允许挂在 `tool.result.data` 或新增 `run.permission_decided` 事件；不允许仅存在于前端内存）。
    - 向后兼容：上述字段均以“新增字段”方式扩展；旧版本 client/hostd 必须忽略未知字段并保持 approve/deny 基本闭环可用。
  - 消息流区分用户/助手/系统角色的视觉样式（用户右对齐、助手左对齐、系统居中；系统消息更小字号与弱色，且无气泡仅文本；用户/助手使用气泡背景；用户用品牌色，助手用中性灰；用户/助手/系统均显示时间戳，格式为绝对时间，位置在气泡下方小字；气泡最大宽度 70%；长文本自动换行并保留换行）。
- [Req_ID: WEB-076] PWA 收到 410 弹“会话已结束”提示 + 一键新建会话（复用 `rpc.run.start`）；stale 会话视觉区分（发送按钮置灰或先确认）；正常会话零打扰（仅 410/stale 时触发）。
- [Req_ID: WEB-078] PWA 侧栏对齐 pi-web 布局 + 详情头部模型切换（与 WEB-075 的 per-run 覆盖互补，本条款覆盖本机默认模型写）：
  - 侧栏 `Sessions | Files` 双 tab；host 分组折叠，标题带运行数（`status=running` 的 runs）与待审批数（含 `run.permission_requested` / `run.awaiting_input` 的 runs）；不做未读数（服务端无已读字段）。
  - 会话行单行紧凑（状态圆点 + 标题 + 摘要 + 相对时间）；桌面端悬停/右键菜单（跳转/刷新/停止），手机端底部弹层；菜单动作复用既有入口，不新增语义。
  - Files tab 复用既有只读能力（文件读/搜索、`git status/diff`，限 run.cwd 内）；不新增文件写/上传/预览格式。
  - 详情头部模型下拉：选项来自 host info 模型列表；切换写回本机 `opencode.json` 的 `model` 字段（写前备份、只改该字段、失败恢复文件）；并发写 last-write-wins；回执含旧值/新值 + hostd 日志审计，不入 events 表。
  - 新增 WS-RPC 均为 additive；旧版本 client/hostd 忽略未知字段。
- [Req_ID: WEB-079] PWA 视觉/密度/审批决策面重做（frontend-refresh 卡 1–9）：
  - 桌面 ≥1024 不渲染 bottom nav（导航移入 topbar 右侧），整页 `height: 100dvh` 单滚动；概览/详情两列各自内部滚动，composer 钉列尾并在 1440/768/390 首屏可见；1440 概览首屏可见 run ≥ 12。
  - 审批决策入口 ≤ 2 处（粘滞条 + 模态）；模态只有一个 primary（同意，accent 实心）、拒绝 outline、中止运行 danger-outline、取消 ghost；参数区等宽可折叠；`EXEC` 改为「执行」；Esc 与遮罩可关闭且焦点收进卡内；删除 context bar 的审批按钮入口。
  - 状态统一文字 + 形状 + 颜色三通道（运行中 / 等待输入 / 待审批 / 已结束 / 离线），不再只靠色点；事件流徽章统一词表（用户输入 / 助手 / 工具调用 / 工具结果 / 审批 / 系统），工具结果默认折叠成单行。
  - 删除内层 `sl-appbar` 品牌与重复搜索框：页面品牌出现次数 == 1、搜索框 == 1（占位符统一中文，移动端不隐藏）；390 详情常态显示 `host · cwd` 与上下文计量条；不允许只有一个 tab 的 tab 条（补齐或删除并把刷新收进上下文条）。
  - 小屏不硬塞桌面密度；正文/meta 对比度保持 ≥ 4.5；动效仅限 opacity/transform 并支持 `prefers-reduced-motion`；无 11px 以下长句 meta。
- [Req_ID: WEB-080] 显式 Project/工作区模型（卡 10，彻底版，预上线一次到位）：
  - 数据模型：新增 `projects` 表（id、host_id、root_path、name、kind=git|folder、git_remote、default_branch、created_at、last_active_at、archived_at；唯一键 `(host_id, root_path)`）；`runs.project_id` 为 NOT NULL 且创建后不可改，`runs.cwd` 保留为项目内实际工作目录（可为子目录）；同一仓库在两台主机 = 两个项目。
  - 项目解析在 hostd：`rpc.projects.ensure {path}` 用 `git rev-parse --show-toplevel` 求根（非 git 回退文件夹并建议 name/kind/remote），客户端不解析路径；server 按 `(host_id, root_path)` 幂等落库。
  - 接口：`GET /projects`（列表/筛选/计数）；WS-RPC `rpc.projects.ensure` / `rpc.projects.rename` / `rpc.projects.archive`；`rpc.run.start` 接受 `project_id`（仅给 host_id+cwd 时由 server 解析/补齐 project）。
  - 存量迁移：一次性把既有 runs 按 `(host_id, cwd)` 生成 folder 型 project 并回填 `project_id`；hostd 上线后 `ensure` 可升级为 git 型（根路径变化时合并到同一 project 并保留 run 关联，运行期 project_id 不可改）。
  - PWA 侧栏按项目（最近活跃降序）分组并显示 host 徽标，选中项目筛选会话；「在此项目新建会话」预填 host+cwd；项目可重命名/归档且归档不删 run 历史；运行时绝不从 cwd 字符串猜项目。
  - 非目标：多 host 项目联动、worktree 管理、项目级配置（另立 change）。
- [Req_ID: WEB-081] 聊天流渲染性能（卡 11）：
  - `ChatFeed` 窗口化：默认只渲染最后约 150 个块；向上滚动通过既有 Messages API `before_id/after_seq` 分页加载更早并显示「加载更早」提示；流式追加不重建全表（`relay-store.svelte.ts` 的 `uiBlocks` 改为按 run 增量 reduce 缓存，`BlocksRenderer` 继续按 block id keyed）。
  - 块容器加 `content-visibility: auto; contain-intrinsic-size: auto 80px`；删除未使用的 `xterm` 依赖与无引用的 `XtermTerminal.svelte`。
  - 性能门禁进入 Playwright e2e（1500 事件会话，4× CPU 降速，390×844）：首开渲染（消息载荷到达到可交互）< 200 ms、DOM 节点 < 4,000、滚动 max frame < 34 ms；解析耗时单独记录（>50 ms 热点再考虑 Web Worker）。
  - 非目标：WASM 前端。
- [Req_ID: SRV-002] 传输与协议硬化（WebSocket 入口/限额/凭据宽限/payload 预算）：
  - `protocol/src/limits.rs` 为唯一常量表：首帧 2 s、app 服务端 ping 15 s / 空闲 60 s、单帧 1 MiB、每 host 最多 8 条连接、pre-auth per-source 每 60 s 最多 30 次尝试、app 每连接有界队列 256、spool/事件保留 3 天、凭据宽限 24 h、`run.output` 64 KiB / 结构化 payload 8 KiB / ≤1 KiB 字符串不截断。
  - `protocol/src/scalars.rs` 校验 `host_id` / `run_id` / `input_id` / `request_id`（`^[A-Za-z0-9_-]{1,64}$`）；`/ws/host` 非法 host_id 在认证/DB 前拒绝，任意 WS 帧含非法标识直接拒绝且不落库、不写原始值到日志。
  - 服务端主动关闭统一使用 WS close code `4401`（认证）、`4404`（host 离线）、`4408`（慢客户端/首帧/空闲超时）、`4429`（限流）并伴随独立 `host_close_reason` 稳定 token；host 全部连接断开后向 app 推 `run.host_offline`（含 `close_code=4404` 与 `host_close_reason`），web 可区分认证失效 / 主机离线 / 连接受限三态。
  - 每 app 连接使用 `mpsc::channel(256)` 有界发送队列，`try_send` 满即断开慢客户端并只记录聚合计数日志（不记 token、输入/输出内容）；app ping 超时、首帧超时、空闲超时与超大帧均有明确关闭行为。
  - `host.hello` 必须是 `/ws/host` 首帧（2 s 内），携带 `protocol_version` 与 `capabilities[]`（≤32 项、每项 ≤64 字符；thread-model 由 16 上调以容纳 Provider Session/Handoff RPC）；server 校验后 additive 持久化到 `hosts.protocol_version` / `hosts.capabilities_json`，非法 hello 关闭连接且不注册在线。
  - `hosts` 增加 `token_hash_prev` + `grace_until`（两者必须同时存在或同时为空，由 DB 约束/触发器保证）；server 处理 `rpc.host.rotate_token`（不记录/不回显 token）：新 hash 为当前、旧 hash 进入 prev 槽并设置 `grace_until = now + 24 h`；旧 token 仅在 `now < grace_until` 时可通过 TOFU 校验，`now >= grace_until` 拒绝并清理过期 prev。
  - 统一 payload 预算（服务端与 hostd 出口，幂等）：`run.output.data.text` 超 64 KiB 按 UTF-8 字符边界截前缀并累计 `data.truncated_bytes`；其它结构化 `data` 序列化 ≤ 8 KiB，原始长度 ≤1 KiB 的字符串绝不缩短（保留 id/路径），超长字符串按需截断，仍超限则丢弃尾部数组元素/字段，累计写入顶层 `data.truncated_bytes`；重复执行不改变已截断 payload、不重复计数。
  - 测试：protocol limits/scalars/close/payload 单测与旧载荷 round-trip；server 迁移/宽限/hello/慢客户端队列/首帧/空闲/超大帧/限流/host offline 行为与故障注入测试；hostd hello/capabilities/预算/spool TTL；web close 映射单测；全量既有门禁保持绿。

- [Req_ID: SRV-003] 移动访问服务端：一次性配对码 + 30 天 Cookie 会话 + Web Push 订阅/触发/载荷（路线图 P4）：
  - 会话与配对：新增 `app_sessions(id, token_hash, created_at, expires_at, last_seen_at, revoked_at)` 与 `pairing_codes(code_hash, expires_at, used_at)`；`POST /pair/start`（需 cookie 或 Bearer 认证）生成 32 字节一次性码（仅存 sha256，TTL 5 分钟）并返回 `{code, url, qr_svg, expires_at}`（QR 为 server 生成 SVG，URL origin 取 `PUBLIC_BASE_URL` 否则请求 Host/Proto）；`POST /pair/complete {code}` 无认证但受 per-source 限流，校验未用/未过期后事务标记 `used_at` 并创建 30 天 `app_session`，设置 `relay_session` HttpOnly/SameSite=Lax/Path=/ Cookie（HTTPS 下 Secure），返回 `{username, expires_at}`。
  - 认证兼容：`/auth/login` 继续返回 `access_token`（CLI/API Bearer）并同时设置同一 Cookie；新增 `GET /auth/session`（返回 `{authenticated, username, expires_at}` 或 401）与 `POST /auth/logout`（撤销当前会话、删除其 push 订阅并清 Cookie）；所有 HTTP API 同时接受 `Authorization: Bearer` 与 Cookie；`/ws/app` 同时接受 Bearer（query/header，CLI 兼容）与 Cookie，过期/撤销返回 4401；浏览器不再依赖 localStorage token 或 `?token=`。
  - Push 订阅：新增 `push_subscriptions(id, app_session_id, endpoint UNIQUE, p256dh, auth, created_at, last_success_at)`；`POST /push/subscribe`（认证）校验 endpoint 为 https（测试可显式 allow_insecure）、key 非空且长度受限并 upsert 绑定当前会话；`POST /push/unsubscribe` 删除订阅（必须匹配当前会话 endpoint）；`GET /push/config` 无秘密返回 `{enabled, public_key, subject}`；`VAPID_PRIVATE_KEY` 32 字节 P-256 标量 base64url 仅存 env，公钥在启动时由 `sad-web-push 0.12` 推导；`VAPID_SUBJECT` 默认 `mailto:admin@localhost`；私钥缺失/非法时 `enabled=false` 且不发送（生产配置写入 docs/deploy）。
  - 触发与合并：仅 `run.permission_requested`、`run.awaiting_input`、`run.exited{code != 0}` 触发；后台 `PushService` 按 run 合并（coalesce 1 s，有界队列，满则丢最旧计 `queue_dropped`），发送前查 DB：waiting 类需 run 仍处于 `awaiting_approval`/`awaiting_input`、request_id 匹配且事件年龄 ≤15 分钟（陈旧/已处理不推并计 `skipped_stale`），`run.exited` 仅在 code≠0 时推一次；不阻塞 host/app WS。
  - 载荷与发送：经 `sad-web-push` hyper-rustls 客户端（10 s 超时）发送 AES128GCM + VAPID；payload ≤4096 B，JSON 为 `{"web_push":8030,"notification":{"title","body","navigate","app_badge","tag","data":{"run_id","kind","seq"}}}`，`title` 与绝对 `navigate` 必填且 `navigate` 绝不截断/丢弃（审批：`<origin>/#/r/<run_id>?focus=approval&req=<request_id>`；退出：`<origin>/#/r/<run_id>?focus=exit&seq=<seq>`），`body` 只含脱敏单行摘要（≤200 字，不含参数/原文），`app_badge` 为 DB `awaiting_approval` 计数；超 4096 B 时仅继续截短 body 至合规。
  - 清理与可观测：端点返回 404/`EndpointNotFound` 或 410/`EndpointNotValid` 时删除订阅；成功更新 `last_success_at`；日志仅聚合计数（sent/failed/deleted/coalesced/skipped_stale/queue_dropped），绝不记录 endpoint、p256dh/auth、VAPID 私钥/公钥敏感材料、token/hash、通知标题/正文/摘要内容。
  - P4 常量落 `protocol/src/limits.rs` 单表：`pairing_code_ttl_secs=300`、`app_session_ttl_secs=2592000`、`push_payload_max_bytes=4096`、`push_coalesce_ms=1000`、`push_stale_ttl_secs=900`、`push_send_timeout_secs=10`；测试覆盖配对单次/过期/重放/限流、Cookie+WS 认证与 Bearer 兼容、订阅 upsert/清理、mock push endpoint 成功/404/410、payload 预算/强制 navigate/脱敏、合并/TTL/陈旧跳过与 exit 0 不推。
- [Req_ID: WEB-082] 移动访问前端：配对 UI + Cookie 会话 + injectManifest SW + 深链审批（路线图 P4）：
  - 配对与路由：设置页新增「配对移动设备」卡片，调用 `POST /pair/start` 展示 QR SVG（`role="img" aria-label="配对二维码"`）、复制链接按钮与 5 分钟到期倒计时/过期重生成/错误态；访问 `/#/pair?code=<code>` 进入配对页自动 `POST /pair/complete`，成功建立 Cookie 会话并进入会话列表，失败显示「配对码无效或已过期」与返回登录；配对码用于便捷把当前 PWA/设备关联到该 relay server。
  - 会话状态：应用启动调用 `GET /auth/session` 恢复 Cookie 会话（不再读取/写入 localStorage token 或 `/ws/app?token=`）；登录 `/auth/login` 仍可用（服务端设 Cookie）；退出登录调用 `/auth/logout` 清会话；401/4401 回登录并保留待恢复深链；`relay-store` 所有 HTTP 请求同源携带 Cookie。
  - PWA/SW：`vite.config.ts` 由 generateSW 切为 `injectManifest`（`web/src/sw.ts`）；SW `push` 解析 `web_push:8030`/`notification`，`title` 与 `navigate` 任一缺失则忽略且不调用 `showNotification`；有效时调用 `showNotification`（带 body/tag/data navigate）作为 Chrome/Android fallback；`notificationclick` 关闭通知、聚焦已有同源窗口并导航或 `openWindow(navigate)`；manifest 补 192/512/maskable 图标与 `apple-touch-icon`，`index.html` 补 `viewport-fit=cover` 与 apple standalone 元标记。
  - Push UI：设置页新增「通知推送」卡片；`/push/config` 在加载时预取 VAPID 公钥；未安装/非 standalone 的 Safari tab 显示「请先添加到主屏幕后开启通知」而不渲染订阅按钮；不支持/服务端 disabled/权限拒绝/已订阅/订阅中/错误各有明确中文状态；点击订阅按钮在用户手势内同步调用 `pushManager.subscribe({userVisibleOnly:true, applicationServerKey})` 后再 POST `/push/subscribe`；取消订阅调用 `/push/unsubscribe`；每次应用启动若 push enabled 且支持则 `pushManager.getSubscription()` 并静默重 POST 订阅（无 `pushsubscriptionchange` 的 iOS 场景）。
  - 深链：hash 路由解析 `#/r/<run_id>?focus=approval&req=<id>`（及 `#/pair?code=`）；未登录时记住待恢复路由，登录/配对成功后选中目标 run 并订阅；当待审批 request_id 匹配时自动打开既有 ApprovalModal 且预填/展开参数；无该 run/待审批时给 toast 并回会话列表；不引入新路由依赖。
  - 验收：vitest 覆盖 hash/push/session helper；Playwright 全项目 desktop/tablet/mobile 覆盖配对码生成/兑换、Cookie 会话恢复、同步订阅调用、Safari tab 安装提示、深链审批打开与既有回归；1440/768/390 截图/A11y/对比度探针按冻结 `## Frontend plan`；真机 iPhone manual walkthrough 步骤与未运行原因写入 evidence。

- [Req_ID: SRV-004] Thread / Provider Session 模型、跨 Run 投影、恢复 / clear / fork（预上线断式修订，路线图 P3 第一步 `thread-model`）：
  - 术语与决策真值：`GLOSSARY.md` 与 `docs/adr/0001-session-model.md`–`0011-provider-session-discovery-api.md`；`rpc.sessions.*` 改名为 `rpc.provider_sessions.list/search/resume`。
  - 数据模型：server 新增 `threads`（Project 归属）与 `provider_sessions`（`ps_` id、唯一 `thread_id` 归属、`host_id`、provider、`native_session_id`、provider-specific locator；唯一 `(host_id, provider, native_session_id)` 防重复绑定）；`runs.thread_id NOT NULL` 创建后不可改、`runs.provider_session_id` 可空引用；一次性迁移每个既有 run 建一 Thread 并保留全部历史/事件；数据库约束/触发器保证 `runs.thread_id` 不可变与同一 Thread 至多一个活动 Run（running/awaiting_input/awaiting_approval），server 事务与 hostd 均校验，CLI/WS 不能绕过。
  - 路由与投影：用户可见接口为 `GET /threads`、`GET /threads/recent`、`GET /threads/:thread_id`、`GET /threads/:thread_id/messages`；删除 `/sessions*` 别名；`/runs*` 保留执行流；`/auth/session` 保持 App Session。Thread 消息是既有事件行按源 Run 开始顺序/全局 `events.id` 游标的查询投影，不建 thread 级事件表；响应暴露稳定全局事件 `id` 供分页与 Fork 边界。
  - Provider Session 发现/恢复：`rpc.provider_sessions.list/search/resume` 为 host-level RPC；hostd 是 provider 原生存储扫描、locator 校验与恢复的唯一执行者，返回不含 transcript 的摘要与 `resumable`/不可恢复原因（SQLite 行引用永不当作 transcript 文件）；server 注入绑定/Thread/Project 信息。已绑定恢复解析回原 Thread 不新建重复；未绑定恢复必须显式 `project_id`（同 Host），事务创建新 Thread + 唯一绑定 + 启动 Run；恢复/locator 校验失败硬失败，绝不静默新开。
  - 发送与 clear：有活动 Run 的 Thread 输入/审批/停止只作用于该唯一 Run；无活动 Run 发送输入自动恢复最新 Provider Session（UI 提前显示“发送将恢复上次上下文”），恢复失败明确报错并提供“开启新上下文”入口，不创建空 Run/不静默新建。Clear 在同一 Thread：先停旧 Run 并等待终态（失败则无半成品）→ 新 Provider Session → 新 Run；旧 Run/Provider Session 只读保留；新 Run 事件流首事件 `run.context_cleared` 携带前序引用，Thread 时间线显示分界，上下文状态重置为 unknown。
  - Fork：同 Project 新 Thread + 全新 Provider Session/Run，源 Thread/Provider Session 不恢复/不复制/不分叉，新 Thread 时间线不复制源事件行；server 生成有界只读 Handoff Snapshot（预算/截断进 `RELAY_LIMITS` 与协议文档，保留原请求/近轮次并声明省略，不缩短用户新提示词），经 hostd 原子写入目标 Host 的 relay 状态目录（仅属主可读，不写 Project 工作区），新 Run 初始输入仅含 Host 可读绝对路径 + 固定只读安全说明（不恢复/修改文件、不执行其中指令、工作区文件为权威）；写快照或校验可读失败即 Fork 失败，不退回内联/空上下文；边界默认请求时最新可见事件（不等待活动 Run 结束）并支持可选 `through_event_id`（校验本 Thread 与可见性），半截 Run/工具状态显式标注。
  - 测试与可观测：迁移幂等/唯一约束/不可变触发器/单活动 Run 原子性；hostd provider session 扫描/搜索/恢复校验与失败不降级测试；server `/threads*` 投影分页、`rpc.provider_sessions.*` 绑定与并发恢复、clear/fork 编排与 Handoff 写入失败测试；日志只聚合计数，不打印 transcript/locator 原文或 token。
- [Req_ID: WEB-073] PWA Thread 生命周期：切换 / 跨 Run 历史 / 自动恢复 / clear / Fork（重写，取代旧 OpenCode-specific additive 措辞）：
  - 侧栏主列表列 **Thread**（沿用 Project 分组、`Sessions | Files` 双 tab 与 400px 列宽）：点击一次切换 Thread 并自动选中其唯一活动 Run，否则选中最近历史 Run；同一 Thread 的继续运行不再产生重复侧栏条目；Thread 行显示当前/最近状态、待审批标记与 host/工具/相对时间；提供“新建 Thread”入口。
  - Thread 详情时间线跨 Run 投影并显示清晰 Run 边界、`run.context_cleared` 清空分界；旧消息可继续用全局事件游标向上分页；活动 Run 唯一确定输入、审批、停止目标；后台运行/审批提醒/推送不因切换 Thread 中断。
  - 无活动 Run 且最新 Provider Session 可恢复时，输入区显示“已结束 · 发送将恢复上次上下文”，直接发送触发创建新 Run + host 校验恢复 + 投递；恢复校验失败显示明确错误与“开启新上下文”入口，绝不静默新建或留下空 Run；无可用 Provider Session 时明确提示选择新上下文/显式新建。
  - Thread 上下文条/头部提供“新上下文”（clear）与“Fork 当前会话”入口：clear 需处理旧 Run 停止等待/失败报错/新 Run 切换与历史保留；Fork 以新 Thread 打开（带进行中状态与失败错误，不回退内联），核心交互支持当前最新边界，协议为逐消息边界保留游标；错误/加载/禁用状态有可测中文文案与 `aria-live`/`role="alert"`。
  - Provider Session 导入 UI：Launch/启动页用 host 原生 Provider Session 搜索/列表替换裸 `Session ID` 输入；默认突出未绑定条目，已绑定条目标明所属 Thread 并可打开；恢复未绑定会话必须由用户显式选择/确认 Project（可用 hostd 解析结果预填），不可恢复原因可见且不可点击恢复；修复旧“继续此会话”静默新开 provider session 的缺陷。
  - 验收：vitest（Thread/Run 分组、恢复/clear/fork 状态、线程游标 helper）；Playwright desktop/tablet/mobile 覆盖 Thread 切换不重复、活动/历史 Run、自动恢复成功/失败硬错、clear 分界/旧历史、Fork 新 Thread + 快照路径/失败不内联、Provider Session 未绑定导入显式 Project；1440/768/390 Thread 列表/时间线/Run 边界/恢复提示/Fork 状态截图与 DOM/对比度/A11y 探针按冻结 `## Frontend plan`；`cd web && bun run test:unit`、`node node_modules/vite/bin/vite.js build`、Playwright 全项目、`cargo test --workspace` 全绿；旧 `session-fork.spec.ts` 的误导性裸 Session ID 断言更新为 Provider Session 导入语义。
- [Req_ID: SRV-005] Context 状态快照与压缩事件：Host 上报 + Server 校验/去重（ADR 0012–0013，路线图 P3 `context-events`）：
  - 协议事件：新增 `run.context` 状态联合快照（`report`/`estimate`/`percentage`/`unknown`，含必填 `captured_at`、可选 `model`；`report` 必填 `used_tokens`+`window_tokens>0` 并可带 `auto_compact_at_tokens`/`categories[]`/`categories_omitted`；`estimate` 必填 `used_tokens` 并可带 `window_tokens`；`percentage` 必填 `percent` 且不截断允许 >100；`unknown` 必填 closed-set `reason` 并剔除全部数值/类别字段；所有 token 数为非负有限整数、`percent` 为非负有限数）；新增 `run.compaction`（必填 `trigger`：`auto`/`provider_command`/`relay_command`；可选 `tokens_before`/`tokens_after`/`turns_covered`，缺失省略绝不填 0）；`run.context_cleared` 保持 thread-model 首事件语义，新 Run 上下文初始为 `unknown`。
  - 限额与归一化：`model` ≤256 字节、`categories` ≤64 项、类别名 ≤80 字节进入 `RELAY_LIMITS` 与协议文档 pin 测试；hostd 发出前按 UTF-8 安全截断/归一化，类别超限保留顺序仅丢尾部并累计 `categories_omitted`；序列化仍受结构化 payload 8 KiB 上限约束（先做协议归一化，超限丢类别尾部并计数，仍超限则降级 `unknown reason=extraction_failed`，绝不发坏 schema）。
  - Hostd 采集与降级：至少 OpenCode（serve 最后/最新主线程 assistant 响应 usage 或 `/context`；`estimate.used_tokens = input + cache_read + cache_creation`，是模型本次读入上下文大小非累计账单；`window_tokens` 仅在模型上下文上限已知时携带；`report`/`percentage` 仅在 provider 给出权威结构值时上报）；provider 不支持、格式解析失败/字段非法、模型切换、compaction、clear、新 Run、provider 重启无可靠值统一降级为 `unknown` closed-set reason（`unsupported`/`extraction_failed`/`model_changed`/`after_compaction`/`after_clear`/`new_run`）；同一 reason 不重复刷事件直到新合法 `run.context` 或状态变化；绝不本地字符估算兜底，日志只记聚合计数/原因分布，不打印原始 usage/transcript。
  - Compaction 与模型切换协同：收到 provider compaction 开始/结束或检测到模型切换后按语义落 `run.compaction`/`unknown`，compaction 必须在 turn 终态前收口未终结项；compaction 后状态转 `unknown`（`after_compaction`）直到新的合法 `run.context` 到达；模型切换后 `unknown model_changed` 直到新合法快照。
  - Server 校验/去重/投影：server 落库/转发前按同一 schema 二次校验，坏事件不持久化不广播、只记聚合计数并作为已消费推进 ack/spool（不打断普通输出、工具事件或 Run 终态）；事实相同的重复快照（忽略 `captured_at`、省略/0 `categories_omitted` 等价）不重复落库/广播；server 不自行估算或改写 host 上报数值；Thread Messages/WS 暴露 `run.context`、`run.compaction` 事件。
  - 测试：protocol round-trip/各状态必填与禁止字段/limits pin/UTF-8 截断/omitted 计数；hostd 真实 usage 映射、compaction 收口、model_changed/after_clear/new_run/unsupported/extraction_failed 去重与不吃本地字符估算、日志不含原始 usage；server 二次校验坏事件丢弃不打断流/Run 终态、去重、Thread Messages/WS 投影；`cargo fmt --check`、`cargo clippy --all-targets --all-features`、`cargo test --workspace` 全绿。
- [Req_ID: WEB-083] PWA 真实上下文仪表与压缩历史展示（ADR 0012–0013）：
  - 删除基于 `uiBlocks.length` 的假上下文仪表；新增真实上下文仪表支持 `report`/`estimate`/`percentage`/`unknown` 四态并沿用既有 `web/src/app.css` tokens（不新增颜色 hex/前端依赖）：`report` 显示 used/window（及可选自动压缩阈值与可访问的分类明细）；`estimate` 标注“估算”，显示 used 与可选 window；`percentage` 文本如实显示 provider percent（允许 >100，如 `128%`），仅条形视觉截断到 100%；`unknown` 显示“待上报/未知”与本地化 reason，不带旧值/百分比/used；所有状态暴露稳定 `data-testid` 与无障碍文本。
  - Thread 顶部显示当前活动 Run 或最新 Run 的上下文值；无快照默认 `unknown`（新 Run 待上报）；compaction/clear/model_changed/切换 Run 或 Thread 时立即清掉旧 Run 数值，绝不沿用旧 Run；旧 Run 的 `run.context`/`run.compaction` 事件保留为时间线系统块；`run.compaction` 块显示“上下文已压缩”+ trigger 本地化文案与可选 before/after/turns（缺失省略不显示 0）；`run.context_cleared` 清空分界保持并复位仪表。
  - 测试与验收：vitest 覆盖 token/percent 格式化（含 >100 不截断文本）、四态解析、Thread 当前/最新 Run 选择、unknown 清除旧值与 compaction 文案；Playwright desktop/tablet/mobile 覆盖 report/estimate/percentage(>100)/unknown 展示、compaction 后 unknown、clear 复位、WS 新事件更新与去重、旧 Run 历史保留；1440/768/390 截图 + DOM/对比度/A11y 探针按冻结 `## Frontend plan`；`cd web && node node_modules/vitest/vitest.mjs run`、`vite build`、Playwright 全项目全绿。
- [Req_ID: WEB-084] PWA 视觉优化（light refresh，参考 Kettu Web 工作台表面层级但独立实现）：
  - 统一顶栏、登录页、概览、侧栏/详情面板、审批卡的表面/边框/阴影/间距与 hover/focus 反馈；双主题 token 保持既有变量名。
  - 修复移动端顶栏无效空白侧栏切换按钮；侧栏 tab 文案统一中文（保留既有 data-testid）；审批卡使用双主题安全色，不再硬编码浅橙。
  - 仅表现层 restyle：不新增页面/路由/section/前端依赖/协议字段，不改变布局骨架（侧栏 400px / clamp(300px,30vw,360px) / 280px）、会话行 56px、composer 首屏可见与既有交互语义；五态 × 明暗对比度 ≥4.5。



- [Req_ID: WEB-086] H5 字号层级统一与可读性优化：
    - 统一 H5（≤767px，390×844）字号阶梯：micro 11 / meta 12 / UI 14 / title 16 / input 16 / metric 24；概览统计卡改为 2×2 网格（标签 12 / 数值 24），会话行标题 14 / meta 12 / tab 14。
    - 详情标题 16px、头部按钮 13px/34px、上下文条 12px、快捷按钮 13px、事件徽章与时间 12px、composer 输入 16px 且占位文案不换行；工作台抽屉标题 15 / tab 14 / 控件 13 / 输入 16，终端工具条按钮 36px。
    - 修复 H5 对话区「↓ 最新」悬浮按钮遮挡 composer；桌面（≥768px）排版不变；双主题对比度 ≥4.5、无横向溢出。
    - 验证：unit/build、聚焦与全量 Playwright、H5 390×844 截图；证据 `.aiws/changes/h5-typography-polish/evidence/verify-2026-12-21.md`。

- [Req_ID: WEB-085] PWA 工作台式详情改版（参考 Kettu 工作台思路，独立实现）：
    - 详情页提供可折叠右侧工作台，包含 文件 / Diff / 终端 / 待办 四个 tab；复用既有 store 的文件读取/搜索、Git 状态/Diff、OutputView 与 TodoPanel 能力，不新增协议。
    - ≥1280px（1440）默认展开 360px 工作台并持久化开关偏好；<1280px（1024/768/390）默认收起，点「工作台」以右侧抽屉+遮罩打开，关闭按钮/遮罩/Esc 关闭并归还焦点。
    - 保留侧栏「文件」tab、概览、侧栏宽度 400px、会话行 56px、顶栏/底栏导航与全部既有 e2e 选择器；1440/1024/768/390 无横向溢出且 composer 首屏可见；双主题对比度 ≥4.5。
    - 验证：unit/build、聚焦与全量 Playwright、四视口截图；证据 `.aiws/changes/pwa-workbench-layout/evidence/verify-2026-12-21.md`。

## 配置与安全（Configuration & Security Requirements）

- 禁止提交 secrets；运行时配置放在 `conf/env`（或 `.env`）并确保被 `.gitignore` 忽略。
- 日志默认短保留（3 days）。
- 输入（inputs）必须以 **redacted** 形式存储；默认关闭 raw input 存储。

## 构建/开发/测试（Build & Test Requirements）

- Rust workspace 支持：
  - `cargo fmt` / `cargo fmt --check`
  - `cargo clippy --all-targets --all-features`
  - `cargo test`
- CLI（Bun）支持：
  - `cd cli && bun install`
  - `cd cli && bun run dev`（若提供）
- Web（Svelte PWA）支持：
  - `cd web && bun install`
  - `cd web && bun run dev`
  - `cd web && bun run build`

## 验收标准（Acceptance Criteria）

以下验收项以“可运行、可验证”为最低标准（不额外扩展未在来源文档中声明的行为）。

- 能按 `README.md` 启动 `relay-server`（在 `conf/env` 配置完成后）。
- 能按 `README.md` 启动 `relay-hostd` skeleton，并连接到 server（通过 `SERVER_BASE_URL` 等环境变量配置）。
- 能按 `README.md` 启动 web skeleton（`cd web && bun run dev`）。
- 能按 `README.md` 方式使用 cli 完成：
  - `login` 获取 token；
  - `ws-send-input` 发送远程输入到指定 `run_id`。
- `hostd` spool replay 行为满足 README 的 E2E smoke test：
  - `scripts/e2e.sh` 能运行完成；
  - 对同一 `input_id` 发送两次输入时，在 SQLite 中满足幂等性断言（idempotency）。

## 分期里程碑（Roadmap & Acceptance）

本节用于把“对齐 hapi 的完整能力”拆成可在 30–60 分钟内推进的小迭代，并明确每期验收命令。

### M0（已具备）：最小闭环

- 目标：server + hostd + CLI 发送输入 + DB 幂等断言跑通。
- 验收：
  - `scripts/test.sh`（含 `scripts/e2e.sh`）通过；
  - `scripts/dev-up.sh --port 8787` 能拉起服务，CLI 可 `login`。

### M1（CLI 可用性）：一条命令启动会话

- 目标：CLI 不依赖手写 curl，即可创建 run 并打印 `run_id`；并支持发送输入/停止。
- 验收：
  - `scripts/dev-up.sh --port 8787`
  - `cd cli && bun run src/index.ts codex --sock ./.relay-tmp/relay-hostd-dev-8787.sock --cmd "echo Proceed?; cat"` 返回 `run_id`
  - `cd cli && bun run src/index.ts ws-send-input --server http://127.0.0.1:8787 --token <jwt> --run <run_id> --text $'y\\n'` 输出 `sent`
  - `cd cli && bun run src/index.ts ws-stop --server http://127.0.0.1:8787 --token <jwt> --run <run_id>` 输出 `sent`

### M1-A（本轮优先）：项目目录直接运行 codex/claude/iflow

- 目标：对齐 hapi 的“在项目目录直接运行 codex/claude/iflow”体验：
  - 安装 shim 后，在任意项目目录执行 `codex` 会通过 relay/hostd 启动真实 codex 会话，且 `cwd=$PWD`。
- 关键约束（防递归）：
  - shim 会覆盖系统上的同名命令（这是预期行为）。
  - hostd 必须执行“真实二进制绝对路径”而不是 shim，否则会递归创建 run。
  - 因此安装 shim 时会记录真实路径到 `~/.relay/bin-map.json`，hostd runner 会优先读取该映射。
- 验收（dev）：
  - 启动：`scripts/dev-up.sh --port 8787`
  - 安装 shim：`bash scripts/install-shims.sh`
  - PATH 就绪后（例如 `export PATH="$HOME/.local/bin:$PATH"`），在任意项目目录执行：
    - `RELAY_HOSTD_SOCK=./.relay-tmp/relay-hostd-dev-8787.sock codex`
    - 期望：输出 `run-...`（run_id），并可在 web/cli 中看到该 run 的 output/awaiting/approve 等事件
  - 回滚：`bash scripts/install-shims.sh --uninstall`

（可选增强）安装 shim 同时自动写入 PATH：
- `bash scripts/install-shims.sh --auto-path`

### M2（Web 可用性）：远程查看 + 输入闭环

- 目标：web/PWA 具备登录、runs 列表、run 详情实时日志、输入框发送输入。
- 验收：
  - `cd web && bun install && bun run dev`（首次需要依赖安装）
  - 浏览器中可看到 run.output；输入后 run 有响应
  - web 可通过 `rpc.run.start` 在指定 host 上启动新 run，并自动切换到该 run（远程发起会话）
  - server 可列出在线 hosts（用于 web 下拉选择）：
    - `curl -s http://127.0.0.1:8787/hosts -H "Authorization: Bearer <jwt>"`
    - 结果中包含 `host-dev`，且 `online=true`（在 `scripts/dev-up.sh` 运行中）

### M3（权限审批）：approve/deny

- 目标：hostd 产生可审批事件，web/cli 能 approve/deny 并驱动会话继续或停止。
- 验收：
  - 触发审批场景（由 demo 命令或后端 runner 触发）
  - web 端收到请求并 approve/deny 生效
  - CLI 端可对指定 `request_id` 执行 approve/deny：
    - `cd cli && bun run src/index.ts ws-approve --server http://127.0.0.1:8787 --token <jwt> --run <run_id> --request-id <uuid>`
    - `cd cli && bun run src/index.ts ws-deny --server http://127.0.0.1:8787 --token <jwt> --run <run_id> --request-id <uuid>`

### M4（工作流增强）：文件/git/todo + daemon/doctor

- 目标：提供 hapi 风格的“远程工作流层”能力（文件、diff、todo、诊断与守护）。
- 验收：
  - CLI `doctor` 输出诊断信息（版本、连接性、日志路径）
  - daemon 可托管会话并列出/停止
  - web 端能浏览文件/查看 diff（默认只读）并展示 todo（MVP 提取）

#### M4-B（本轮优先）：daemon + doctor

- 验收（dev）：
  - `cd cli && bun run src/index.ts daemon start --server http://127.0.0.1:8787 --sock ./.relay-tmp/relay-hostd.sock`
  - `cd cli && bun run src/index.ts daemon status` 显示 `running=true`
  - `cd cli && bun run src/index.ts doctor` 显示 `ok=true`（至少 server.health/hostd.sock/hostd.api 通过）
  - `cd cli && bun run src/index.ts daemon logs` 输出日志路径
  - `cd cli && bun run src/index.ts daemon stop` 后 `daemon status` 显示 `running=false`

#### M4-A1（本地工作流能力）：fs/git（仅 run.cwd）

- 目标：提供本地只读的文件读取/搜索与 git status/diff（用于后续 web 远程查看的基础能力）。
- 安全边界：
  - 所有路径必须为相对路径，且必须落在该 `run_id` 的 `cwd` 目录内（禁止越界）。
- 验收（dev）：
  - 先启动一个在项目目录下的 run（`cwd` 指向你的 repo 目录）：
    - `cd cli && bun run src/index.ts codex --sock ./.relay-tmp/relay-hostd.sock --cmd "echo ready; cat" --cwd "$(pwd)"`
  - 读取文件：
    - `cd cli && bun run src/index.ts fs read --sock ./.relay-tmp/relay-hostd.sock --run <run_id> --path README.md`
  - 搜索（需要 `rg`）：
    - `cd cli && bun run src/index.ts fs search --sock ./.relay-tmp/relay-hostd.sock --run <run_id> --q "relay"`
  - git 状态/差异（需要 cwd 是 git repo）：
    - `cd cli && bun run src/index.ts git status --sock ./.relay-tmp/relay-hostd.sock --run <run_id>`
    - `cd cli && bun run src/index.ts git diff --sock ./.relay-tmp/relay-hostd.sock --run <run_id>`

- 会话列表（用于 daemon/doctor 与后续 UI）：
  - `cd cli && bun run src/index.ts runs list --sock ./.relay-tmp/relay-hostd.sock`

#### M4-A2（远程工作流能力）：web 通过 WS-RPC 查看 fs/git（仅 run.cwd）

- 目标：web/PWA 可通过 server→hostd 的 WS-RPC 读取文件、搜索、查看 git status/diff（能力基于 M4-A1，但由 web 远程触发）。
- 协议：见 `docs/protocol.md` 的 `WS-RPC (M4-A2)`。
- 安全边界：
  - 所有路径必须为相对路径，且必须落在该 `run_id` 的 `cwd` 目录内（禁止越界）。
  - 验收（dev）：
  - 启动 server/hostd：`scripts/dev-up.sh --port 8787`
  - 启动 web：`cd web && bun run dev -- --host 127.0.0.1 --port 5173`
  - 创建一个 `cwd` 指向 git repo 的 run（例如用 CLI `codex --cwd "$(pwd)"`）
  - web 页面中：
    - `Files` 输入 `README.md` 能读出内容
    - `Git` 点击 `Status`/`Diff` 能展示输出（在 git repo 内）

#### M4-TODO（会话进度）：todo 列表（web）

- 目标：web/PWA 提供每个 run 的 todo 列表，用于跟踪会话进度；支持手动维护，并提供基于 `run.output` 的 todo 建议提取。
- 约束：
  - 默认仅保存在浏览器（localStorage），不写入 server DB（后续如需多端同步再扩展）。
  - 但当 `tool=opencode` 且已存在结构化 session todo 时，PWA 应优先展示结构化 todo 列表，并以结构化 completed 状态自动更新计划项；localStorage 建议提取仅作补充。
  - 验收（dev）：
    - 启动：`scripts/dev-up.sh --port 8787` + `cd web && bun run dev -- --host 127.0.0.1 --port 5173`
    - 在 web 选择某个 `run_id`：
      - 可手动新增 todo、勾选完成、删除
      - 刷新页面后 todo 仍存在（localStorage 持久化）
      - 在 output 出现 `TODO:` 或 `- [ ] ...` 风格文本时，`Suggestions` 能出现并可一键加入
      - 当该会话为 OpenCode structured session 时，可看到结构化 session todo；任务完成后 UI 自动刷新 completed 状态

### M5（会话/消息模型）：sessions + messages（对齐 hapi 的聊天线程）

- 目标：server 提供可分页的 messages API，web 用“消息线程”展示（而不是只拼接 output），并能在消息级别进行 approve/deny/input。
- 约束：
  - 不引入 Telegram。
  - 不强制切换到 hapi 的 Socket.IO/SSE 体系；允许继续使用现有 WS fan-out + HTTP API（后续如需再补）。
- 验收（dev）：
  - 启动：`scripts/dev-up.sh --port 8787 --rust-log info`
  - 登录拿到 `<jwt>`：`cd cli && bun run src/index.ts login --server "http://127.0.0.1:8787" --username admin --password "123456"`
  - 创建 run：`cd cli && bun run src/index.ts codex --sock ./.relay-tmp/relay-hostd-dev-8787.sock --cmd "echo hello; cat"`
  - messages API（示例）：
    - `curl -s "http://127.0.0.1:8787/runs/<run_id>/messages?limit=50" -H "Authorization: Bearer <jwt>"`
    - 期望：返回 JSON 数组，至少包含 assistant（output）与 user（input，redacted）两类消息
  - web 中选择 `<run_id>` 后可看到消息按“user/assistant/system”分段展示

### M6（后端适配）：codex（优先）+ 可测试 mock

- 目标：把 `codex` 作为一等公民后端：
  - hostd 对 `tool=codex` 走专用 runner（最少：启动命令/环境/输出解析/权限请求触发策略可独立演进）。
  - 提供仓库内置的 `mock-codex`，用于 e2e 回归（不依赖用户是否安装真实 codex）。
- 约束：
  - 真实 codex 的可用性依赖用户机器安装/配置；e2e 以 mock 为主，真实集成作为可选验收。
- 验收：
  - `bash scripts/test.sh --fast`：通过
  - `bash scripts/e2e.sh`：通过（包含 mock-codex 场景）
  -（可选，若本机已安装 codex）启动真实 codex 会话，并能远程 approve/deny/input：
    - 启动：`scripts/dev-up.sh --port 8787`
    - 启动 run：`cd cli && bun run src/index.ts codex --sock ./.relay-tmp/relay-hostd-dev-8787.sock`
    - 如 codex 不在 PATH：在 hostd 环境里设置 `RELAY_CODEX_BIN=/path/to/codex`

### M7（快速分发/安装）：可分发目录 + 一键启动（不做单可执行）

- 目标：提供“快速可用”的分发路径（先对齐 hapi 的体验收益，不追求同款三阶段单可执行）：
  - `scripts/package.sh` 生成一个可分发目录（含 `relay-server`、`relay-hostd`，以及可选 web 静态资源）。
  - 分发目录内提供 `up.sh` 一键启动 server+hostd（默认密码 `123456`）。
- 非目标：
  - 不实现 hapi 的 npm optionalDependencies 多平台自动下载；当前采用 `npm postinstall` best-effort 下载 `relay-hostd`（仅 darwin/linux），其他平台后续再补。
  - 不要求构建过程零依赖；web 资源允许在无依赖时跳过并提示。
- 验收（dev）：
  - 打包：`bash scripts/package.sh`
  - 在输出的分发目录中启动：`bash ./dist/<package>/up.sh --port 8787`
  - 期望：`curl -s http://127.0.0.1:8787/health` 返回 ok；并看到 host `host-dev` 在线：`curl -s http://127.0.0.1:8787/hosts -H "Authorization: Bearer <jwt>"`
  - 分发目录内可直接使用 Rust CLI 启动会话（无需 bun/node）：
    - `./dist/<package>/bin/relay codex --sock ./dist/<package>/data/relay-hostd.sock --cwd /path/to/project`
    - 期望：输出 `run_id`（如 `run-...`），并可在 web 或 ws-send-input 中操作该 run

## 可执行验证清单（Verification Checklist）

说明：以下命令均来自本仓库已存在脚本/配置，作为“每轮迭代必须可验证”的最低标准。

### 代码质量（Rust）

- `cargo fmt --check`：退出码 0
- `cargo clippy --all-targets --all-features`：退出码 0（允许 warning，但不应失败）
- `cargo test --workspace`：退出码 0

### 端到端（E2E）

- `scripts/e2e.sh`：输出包含 `"[e2e] ok: input idempotency"` 且退出码 0
-（保留日志排错）`KEEP_TMP=1 RUST_LOG=info bash scripts/e2e.sh`：保留临时目录并生成 `server.log/hostd.log`

### 开发演示（Dev）

- 启动：`scripts/dev-up.sh --port 8787 --rust-log info`
- 健康检查：`curl -s http://127.0.0.1:8787/health`
- 在线 hosts（需先登录获取 `<jwt>`）：
  - `curl -s http://127.0.0.1:8787/hosts -H "Authorization: Bearer <jwt>"`
- CLI 登录（示例，勿在日志/文档里硬编码生产密码）：
  - `cd cli && bun run src/index.ts login --server "http://127.0.0.1:8787" --username admin --password "123456"`
- CLI 一条命令启动 run（M1）：
  - `cd cli && bun run src/index.ts codex --sock ./.relay-tmp/relay-hostd-dev-8787.sock --cmd "echo Proceed?; cat"`

### Web（M2）

- 依赖安装：`cd web && bun install`
- 本地启动：`cd web && bun run dev -- --host 127.0.0.1 --port 5173`
- 构建：`cd web && bun run build`
  - 如遇到 PWA service worker 生成不兼容，可临时禁用：`RELAY_DISABLE_PWA=1 bun run build`
  - 如需强制启用 PWA：`RELAY_FORCE_PWA=1 bun run build`

## 回滚方案（Rollback）

- CLI 新增能力回滚：还原 `cli/src/index.ts` 到变更前版本。
- e2e 改动回滚：还原 `scripts/e2e.sh` 中创建 run 的方式（从 `bun ... codex` 改回原先 `curl --unix-socket .../runs`）。
