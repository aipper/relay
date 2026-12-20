# Change Proposal: context-events

> Title: Context 状态快照与压缩事件 + PWA 真实上下文仪表（ADR 0012–0013）
>
> Created: 2026-12-20T11:34:17Z

## Bindings

- `Change_ID:` context-events
- `Req_ID:` SRV-005
- `Problem_ID:` none
- `Contract_Row:` SRV-005, WEB-083
- `Plan_File:` .aiws/plan/2026-12-20_11-34-17-context-events.md
- `Evidence_Path:` .aiws/changes/context-events/evidence/
- `Change_Type:` full-stack

## 目标与非目标

**目标：**
- 按 `docs/adr/0012-context-events-and-host-reporting.md` 与 `0013-context-validation-and-degradation.md`，补齐 roadmap P3 本体 `context-events`：`run.context` 状态联合快照与 `run.compaction` 压缩边界事件，进入 `RELAY_LIMITS`/协议文档/协议 pin 测试。
- hostd 从 OpenCode serve（及 provider 权威值）采集上下文：`estimate` 按 `input + cache_read + cache_creation`（OpenAI 输入+缓存读+缓存写/建，不是累计账单）；归一化/UTF-8 安全截断/categories 尾部丢弃计数；模型切换/compaction/clear/新 Run/不支持/提取失败/重启按 closed-set reason 去重降级 `unknown`，绝不本地字符估算兜底，日志仅聚合计数。
- server 对 `run.context`/`run.compaction` 落库/广播前按同一 schema 二次校验：坏事件不持久化不广播、仅聚合计数且不打断输出/工具/Run 终态；事实相同快照忽略 `captured_at` 去重；不自行估算或改写 host 数值；Thread Messages/WS 投影新事件。
- web 删除 `uiBlocks.length` 假仪表，真实四态上下文仪表（report/estimate/percentage/unknown）、Thread 顶部当前活动或最新 Run 值、unknown 不沿用旧 Run 值、时间线 `run.compaction` 系统块；按 ws-frontend-design 先冻结 `## Frontend plan` 再动标记。
- 全量 Rust/Web 单测/构建/Playwright 全项目 + 三视口截图/DOM/对比度/A11y 探针通过；证据/review 完整后 ff 合并归档并翻 SRV-005/WEB-083 DONE。

**非目标：**
- 不修改 thread-model 的 Thread/Provider Session/clear/Fork/自动恢复语义，不新增数据库表（上下文是 Run 事件流）。
- 不实现 OpenAI/Anthropic API 直连 provider、不在 server 估算 token、不解析原始 transcript 或 SQLite 行估算上下文。
- 不做 dashboard/图表库/历史趋势曲线；不改 Settings 配对/Push/审批弹窗视觉体系；不引入新前端依赖/颜色 hex/路由库。
- 不做 `context-events` 之后 P5 列表或多 agent 并行/queue/steer/subagent/worktree 管理。
- 不新增兼容层：按 ADR 0012–0013 的真实事件 schema 一次性落地；旧假仪表直接删除。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = SRV-005（protocol/hostd/server 上下文事件）+ WEB-083（PWA 真实上下文仪表与压缩历史）
- 问题修复：`Problem_ID` = none

## 现状与问题

- ADR 0012–0013 已确认 Host 是上下文计量唯一上报者，但协议尚无 `run.context`/`run.compaction`，hostd 未消费 OpenCode usage/compaction 事件，server 无校验/去重，web 上下文条仍用 `uiBlocks.length` 假估算（“当前上下文消息数（估算，非 token 精确值）”）。
- 用户无法区分 provider 精确汇总、估算、比例与未知，也没有压缩边界历史；clear/compaction/模型切换后旧假仪表仍可能显示旧 Run 数值。
- 设计真值与基线见 `GLOSSARY.md`/`docs/adr/0012`–`0013`、路线图 P3 第 2 节与 `.aiws/changes/context-events/evidence/baseline-2026-12-20.md`。

## 方案概述（What changes）

- 协议/限额：`docs/protocol.md`/`docs/hostd-local-api.md` docs-first 定义 `run.context` 四态联合快照、字段必填/禁止矩阵、`captured_at`、`unknown` closed-set reason、`run.compaction` trigger/可选字段、`RELAY_LIMITS`（model 256B、categories 64 项、类别名 80B、结构化 8 KiB 顺序）；`protocol/src` 增加共享类型/校验/规范化/指纹 helper 与 pin 测试。
- hostd：从 OpenCode serve 最新主线程 assistant 响应 usage 提取 `estimate`（`input + cache.read/write`→`input + cache_read + cache_creation`），`window_tokens` 仅在模型上下文上限已知时携带；provider 权威结构值可上报 `report`/`percentage`（percentage 不截断）；compaction started/ended 收口为 `run.compaction` 并转 `unknown after_compaction`；模型切换 `unknown model_changed`；新 Run `unknown new_run`；clear 创建的 Run `run.context_cleared` 后 `unknown after_clear`；不支持/提取失败按 `unsupported`/`extraction_failed` 去重降级；不本地字符估算；日志聚合计数。
- server：事件持久化/广播前二次校验，坏事件丢弃且不破坏 ack/输出/工具/终态；per-run 事实相同 `run.context` 忽略 `captured_at` 去重；不修改数值；Thread Messages/WS 放行 `run.context`/`run.compaction`。
- web：新增 context helper/reducer 与真实仪表组件，删除 `uiBlocks.length` 假仪表；四态/百分比>100/分类明细/自动压缩阈值；unknown 显示待上报/未知与 reason，切换 Run/Thread/compaction/clear/model_changed 立即清旧值；时间线显示 compaction 系统块并保留旧 Run 事件；更新 store/blocks/fixture/e2e/vitest 与三视口探针。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `protocol/**`（新事件类型、状态校验/归一化、limits pin）
  - `server/**`（事件校验/去重/丢弃计数/Thread Messages/WS 投影）
  - `hostd/**`（OpenCode usage/context/compaction 提取、降级去重、run_manager/opencode_serve）
  - `cli/**`（如事件类型过滤/展示需同步）
  - `web/**`（store/blocks/SessionDetail/新仪表组件/fixture/e2e/vitest）
  - `docs/protocol.md`、`docs/hostd-local-api.md`（docs-first）
  - `GLOSSARY.md`、`.aiws/requirements/**`、`.aiws/core/**`、`Cargo.lock`（如依赖变动）
- 可能影响的外部接口/使用方：
  - WS 与 `GET /threads/:thread_id/messages` 新增 `run.context`、`run.compaction` 事件/可见类型（additive）；旧客户端忽略未知事件类型保持兼容。
  - `RELAY_LIMITS` 新增 context 上限；server/hostd 日志新增聚合计数指标（无原始 usage/transcript）。

## 风险与回滚

- 风险：
  - R1 provider usage 形状漂移：OpenCode 不同版本（legacy `/session/:id/message` vs v2 `/api/session/:id/context`/SSE 事件名）字段可能变化；以宽容解析 + 硬降级 `extraction_failed` 不中断输出/Run 终态，测试注入多形状 fixture，绝不本地估算。
  - R2 状态校验与预算冲突：categories 64×名称可能逼近/超过 8 KiB；按文档顺序归一化→丢类别尾部计数→仍超限降级 unknown，single shared validator server/hostd 保持一致并有 pin 测试。
  - R3 compaction/模型切换时序：compaction 开始/结束与 turn 终态竞态可能漏收口或刷多条 unknown；用 per-Run 状态机/去重 reason，测试压缩未结束即 turn 终态/模型切换/clear 后新快照。
  - R4 server 丢弃事件与 ack/spool/seq：坏事件不落库不广播但必须被消费推进 ack，避免 host spool 无限重放；测试 seq 前进、输出/工具/终态不受影响、重复快照不落库不广播但 ack 正常。
  - R5 web 兼容与视觉回归：旧假仪表选择器/测试引用需更新；unknown 不沿用旧 Run 值、percentage>100 文本不截断仅条形视觉截断；按冻结 Frontend plan 逐状态实现并跑全项目 Playwright/对比度/A11y 探针。
  - R6 日志泄漏：usage/原始 payload 含敏感元数据；只记 state/reason 聚合计数，不打印 raw usage/transcript/token；代码审查与测试覆盖。
- 回滚方案（必须可执行）：
  - 未合并前直接废弃 `change/context-events` 分支；文档/需求/计划改动在同一分支可整体回退。
  - 合并后回滚：`git revert <change commits>`；events 表新增事件类型为 additive JSON 行，旧 server/hostd/web dist 同批回退后忽略/不查询即可，无需 DB schema 回滚（本 change 无新表/迁移）；若需清理可保留历史行不影响旧版本。
  - 部署回滚：server/hostd/web dist 同批切换；无数据破坏性迁移。

## 验证计划（必须可复现）

- 依据 `AI_WORKSPACE.md` / `AI_PROJECT.md`：docs-first 更新 `docs/protocol.md` / `docs/hostd-local-api.md`；随后按顺序运行：
  - `cargo fmt --all -- --check`
  - `cargo clippy --all-targets --all-features`
  - `cargo test --workspace`
  - `cd web && node node_modules/vitest/vitest.mjs run`
  - `cd web && node node_modules/vite/bin/vite.js build`
  - `cd web && node node_modules/@playwright/test/cli.js test`（desktop/tablet/mobile 全项目）
  - `python3 .aiws/tools/requirements_contract.py validate`
  - `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope`
- 视觉/交互验收：1440/768/390 上下文仪表四态（report/estimate/percentage >100/unknown）、compaction 历史、clear 复位、深色/浅色；截图与 DOM/对比度/A11y 探针按冻结 `## Frontend plan`；`ui-gate.mjs` 不适用原因记录在 evidence（沿用既有 Svelte PWA 组件体系）。
- 证据路径：`.aiws/changes/context-events/evidence/`（baseline、backend/frontend/verify/review/shots）。

## 验收摘要

- 协议：`run.context` 四态必填/禁止字段/数值边界/unknown reason/去重/UTF-8 截断/omitted 计数/`RELAY_LIMITS` pin 测试全绿；`run.compaction` trigger/可选字段缺失省略不填 0；Thread Messages/WS visible kinds 包含两者。
- hostd：OpenCode 真实 usage 映射为 `estimate`（`input+cache_read+cache_creation`）、window 已知才带；compaction 收口并转 unknown；模型切换/clear/新 Run/不支持/提取失败按 closed-set reason 去重降级；不本地字符估算；日志无原始 usage/transcript。
- server：二次校验坏事件不落库不广播、聚合计数、不打断输出/工具/终态并推进 ack；事实相同快照忽略 captured_at 去重；不修改数值；Thread Messages/WS 投影正确。
- web：删除假仪表；四态仪表/percentage 文本如实 >100/分类明细与自动压缩阈值可访问；unknown 显示待上报/未知与 reason 不沿用旧值；compaction 系统块与 clear 复位；旧 Run 历史保留；vitest/Playwright desktop/tablet/mobile/截图探针通过。
- 门禁：Rust/Web 单测/构建/Playwright 全项目全绿；需求合同与 change 校验通过；证据/review 完整后 ff 合并归档并翻 SRV-005/WEB-083 DONE。
