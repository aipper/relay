# Relay 本轮优化路线（2026-12-16）

> 状态：已确认并执行（P0 完成 2026-12-16：`6a972d2`/`2315668`；P1 完成并归档 2026-12-17：`pwa-refresh`，WEB-079/080/081 DONE；P2 完成并归档 2026-12-17：`transport-hardening`，SRV-002 DONE；P4 完成并归档 2026-12-17：`pwa-push`，SRV-003/WEB-082 DONE，真机 iPhone 人工 walkthrough 待上线前完成；P3 拆分为 `thread-model` → `context-events`，grilling 设计已收敛（2026-12-18，见 `GLOSSARY.md` 与 `docs/adr/0001`–`0013`）；`thread-model` 完成并归档 2026-12-18：SRV-004/WEB-073 DONE；`context-events` 完成并归档 2026-12-20：SRV-005/WEB-083 DONE，路线图 P3 本体收口）
> 依据：本轮三家对标（stablyai/orca、pingdotgg/t3code、getpaseo/paseo）+ 本机实测（布局/性能/iOS PWA 能力）
> 关联：`docs/2026-12-16-frontend-refresh.md`（已冻结 9 卡）、`docs/protocol.md`、`REQUIREMENTS.md`
> 纪律：上线前协议可断式修订（同一 change 内同步改 `docs/protocol.md`、代码、测试），上线后只做 additive（字段可加、未知忽略、不改名）；协议先改 `docs/protocol.md` 再改 `protocol/src`；
> 前端先冻结 `.aiws/plan/<date>-<change>.md` 的 `## Frontend plan` 再动标记；门禁未跑完不提交。
>
> 预上线期原则（2026-12-16 确认）：产品尚未上线，不做「先这样、以后再改」的权宜妥协。模型、协议、表结构一次设计到位；上线前允许断式修改，上线即冻结；评审必须逐项检查是否存在临时妥协（TODO、兼容垫片、客户端猜模型、MVP 捷径）。

## 现状（核对过的事实）

- `pwa-piweb-batch2` 已完整交付并归档（`7473233`/`1705fbe`）：4.1 侧栏双 tab/分组计数/紧凑行/菜单、4.2 Files tab、4.3 模型下拉、4.4 e2e 41 passed；WEB-078/WEB-075 DONE。
- 工作树已清理：housekeeping `6a972d2`（旧 `.opencode/.pi` skill 迁 `.agents/skills` + AGENTS 标记 + 记录）与 docs `2315668`（路线图/前端刷新草案入库）；本 change 分支只含 P1 diff。
- P1 输入（实测仍待 11 卡解决）：详情整页溢出 1632>960、审批 4 入口、双品牌双搜索框、无 project 轴、1500 事件会话 4× CPU 首开 3447ms / 12627 DOM 节点。
- 后续阶段缺口保留为 P2–P4 输入：axum 裸 WS 无首帧/空闲/连接上限/单帧上限/慢客户端隔离/close code/凭据宽限；无真 usage/compaction/clear 边界；无 Web Push/TLS 终止/配对；`xterm` 死依赖。

## 阶段总览

| 阶段 | 主题 | 依赖 | 完成标志 |
|---|---|---|---|
| P0 | 收口与基线 | — | 工作树只含本 change diff；全门禁绿；基线数字落盘 |
| P1 | 前端产品化（布局/审批/密度/项目轴/渲染性能） | P0 | frontend-refresh 9 卡 + 新增 2 卡全过；性能门禁进 e2e |
| P2 | 传输与协议硬化 | P0 | limits 单表、close code、有界 fan-out、keepalive、凭据宽限 |
| P3 | 上下文层（usage/compaction/clear/预算/会话路径） | P2 | 新事件 round-trip + hostd 采集 + web 展示 |
| P4 | 移动访问：PWA + Web Push（HTTPS/配对/推送） | P2（宽限/配对） | 真机 iPhone 装 PWA 收到审批推送并进审批页 |
| P5 | 以后/不做清单 | — | 明确边界 |

推荐顺序：P0 → P1 → P2 → P4 → P3。P3 的协议草案（docs 先行）可与 P1/P2 并行写，不阻塞。

## P0 收口与基线

1. ~~确认 driver~~ ✅ 已确认 tmux `pi-relay-1972` 即本会话，无并发写者。
2. ~~工作树清理~~ ✅ `6a972d2`（247 tracked 删除确认迁移到 `.agents/skills` + untracked 记录）与 `2315668`（路线图/前端刷新草案）；工作树已干净。
3. ~~收口 `pwa-piweb-batch2`~~ ✅ 完整交付 4.1–4.4（WEB-078 合同范围含侧栏，未缩减）+ review + 归档（`0d0f9e2`→`7473233`→`1705fbe`），WEB-078/WEB-075 DONE。
4. ✅ 绑定 refresh：已新建 change `pwa-refresh`（分支 `change/pwa-refresh`），需求行 WEB-079/080/081 + `REQUIREMENTS.md` + CHANGELOG + proposal/tasks + 计划落盘；`## Frontend plan` 冻结 11 卡（9 卡 + 项目轴 + 渲染性能）。
5. ✅ 基线落盘：`.aiws/changes/pwa-refresh/evidence/baseline-2026-12-16.md`（布局/审批/性能 3447ms·12627 节点/既有门禁 105 unit·41 desktop·37+13 cargo）；全门禁与性能门禁实现见 P1 任务 4–6。

完成标志：`git status` 只剩目标 change 的文件；全部门禁绿；基线数字进 `evidence/`。

## P1 前端产品化（change: `pwa-refresh`）

布局与交互（frontend-refresh 已冻结的卡，不重复展开）：

1. 卡 3/6/7/9 布局骨架：整页 `100dvh`、双列各自内部滚动、composer 钉列尾；去掉内层 `sl-appbar` 与重复搜索框；桌面不渲染 bottom nav；tab 条补齐或删。
2. 卡 4 审批决策面：入口 ≤2、primary 唯一、Esc 关闭、焦点收进卡内、`EXEC` → 中文。
3. 卡 1/2/5/8 密度与状态：概览态两列、行密度、状态三通道胶囊、事件徽章词表（用户输入/助手/工具调用/工具结果/审批/系统）、移动端上下文常驻。
4. **新增卡 10 — 项目/工作区模型（彻底版，一次到位）**：引入显式 Project 实体，host 降为元数据。
   - 数据模型：`projects` 表 `id, host_id, root_path, name, kind(git|folder), git_remote, default_branch, created_at, last_active_at, archived_at`；唯一键 `(host_id, root_path)`。项目归属宿主——路径只在宿主上有意义，同一仓库在两台机器 = 两个项目。
   - Run 绑定：`runs.project_id NOT NULL`（新建 run 必须带 project；`runs.cwd` 保留为项目内实际工作目录，可为子目录）。project_id 创建后不可改；运行时代码只认 project_id，**绝不由 cwd 字符串猜项目**（paseo ownership 原则）。
   - 解析在 hostd：`rpc.projects.ensure {path}` → hostd 用 `git rev-parse --show-toplevel` 求根（非 git 回退文件夹）返回 canonical root + 建议 name/kind/remote；server 按 `(host_id, root_path)` 幂等落库。客户端不解析路径。
   - 协议/接口：`GET /projects`（列表/筛选/计数）；WS-RPC `rpc.projects.ensure`、`rpc.projects.rename`、`rpc.projects.archive`；`rpc.run.start` 接受 `project_id`（仅给 host_id+cwd 时由 server 解析成 project）。
   - 存量迁移：一次性迁移把既有 runs 按 `(host_id, cwd)` 生成 folder 型 project 并回填 `project_id`；hostd 上线后 `ensure` 升级为 git 型（根路径变化时合并到同一 project 并保留 run 关联）。
   - 侧栏：按项目分组（最近活跃降序），项目头显示名称 + host 徽标；选中项目即筛选会话；「在此项目新建会话」预填 host+cwd；项目可重命名/归档（归档不删 run 历史）。
   - 非目标：多 host 项目联动、worktree 管理、项目级配置（后续另立 change）。
5. **新增卡 11 — 渲染性能**：
   - `ChatFeed` 窗口化：只渲染最后 ~150 块，向上滚动用既有 Messages API `before_id/after_seq` 分页取更早；保留"加载更早"提示。
   - `relay-store.svelte.ts:112` 的 `uiBlocks` 改按 run 缓存的增量 reduce，流式追加不重建全表（`BlocksRenderer` 已 keyed by `b.id`）。
   - 块容器加 `content-visibility: auto; contain-intrinsic-size: auto 80px`。
   - 删未使用 `xterm` 依赖（`web/package.json` + 无引用的 `XtermTerminal.svelte` 另议）。
   - 性能门禁进 e2e：1500 事件会话首开 < 200 ms（4× CPU）、DOM 节点 < 4,000、滚动 max frame < 34 ms。
   - 不做：WASM（见 P5）。
6. 验证：`ui-gate.mjs` + 1440/768/390 五态截图逐条对照 acceptance；单测/e2e 更新；build。

完成标志：11 卡 acceptance 全过；截图、门禁输出、性能数字进 `evidence/`；归档。

## P2 传输与协议硬化（change: `transport-hardening`）

文档先行（改 `docs/protocol.md`；上线前可断式修订，同 change 同步测试）：

1. `protocol/src/limits.rs` 单表常量：first-frame deadline 2 s、空闲超时、单帧上限（取 1 MiB，不抄 Orca 的 8 MiB）、per-host 连接上限（8）、pre-auth per-source 限速、spool TTL。
2. `protocol/src/scalars.rs`：`host_id` / `run_id` / `input_id` / `request_id` 校验（`^[A-Za-z0-9_-]{1,64}$` 类），在 `handle_host_socket` / `handle_app_socket` 入口拒绝，不进 DB/日志。
3. close codes：`4401` 认证 / `4404` host 离线 / `4408` 慢客户端 / `4429` 限流 + 独立 `host_close_reason`；server 向订阅者推 `run.host_offline`，web 三态可辨。
4. 有界 fan-out：每 app 连接 `mpsc::channel(256)`，`try_send` 失败 → 断开慢客户端 + 聚合计数日志（不记 token/内容）。
5. 服务端 keepalive：app socket 服务端 ping 间隔 + 首帧超时 + 空闲超时；host hello 带 `protocol_version` + `capabilities[]`（≤16 token × ≤64 字符）落 `hosts` 表（additive migration）。
6. 凭据宽限：`hosts` 加 `token_hash_prev` + `grace_until`；`rotate_host_token` RPC（宽限字段 all-present-or-absent、`grace_until < current` 规则）；解决单列 `token_hash` 换 token 即失联。
7. 单条 payload 预算：`run.output` 64 KiB、结构化字段 8 KiB、≤1 KiB 字符串不截断（保 id/路径）；超限写 `truncated_bytes`；截断幂等。
8. 测试：`protocol` 旧载荷 round-trip；server 慢客户端/限速/close code 行为测试；故障注入（断网、慢读、超长帧）。

完成标志：协议文档 + 常量表落地；新增测试通过。

## P3 会话模型与上下文层（先 `thread-model`，后 `context-events`）

> 2026-12-18 grill-with-docs 已收敛设计：术语见 `GLOSSARY.md`，决策见 `docs/adr/0001-session-model.md` 至 `docs/adr/0013-context-validation-and-degradation.md`。本节取代 2026-12-16 旧 P3 草案中冲突的表述（旧的 `run.context.used`/`run.context.window` 双事件、`{boundary_seq}` 清空行、`rpc.sessions.*` 命名等均不再采用；2026-12-18 之前已写但未实现的通用 bounded head 约定与 `run.input.source` 未纳入本轮两个 change，保留为候选）。

### 1. `thread-model`（ADR 0001–0011）

1. 术语与模型：Thread（Project 下持久工作历史，UI“会话”）/ Run（一次执行实例与事件流）/ Provider Session（provider 原生可恢复句柄）/ App Session（仅认证）；同一 Thread 至多一个活动 Run；Thread 历史是事件行的查询投影，以全局 `events.id` 为游标，不建 thread 级事件表。
2. 断式命名：用户可见路由改为 `/threads`、`/threads/recent`、`/threads/:thread_id`、`/threads/:thread_id/messages`，删除 `/sessions*` 别名；`/runs*` 保留执行流；`/auth/session` 仍为 App Session 端点。
3. 数据与迁移：`threads` 表、`provider_sessions` 表（`ps_` id、`thread_id`、`host_id`、provider、`native_session_id`、provider-specific locator、唯一绑定约束）、`runs.thread_id NOT NULL` 不可变、`runs.provider_session_id`；存量 run 一次性每 run 建一 Thread，历史保留。
4. Hostd 与 Provider Session：hostd 是 provider 原生会话扫描/搜索/恢复校验的唯一执行者；`rpc.provider_sessions.list/search/resume`；locator 区分 provider API id 与可读 transcript 文件路径，SQLite 行引用永不当作 transcript 文件；恢复失败硬失败，绝不静默新建。
5. 发送与恢复：无活动 Run 的 Thread 直接发送即自动恢复最新 Provider Session（输入区提前提示“发送将恢复上次上下文”）；恢复失败明确报错并提供“开启新上下文”入口；有活动 Run 时聚焦该 Run，不允许同 Thread 并发活动 Run。
6. Clear：同 Thread 内先停旧 Run 并等待终态（失败则中止无半成品）→ 新 Provider Session → 新 Run；旧历史与旧 Provider Session 只读保留；新 Run 事件流首事件 `run.context_cleared` 记录前序引用并画时间线分界；最新 Provider Session 才可被隐式继续。
7. Fork：同 Project 新 Thread + 全新 Provider Session/Run + 有界只读上下文交接；源 Thread/Provider Session 不恢复、不复制、不分叉；server 生成 **Handoff Snapshot** 经 hostd 原子写入 Host 的 relay 状态目录（绝不写 Project 工作区），新 Run 只拿路径与固定只读安全说明；支持默认“当前最新可见事件”与可选 `through_event_id` 游标，半截 Run/工具状态显式标注；写快照或可读校验失败即失败，不退回内联；快照预算/截断进入 `RELAY_LIMITS` 与协议文档；`WEB-073` 同步重写为统一 Thread/Provider Session 语义。
8. Web 与验收：侧栏主列表改列 Thread（Project 分组、活动/待审批徽标），Thread 详情时间线按 Run 边界展示并可跨 Run 分页，活动 Run 唯一确定输入/审批/停止目标；Thread 头部接 Fork 当前会话，无活动 Run 输入区显示恢复提示；前端按 ws-frontend-design 先冻结 `## Frontend plan` 再动标记；更新/新增单测、Playwright e2e、证据与 review。

完成标志：`docs/protocol.md` 与 `docs/hostd-local-api.md` 先行更新；迁移/唯一约束/不可变约束/hostd 恢复校验/server RPC/web 流程测试全绿；全门禁通过；归档并把相关需求翻 DONE。

### 2. `context-events`（ADR 0012–0013，roadmap P3 本体）

1. 协议事件：`run.context` 状态联合快照（`report` / `estimate` / `percentage` / `unknown`，含 `captured_at`、可选 `model`/`auto_compact_at_tokens`/`categories[]`；事实相同去重）、`run.compaction`（`trigger`、可选 `tokens_before`/`tokens_after`/`turns_covered`，缺失省略不填 0）、`run.context_cleared` 已由 `thread-model` 落地并与上下文 reset 协同。
2. 预算与校验：`model` ≤256 字节、`categories` ≤64 项、类别名 ≤80 字节（超限保留顺序丢尾部并记 `categories_omitted`）；`report` 必须 `used_tokens` + `window_tokens > 0`，`estimate` 必须 `used_tokens`，`percentage` 必须 `percent`，`unknown` 剔除数值字段；全部进入 `RELAY_LIMITS` pin 测试与 schema 校验。
3. Hostd 采集与降级：至少 opencode（serve `/context` 或最后响应 usage；`estimate` 口径 `input + cache_read + cache_creation`，是上下文大小不是累计账单；percentage 不截断可 >100）；提取失败/不支持/模型切换/compaction/clear 后按 closed-set reason 去重降级 `unknown`；绝不本地字符估算兜底，日志只记聚合计数，不打印原始 usage/transcript。
4. Server 与 Web：server 二次校验、坏事件不落库不广播、不打断输出流或 Run 终态；UI 删除 `uiBlocks.length` 假仪表，改为真实四态上下文仪表（`unknown` 显示“待上报/未知”，不沿用旧 Run 值）；Thread 顶部显示当前活动或最新 Run 上下文值，旧值随历史保留；前端按 ws-frontend-design 冻结 plan 后动标记。
5. 验证：新事件 round-trip、hostd 采集与降级测试、server 校验/去重测试、web 单测与 e2e 四态展示、build；证据与 review 归档。

完成标志：协议文档与 `RELAY_LIMITS` 落盘；hostd 真实 usage 采集测试；server 透传/校验/去重测试；web 真实上下文仪表替换假仪表；全门禁通过并归档。

## P4 移动访问：PWA + Web Push（change: `pwa-push`）

1. 前置 TLS：`docs/deploy.md`（+ `.zh-CN.md`）写明 HTTPS 是硬前提（Caddy 或 `tailscale serve`）；server 仍只监听 HTTP。
2. 配对与会话：`/ws/app?token=` 换一次性配对码 + QR（t3code 模式），app session 30 天 TTL；依赖 P2.6 双槽宽限做 host 凭据轮换。
3. 服务端：`push_subscriptions` 表；`POST /push/subscribe`（+ 注销）；VAPID 私钥进 `conf/env`（镜像 `relay_access_token` 方式），公钥 `GET /push/config`；Rust crate `sad-web-push 0.12`（纯 Rust、无 OpenSSL）。
4. 触发与载荷：只对 `run.permission_requested` / `run.awaiting_input` / `run.exited{code≠0}` 推送；按 run 合并 + TTL（陈旧审批不再推）；载荷 ≤4096 B，只带 `run_id/kind/seq` + 一句脱敏摘要；规范载荷用 Declarative Web Push JSON（`{"web_push":8030,"notification":{title,body,navigate,app_badge}}`，iOS 18.4+ 无 silent-push 惩罚），Chrome/Android 走 SW fallback；404/410 删订阅；日志只记聚合计数。
5. 前端：VitePWA 从 generateSW 切 injectManifest，手写 SW（`push` 必带 `navigate`；`notificationclick` 聚焦已有窗口并导航）；manifest 补 icons；订阅按钮在用户手势内同步调 `pushManager.subscribe`（VAPID key 预取好，WebKit 瞬时激活会被 await 消耗）；启动时 `getSubscription()` 补订阅（iOS 无 `pushsubscriptionchange`）；Safari tab 未安装时显示安装提示而非订阅按钮。
6. 深链：`/#/r/<run_id>?focus=approval&req=<id>` → 打开即预填审批。
7. 可选零代码捷径：自建 ntfy，一行 POST 触发，先用它验通知路径。

完成标志：真机 iPhone（已装 PWA、HTTPS）收到审批通知并点进审批页；桌面 Chrome 走 SW fallback 收到；失效订阅自动清理。

## P5 以后 / 明确不做

- 以后再说：多 agent 的 `queue | steer | interrupt` 与 admit-then-receipt（等真有并行多 agent 再抄 paseo）；subagent/orchestration。
- 不做：Orca 的 cell/director/splice、push-gateway、fence-broker、region 迁移、assignment epoch；Orca full `providerHandleChain`（单 provider 场景过度设计）；8 MiB 帧上限；WASM 前端（除非出现 >50 ms 解析热点，先上 Web Worker）；Orca 的 36000 字符内联 transcript；多 worktree 管理。

## 已拍板（2026-12-16）

1. **batch2 与 refresh 绑定**：选 B——新开 `pwa-refresh`；批次 4.1 侧栏并入 P1；batch2 只收 4.2/4.3/4.4 后归档。
2. **项目轴**：彻底版——显式 `projects` 表 + `runs.project_id NOT NULL` + hostd 解析（见卡 10），不做 cwd 字符串分组 MVP。
3. **阶段顺序**：P0 → P1 → P2 → P4 → P3；P3 的 docs 草案并行先写。
4. **预上线无妥协**：设计一次到位，评审逐项检查是否还有临时妥协（见顶部原则）。
