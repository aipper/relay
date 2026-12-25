# Requirements Changelog

## 2026-12-25
- WEB-087：PWA 视觉重构「纸面编辑器」：保留 Svelte 5 + Vite，重写明暗 tokens/字体/基础控件；自托管 Geist + Geist Mono；概览改共享纸面画布与发丝线分栏，侧栏收窄为 320/288/280；详情/聊天/工作台/审批/登录/设置与 390 H5 精细重做；工作台改下划线标签，无后端/协议/store 行为变更。


## 2026-12-21
- WEB-074：OpenCode 结构化 session todo 优先展示与自动刷新（WEB-074）：hostd 采集 legacy `/session/:id/todo` 与 SSE `todo.updated`，发 additive `run.todo` 并在 catch-up 补偿拉取；server 持久化 `runs.session_todos` 并 additive 暴露 `RunRow.session_todos`（`null` 缺失 / `[]` 结构化空）；PWA 待办面板显示“OpenCode 计划”（状态/完成进度只读同步），结构化 todo 缺失时才回落 `run.output` 的 `TODO:` / `- [ ]` 文本建议，`localStorage` 手写待办仅作本地补充；`WorkbenchPanel` 待办计数在结构化模式统计 pending+in_progress。
- WEB-060：输出页自动滚动暂停后 10s 无操作自动恢复（含暂停按钮与手动滚动重置计时，不弹 toast）；补齐 store 输出文本/搜索高亮派生与 OutputView 自动滚底、已暂停右上角状态。
## 2026-12-21
- SRV-006：Pi RPC runtime 集成：hostd 以 `pi --mode rpc` 子进程运行 `tool:"pi"`，映射 `run.output`、`tool.call`/`tool.result`（`actor:"pi"`）、`run.context` estimate（`input + cacheRead + cacheWrite`，排除 output，跳过 0/aborted）、`run.compaction` 与 `run.exited`；支持 `provider_session`（`provider:"pi"`, `transcript_file` 位于 `<relay_state_dir>/pi-sessions`）扫描/恢复与上下文 catch-up、`pi --list-models` + settings 默认模型、`rpc.host.set_default_model` 可选 `tool:"pi"`；CLI 增加 `relay pi` 与 `--tool pi`，PWA 支持 Pi 启动/模型/导入与 run.output 渲染；保持 opencode/协议兼容。

## 2026-12-20
- SRV-005：Context 状态快照与压缩事件（ADR 0012–0013，路线图 P3 `context-events`）：新增 `run.context` 四态联合快照（`report`/`estimate`/`percentage`/`unknown`，`captured_at`、可选 `model`/`auto_compact_at_tokens`/`categories[]`、`unknown` closed-set reason 去重）与 `run.compaction`（trigger、可选 before/after/turns 缺失省略）；限额入 `RELAY_LIMITS`（model 256B、categories 64 项/名称 80B、结构化 8 KiB）；hostd 从 OpenCode usage/context 采集并按 UTF-8 安全归一化/降级，server 二次校验/去重/坏事件不落库不广播不打断输出/Run 终态；`run.context_cleared` 后新 Run 初始 `unknown`。
- WEB-083：PWA 删除 `uiBlocks.length` 假仪表，新增真实四态上下文仪表（report/estimate/percentage/unknown、percentage 文本不截断仅条形视觉截断、unknown 不沿用旧 Run 值）与 compaction 历史块；Thread 顶部显示活动或最新 Run 上下文值，旧值随历史保留。

## 2026-12-18
- SRV-004：Thread / Provider Session 模型（ADR 0001–0011）：`threads`/`provider_sessions` 表与唯一绑定、`runs.thread_id` 不可改与单活动 Run、`/threads*` 取代 `/sessions*`、Thread 跨 Run 消息投影（全局 `events.id` 游标）、`rpc.provider_sessions.list/search/resume`、自动恢复/clear/`run.context_cleared` 边界、Fork + Host 状态目录 Handoff Snapshot 路径。
- WEB-073：PWA Thread 生命周期重写：侧栏一 Thread 一行与跨 Run 时间线/Run 边界、无活动 Run 自动恢复提示与失败“开启新上下文”、clear/Fork 入口与状态、Provider Session 导入 UI（显式 Project，替换裸 Session ID 输入）。

## 2026-12-17
- SRV-002：传输与协议硬化：limits 单表（首帧 2s、ping 15s/空闲 60s、1 MiB 帧、每 host 8 连接、pre-auth per-source 限速、有界队列 256、spool TTL 3 天）、scalars 标识校验、close codes 4401/4404/4408/4429 + `host_close_reason`、`run.host_offline` 与 web 三态、host hello 版本/能力落库、`rpc.host.rotate_token` 凭据双槽宽限、run.output 64 KiB / 结构化 8 KiB 幂等预算与 `truncated_bytes`。
- SRV-003：移动访问服务端：一次性配对码（5 min/单次/hash）+ 30 天 HttpOnly `relay_session` Cookie 会话（浏览器 HTTP/WS Cookie 认证，CLI Bearer 兼容）、配对二维码、`app_sessions`/`pairing_codes`/`push_subscriptions` 表、VAPID env + `/push/config` + subscribe/unsubscribe、per-run 合并/15 min stale TTL/状态复检/404·410 清理、Declarative Web Push payload ≤4096 B 与聚合日志。
- WEB-082：移动访问前端：设置页配对卡片（QR/链接/倒计时）、`/#/pair` 自动兑换、Cookie 会话启动恢复（去 localStorage token/URL token）、VitePWA injectManifest 手写 SW（必带 navigate / notificationclick 聚焦导航）、manifest/icons、手势内同步 `pushManager.subscribe` 与启动 `getSubscription()` 补订阅、Safari tab 安装提示、深链 `/#/r/<run_id>?focus=approval&req=<id>` 预填审批。

## 2026-12-16
- WEB-079：PWA 视觉/密度/审批决策面重做（frontend-refresh 卡 1–9）：单滚动定高两列、composer 首屏可见、首屏 run ≥ 12、审批入口 ≤ 2 且 primary 唯一/Esc 可关、状态三通道、事件徽章词表、单品牌单搜索框、移动端 host·cwd·上下文常驻、去掉单 tab tab 条。
- WEB-080：显式 Project/工作区模型（卡 10）：`projects` 表 + `(host_id, root_path)` 唯一、`runs.project_id NOT NULL` 不可改、hostd `git rev-parse --show-toplevel`（非 git 回退 folder）解析与 server 幂等落库、`GET /projects` + `rpc.projects.ensure/rename/archive`、`rpc.run.start` project_id、存量迁移回填；侧栏按项目分组且不由 cwd 猜项目。
- WEB-081：聊天流渲染性能（卡 11）：ChatFeed 窗口化 ~150 块 + Messages API 分页、按 run 增量 uiBlocks、content-visibility、删除 xterm；e2e 性能门禁（1500 事件/4× CPU/390×844：首开渲染 < 200 ms、DOM < 4,000、滚动 max frame < 34 ms）。

## 2026-10-15
- WEB-078：PWA 侧栏对齐 pi-web 布局（Sessions|Files 双 tab、host 分组折叠带运行/待审批计数、紧凑行、菜单/底部弹层；不做未读）+ 详情头部模型切换（写回本机 `opencode.json` 的 `model`，备份+最小写+失败恢复；并发 last-write-wins；回执审计不入 events；新增 WS-RPC 均为 additive）。

## 2026-09-21
- SRV-001：host 心跳超 `RELAY_HOST_OFFLINE_STALE_SECS`（默认 60s）其 running runs 标 stale；`POST /runs/:id/input` 对未知 run 回 410 `{"reason":"unknown_run"}`、stale run 回 410 `{"reason":"stale_run"}`、正常 run 204 不变。
- HST-024：hostd 保活交付（`scripts/hostd-keepalive.sh` + `scripts/relay-hostd.service` + `docs/deploy.md`）；server 对超阈值离线 host 写 WARN 告警。
- WEB-076：PWA 收到 410 弹“会话已结束”提示 + 一键新建会话（复用 `rpc.run.start`）；stale 会话视觉区分；正常会话零打扰。

## 2026-09-20
- HST-023：hostd 自行托管 `opencode serve` 常驻进程（懒启动、`/global/health` 探活、崩溃重拉）作为默认结构化路径；SSE 事件映射到现有 `run.output`/`tool.call`/`tool.result`/`run.permission_requested` 包络；移除一次性 `opencode run` 短进程路径；PTY 仅保留为 `RELAY_OPENCODE_MODE=tui` 回退；server/web 无变更。

## 2026-03-18
- Clarify messages API supports `include_output=false` so event/card views can suppress bulk `run.output` history.
- Clarify TUI sessions must not stream bulk `run.output` into the event view by default; output subscription belongs to terminal/output mode unless explicitly needed.
- Clarify `opencode` structured mode must isolate user global config, disable share, strip plugins, and avoid inherited stdin to prevent share-link/hang regressions.
- Add `opencode` per-run model override requirement and host info model discovery requirement for web/cli start flows.
- Add start-form requirements for host-aware tool dropdown, optional `opencode` model selection, remembered cwd, and clearer cwd validation errors.

## 2026-02-08
- Add mobile-first structured session cards requirement: on <=640 screens, opening/restoring/switching sessions defaults to Events (card stream), not Terminal.
- Clarify mobile Terminal is secondary entry only and requires explicit user action.
- Clarify mobile card stream prioritizes structured cards (`run.permission_requested` / `run.awaiting_input` / `tool.call` / `tool.result`) over raw terminal output by default.
- Add hapi-aligned actionable card requirements: ToolCard / PermissionCard footer / AskUserQuestion-style footer, plus session-level allowlist semantics (`decision=approve_for_session`, `allow_tools`, `answers`) with server-side persistence for replay.
- Rebuild `requirements/requirements-issues.csv` execution contract to cover existing web MVP interaction requirements (contract strategy B).

## 2026-01-17
- Add PWA interaction MVP requirements for session list, approval modal, and input modal behavior.
- Add execution contract `requirements/requirements-issues.csv` for the new web interaction items.
- Add PWA session list grouping, status display, pagination, and WS fallback polling requirements.
- Add session detail tabbed output view and auto-scroll behavior.
- Add responsive breakpoints and output buffer sizing rules.
- Add output jump-to-latest control.
- Add output auto-scroll pause/resume control.
- Add approval request card in message stream.
- Add full-args expand area in approval modal.
- Add risk hint in approval modal.
- Add static tool-name mapping for risk type.
- Add quick action buttons in input modal.
- Clarify input modal does not persist history.
- Add stop session control in session detail.
- Add confirmation for stop session.
- Add host_id and cwd metadata in session detail.
- Add run_id and status metadata in session detail.
- Clarify session detail does not show start/end timestamps.
- Add session list search/filter requirement.
- Scope session search/filter to title/summary only.
- Allow session search fallback to run_id when no title/summary.
- Clarify no unread indicators in session list.
- Clarify no copy shortcuts for run_id/cwd in session detail.
- Add manual refresh controls for messages/output.
- Add offline banner in session detail when WS disconnected.
- Add reconnect/refresh control in offline banner.
- Add error summary in session detail.
- Specify error summary uses exit_code + last stderr snippet.
- Add stderr truncation length (200 chars) for error summary.
- Add last activity time in session detail.
- Set last activity display to relative time.
- Add permission mode metadata in session detail.
- Clarify permission mode is read-only in session detail.
- Add tool/model metadata in session detail.
- Add tool/model icon badge in session detail.
- Specify tool/model icon as simple SVG.
- Add brand color usage for tool/model icons.
- Add tool/model icon in list when awaiting approval.
- Clarify tool/model icons are non-interactive.
- Add optional session title display when provided by server.
- Add optional session summary display when provided by server.
- Add summary truncation length (60 chars).
- Hide summary when awaiting approval.
- Clarify no separate awaiting-input prompt in session list.
- Clarify session list does not display run_id.
- Add last activity display in session list.
- Specify last activity placement under summary.
- Add collapse/expand for machine groups.
- Persist machine group collapse state.
- Clarify no bulk collapse/expand controls.
- Add selected session highlight in list.
- Specify highlight style (background + left accent).
- Add warning colors for awaiting approval.
- Add red color for error state.
- Add green color for running state.
- Add gray color for exited state.
- Add orange color for awaiting input state.
- Align detail status colors with list.
- Add host online status in session detail metadata.
- Specify host online display as dot+text.
- Clarify host name not shown in session detail.
- Add host_id fallback for machine name in group header.
- Clarify no tooltip on machine online dot.
- Clarify no tooltip on status labels.
- Add back-to-list control for mobile detail view.
- Add output fullscreen control.
- Specify output fullscreen as in-page overlay.
- Add exit control for output fullscreen.
- Clarify no ESC/gesture close for fullscreen overlay.
- Keep top status and tabs visible in fullscreen overlay.
- Add loading indicator for session pagination.
- Clarify session list empty state shows no copy.
- Clarify session detail empty message state shows no copy.
- Clarify output empty state shows no copy.
- Add visual distinction for message roles.
- Specify message alignment per role.
- Make system messages smaller and muted.
- Add bubble backgrounds for user/assistant messages.
- Set user bubble to brand color and assistant to neutral gray.
- Add timestamps to message bubbles.
- Set timestamps to absolute time format.
- Place timestamps below message bubbles.
- Add system message timestamps.
- Make system messages text-only (no bubbles) with muted style.
- Set message bubble max-width to 70%.
- Add wrap and preserve newlines for message bubbles.
- Add copy-all control in output view.
- Add toast on copy success in output view.
- Clarify output view has no download-as-file.
- Add in-page output search (no backend).
- Add highlight for output search matches.
- Add prev/next navigation for output search.
- Make output search case-insensitive with no toggle.
- Clarify output search does not support regex.
- Add hit count display for output search.
- Place output search field at top.
- Add clear button for output search.
- Clarify output search has no Enter-to-next.
- Clarify output search has no placeholder text.
- Set output search highlight color to orange.
- Add darker emphasis for current match.
- Clarify clearing search does not auto-scroll to top.
- Clarify output search is manual trigger (no live matching).
- Allow manual trigger via button or Enter.
- Keep Enter from jumping to next match (Enter only triggers search).
- Add keyboard shortcuts for output search prev/next.
- Set output search shortcuts to Up/Down arrow keys.
- Override arrow behavior in search field to navigate matches.
- Auto-focus output search field on entry.
- Apply output search auto-focus on mobile as well.
- Keep auto-scroll enabled when search auto-focuses.
- Auto-resume output auto-scroll after 10s idle.
- Measure auto-resume from last manual scroll.
- Apply auto-resume even when paused via button.
- Clarify no toast on auto-resume.
- Set output auto-scroll default to on.
- Make jump-to-latest resume auto-scroll.
- Add paused status label for output auto-scroll.
- Place paused label at top-right of output area.
- Make paused label clickable to resume auto-scroll.
- Show run.tool + op_tool in pending approval UI.

## 2026-12-21
- Add WEB-084: PWA visual polish light refresh (unified topbar/login/overview/sidebar/detail/approval surfaces and feedback without layout or protocol changes).
- Add WEB-085: PWA workbench detail redesign (collapsible right workbench with Files/Diff/Terminal/Todos tabs; desktop default open, narrow drawer).
- Add WEB-086: H5 typography scale unification and readability polish (2x2 overview stats, consistent 11/12/14/16px scale, composer 16px, scroll-to-latest no longer overlaps composer).

## 2026-12-21

- 2026-12-21 合同账实清理：15 条历史 TODO 核对后翻 DONE，5 条已被后续 change 取代翻 SKIP；保留 3 条真实待办（WEB-032 / WEB-060 / WEB-074）。

- Add WEB-032: session detail error summary displays exit_code + last stderr tail (truncated to 200 characters), with error predicate covering exit_code != 0 or tool.result ok=false; server persists additive RunRow.last_stderr / has_tool_error.
