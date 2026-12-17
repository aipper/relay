# 4.3 详情 transcript 与事件徽章（卡 3/5）验证记录 — 2026-12-17

## 交付内容

- **上下文条常驻**：`SessionDetail.svelte` 头部收敛为「标题 + 操作行（返回/状态胶囊/中断/停止/继续）」，其下新增 `.context-bar`（`data-testid="detail-context-bar"`）：
  - `host` 在线点 + `host_id` + host 名称；
  - `cwd`（等宽、单行省略，`title` 保留完整路径）、`run`、`tool`、`opencode_session_id`（存在时）、活跃相对时间；
  - 模型下拉 `host-default-model`（保持 desktop e2e 契约，并且随上下文条在 ≤767 也可见，修复此前 mobile model-switch 失败）；
  - `.ctx-bar` 上下文计量条（上下文标签 + 轨道 + 计数，保留估算 title）。
  - 删除旧的 `.detail-title-sub` / `.detail-meta` 与对应的 mobile 隐藏规则，桌面与 390 均常驻。
- **transcript 72ch 居中**：`ChatFeed.svelte` 增加 `.feed-column { width:100%; max-width:72ch; margin:0 auto }` 包裹 BlocksRenderer 与 quick options；删除 ChatFeed 内重复的全局 chat-row/bubble/tool 样式（统一由 BlocksRenderer 管理）。
- **气泡 meta 收时间戳**：`BlocksRenderer.svelte` 所有消息/事件渲染统一为 meta 行（`.event-badge` + `<time class="chat-time">`）+ 内容；不再在气泡下方渲染裸 `.chat-ts`。
- **统一徽章词表**：新增 `web/src/lib/blocks/badges.ts` `eventBadgeFor(kind, role, text)`，六词固定为：用户输入（`user`）/ 助手（`assistant`）/ 工具调用（`tool_call`）/ 工具结果（`tool_result`）/ 审批（`approval`）/ 系统（`system`）；`blocks/badges.test.ts` 单测覆盖六词与 thinking/run.* 映射。`BlocksRenderer` 按词表渲染，thinking 行去掉 emoji，改为助手徽章 +「思考」。
- **工具结果默认折叠单行**：`tool_pair` 与未配对的 `tool.call`/`tool.result` 全部渲染为 `<details class="tool-card">`，默认关闭；summary 单行包含徽章 + 工具名 + ok/error 状态 + 时间 + chevron；展开后看 call/result JSON 或原文。`tool_pair` 的 call/result 分区同样带徽章。
- **fixture / e2e**：fixture 默认消息增加一条 `role=user, kind=run.input` 用户输入（用于徽章词表验证，不改变既有断言）；新增 `refresh-transcript.spec.ts` 3 例：上下文条 + 72ch 居中几何 + 时间戳 meta；六词徽章 + 工具默认折叠 24px 单行 + 展开；390 上下文条常驻 + 无横向溢出。

## DOM 探针（headless Chromium，run-001）

| 视口 | doc | 上下文条 | 上下文计量 | chat-feed | feed-column | 左右留白 | composer |
|---|---|---|---|---|---|---|---|
| 1440×960 | 1440×960 | (428,109) 996×54 | (1151,139) 260×15 | (428,283) 996×564 | max-width 640.69px（641 宽） | 178 / 178 | (428,847) 996×101，bottom 948 |
| 390×844 | 390×844 | (12,112) 366×67 | (21,155) 348×15 | (12,229) 366×476 | 宽 348（无横向溢出） | 9 / 9 | (12,705) 366×82，bottom 787 |

- 1440 详情：`.chat-row .chat-time` 7 处；徽章文本序列 `["系统","助手","工具调用","工具结果","助手","用户输入","助手"]`；`details.tool-card` 2 个均 `open=false`，summary 高度均 24px；无 `.chat-ts`。
- 390 详情：`doc.scrollWidth == innerWidth`（390），上下文条、host/cwd、`.ctx-bar` 均 `display != none`，composer bottom 787 < 844。

## 门禁结果

- `cd web && bun run test:unit`：6 files / **115 passed**（新增 `badges.test.ts` 2 例；`statusLabel` 5 例）。
- `cd web && node node_modules/vite/bin/vite.js build`：成功；无 unused selector 告警（仅既有 LaunchPage label/ApprovalModal a11y 与 SessionDetail 未用输出的既有告警）。
- `cd web && ./node_modules/.bin/playwright test --project=desktop`：**59 passed**。
- `cd web && ./node_modules/.bin/playwright test --project=tablet`：**49 passed / 10 skipped**（布局/概览/详情固定视口用例按设计仅 desktop 执行）。
- mobile：`model-switch.spec.ts` 通过（上下文条常驻让模型下拉在 390 可见，修复此前失败）；`refresh-transcript` 用例内也验证 390 上下文条常驻。剩余 mobile `dead-session` 列表隐藏问题仍待 4.4 抽屉/返回栈处理。
- `python3 .aiws/tools/requirements_contract.py validate`：OK；`ws_change_check.py --strict --check-evidence --check-scope`：exit 0。
