# Relay 本轮优化路线（2026-12-16）

> 状态：草案，待确认（未绑 Change）
> 依据：本轮三家对标（stablyai/orca、pingdotgg/t3code、getpaseo/paseo）+ 本机实测（布局/性能/iOS PWA 能力）
> 关联：`docs/2026-12-16-frontend-refresh.md`（已冻结 9 卡）、`docs/protocol.md`、`REQUIREMENTS.md`
> 纪律：上线前协议可断式修订（同一 change 内同步改 `docs/protocol.md`、代码、测试），上线后只做 additive（字段可加、未知忽略、不改名）；协议先改 `docs/protocol.md` 再改 `protocol/src`；
> 前端先冻结 `.aiws/plan/<date>-<change>.md` 的 `## Frontend plan` 再动标记；门禁未跑完不提交。
>
> 预上线期原则（2026-12-16 确认）：产品尚未上线，不做「先这样、以后再改」的权宜妥协。模型、协议、表结构一次设计到位；上线前允许断式修改，上线即冻结；评审必须逐项检查是否存在临时妥协（TODO、兼容垫片、客户端猜模型、MVP 捷径）。

## 现状（核对过的事实）

- 在飞 change `pwa-piweb-batch2`（分支 `change/pwa-piweb-batch2`）：后端已改**未提交**（`hostd/src/{local_api,main,opencode_serve,run_manager}.rs`、`server/src/main.rs`、`docs/protocol.md` +44 行）；前端 4.1–4.4 未开始（`web/src` 无 diff）。
- 工作树不干净：247 个 tracked 文件被删（`.opencode/skills`、`.opencode/command(s)`、`.pi/skills`、`.pi/extensions`），54 个 untracked（`.agents/`、`.omo/`、`.aiws/journal` 等），`AGENTS.md` 已换新 aiws scaffold。
- 另有同仓活跃会话：tmux `pi-relay-1972`（attached）；`docs/2026-12-16-frontend-refresh.md` 自述曾被外部进程删过一次。
- 缺口（实测）：
  - 布局/密度/审批：详情态整页溢出（`.sessions-layout` 1632 > 960）、审批 4 个入口、双品牌双搜索框、状态只有色点——见 frontend-refresh 9 卡。
  - 项目管理：会话按 host 分组，没有 project/workspace 轴（`runs.cwd` 已在库）。
  - 渲染性能：1500 块历史会话，4× CPU 降速下首开 **3,447 ms**、12,627 DOM 节点；滚动本身 p50 17 ms 满帧；流式 900 帧 0 long task（但 `uiBlocks` 是全量 `reduceToBlocks` 重算）。
  - 传输：axum 裸 WS，无首帧超时/空闲超时/连接上限/慢客户端隔离/close code/单帧上限（tungstenite 默认 64 MiB）；`hosts` 单列 `token_hash` 无宽限槽。
  - 移动：无 TLS 终止（HTTP only）、`/ws/app?token=` 明文 token、无 Web Push/Service Worker 推送代码、`manifest.icons` 为空、VitePWA 是 generateSW。
  - 上下文：上下文条是"消息条数估算"；无 usage/compaction/clear 边界事件；无截断字节预算；`run.input` 无 source 标签。
  - 死依赖：`xterm` 仅被 `web/src/XtermTerminal.svelte` 引用且该文件无人 import。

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

1. 确认 driver：先处理 tmux `pi-relay-1972`（停掉或约定分工），避免双写。
2. 工作树清理（单独一个 housekeeping 提交，不混功能 diff）：决定 247 个删除是"迁移到 `.agents/`"还是误删——恢复或确认删除；`.omo/`、`.aiws/journal` 等 untracked 按 ignore 规则处理。
3. 收口 `pwa-piweb-batch2`：
   - 保留并提交后端（hostd 模型读写 local API + server 1 行透传 + `docs/protocol.md` 的 `rpc.host.set_default_model` 节）。
   - 完成 4.2 `ToolsPanel` Files tab、4.3 `SessionDetail` 模型下拉、4.4 e2e 适配；**4.1 侧栏布局并入 P1**（避免先按 pi-web 做一遍再按 refresh 重做）。
   - 勾 0.2（WEB-078 已由 `0d0f9e2` 落盘，tasks.md 仍空）；跑 5.1–5.3 门禁；6.2 双审；归档。
4. 绑定 refresh：新建 change `pwa-refresh`（建议；备选是并入 batch2），把 `docs/2026-12-16-frontend-refresh.md` 写进 `.aiws/plan/<date>-pwa-refresh.md` 的 `## Frontend plan` 并补本路线新增的两卡后**重新冻结**；新需求行（WEB-079+）走 `ws-req-change`。
5. 基线：
   - 门禁：`cargo fmt --check`、`cargo clippy --all-targets --all-features`、`cargo test`；`cd web && bun run test:unit`、`bun run build`、`bun run test:e2e`。
   - 性能基线（已测得，落盘并做成 e2e mock）：1500 事件 / 4× CPU / 390×844 → 首开 3447 ms、12,627 节点、滚动 p50 17 ms。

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

## P3 上下文层（change: `context-events`）

文档先行（此前已同意但尚未写入 docs/，属于欠账）：

1. `run.context.used` / `run.context.window`：四态 `report | estimate | percentage | unknown` + `capturedAt`；按 payload 相等节流（不是按时间）。
2. `run.compaction`：`{trigger: auto|provider-command|relay-command, tokensBefore, tokensAfter, turnsCovered}`；未知 trigger 读作 `auto`。
3. `run.context_cleared`：`{boundary_seq}` 边界行；web 只画分隔线、旧历史仍可分页；**不做服务端总结**。
4. 有界载荷约定：`head + byte_length(原始) + sha256 + truncated`；完整内容另走单独拉取。
5. `rpc.sessions.list/search/resume` 带 provider 会话**文件路径**（bare id 不可 resume；opencode SQLite 行引用不可读时明说 not resumable）。
6. `run.input` 增加 `source: human|rpc|automation`（与 `text_redacted`/`text_sha256` 并列）；attach-by-path（只传路径不内联）。
7. hostd 采集（至少 opencode：/context 或最后一条响应 usage）→ server 透传/落库 → web 上下文条从"消息条数估算"换成真 usage。

完成标志：新事件 round-trip；旧客户端忽略新字段仍可用；hostd 采集测试；web 展示。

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
