# Frontend Evidence — thread-model（WEB-073，2026-12-18）

## 交付对照（冻结 `## Frontend plan`）

| 验收点 | 实现 / 证据 |
| --- | --- |
| 侧栏一 Thread 一行 | `web/src/lib/stores/relay-store.svelte.ts` 以 `/threads/recent` 构建 `threadRows/projectGroups`，`SessionList.svelte` / `SessionSelector.svelte` 显示 Thread 标题、当前/最近 Run 状态、host·tool·相对时间与 `data-thread-id`；同一 Thread 继续运行不再新增侧栏条目；Project 分组、搜索、折叠、右键菜单/移动底部弹层沿用既有可访问性。 |
| 跨 Run 时间线与分界 | `web/src/lib/threads.ts` + `threads.test.ts`（Thread/Run 分组、resume 状态、active run 唯一选择、游标 helper 等 5 项）；`relay-store` 走 `/threads/:id/messages` 全局事件 `before_id/after_id` 游标；`blocks/reduce.ts`+`types.ts` 保留 `run_id`；`BlocksRenderer.svelte` 渲染 `run-boundary`（Run 开始 · run started）与 `context-cleared-boundary`（上下文已清空 + 前序 Run）；`SessionDetail.svelte` 上下文条显示 `thread` 与 `provider session`。 |
| 自动恢复与硬错 | 无活动 Run 可恢复时显示 `thread-resume-state`（“已结束 · 发送将恢复上次上下文”）；`postThreadInput` 走 `POST /threads/:id/input`，202 自动刷新/选中新 Run；恢复失败（409）显示 `role="alert"` `thread-input-error` 与“开启新上下文”按钮，不产生空 Run；`ChatInput.svelte` 支持“恢复并发送中…”禁用重复提交。 |
| clear / Fork 状态 | `SessionDetail.svelte` 上下文条“新上下文”（`thread-clear-btn`，busy 文案“正在开启新上下文…”）与“Fork 当前会话”（`thread-fork-btn`，busy “正在 Fork…”）；成功刷新并选中对应 Thread/Run；失败显示 `thread-action-error` 保留原 Thread，不内联回退；Fork 成功新 Thread 不复制旧事件。 |
| Provider Session 导入 | `LaunchPage.svelte` 移除裸 Session ID 输入，新增 `provider-session-import`：刷新/250ms 防抖搜索、加载骨架、空态/错误+重试、未绑定高亮/已绑定 Thread/不可恢复中文原因且禁用、选中面板、未绑定必填 `#provider-project-select`（预填可改，缺省禁用并提示）、恢复按钮“恢复并打开 Thread”及失败错误；`StartRun.svelte` 同步移除旧字段；未绑定恢复不猜项目。 |
| 深链与兼容 | `#/r/<run_id>` 经 store `selectSession` 深链 run→thread 并订阅；`run.context_cleared` WS 映射更新；去除旧“继续此会话”静默新建路径与前端旧 `opencode_session_id` 请求字段；`run.host_offline` 同步 Thread 行/详情。 |
| fixture / mock | `web/tests/e2e/fixtures/app.ts` 重写为 Thread 模型（`/threads*`、`POST /threads/:id/input`、自动恢复/409、`/sessions*` 404、WS `rpc.threads.clear/fork`、`rpc.provider_sessions.list/search/resume`、故障注入钩子）；`vite-plugin-e2e-mock.ts` 与 `relay-mock-server.ts` 同步。 |

## Playwright 覆盖

- `thread-model.spec.ts`：侧栏一 Thread 一行 + thread id；Run 深链；新上下文同 Thread 追加 Run 边界/清空分界且不新建 Thread；clear 失败保留原 Thread 并显示错误；三视口截图 + DOM/对比度/A11y 探针。
- `dead-session.spec.ts`：活动 Run 正常发送不显示恢复；已结束可恢复提示 + 发送自动恢复同一 Thread；恢复失败错误 + “开启新上下文”后清空分界。
- `session-fork.spec.ts`：Provider 列表未绑定/已绑定/不可恢复三态、搜索、未绑定预填 Project 并恢复打开 Thread、缺 Project 禁用、已绑定打开 Thread、Fork 成功新 Thread 不复制旧事件、Fork 失败保留原 Thread。
- `session-new.spec.ts`：无旧 Session ID 输入；新目录启动新 Thread 且 `run.start` 不带旧 `opencode_session_id`。
- 既有 `app/refresh-paged` 路径期望适配 `/threads/thr-001/messages`；全项目 regression（布局/对比度/性能/审批/推送/移动端）保持通过。

## 三视口截图与探针（`ui-gate.mjs` 不适用说明）

- 截图目录：`.aiws/changes/thread-model/evidence/shots/`（由 `web/test-results/screenshots/threads-{desktop,tablet,mobile}-*.png` 复制）。
- 状态：`list`（Thread 列表）、`timeline`（跨 Run 时间线 + Run 边界）、`clear`（clear 后清空分界 + 新 Run 边界）、`resume`（已结束可恢复提示）、`resume-error`（自动恢复失败 role=alert + 开启新上下文）、`fork-error`（Fork 失败 role=alert 保留原 Thread）、`import`（Provider Session 导入选中未绑定 + Project 必填确认）。
- 视口：desktop CSS 1440×960（PNG 1440×960）；tablet CSS 768×1024（PNG @2x 1536×2048）；mobile CSS 390×844（PNG @3x 1170×2532）。探针在相同视口运行，并在 desktop 额外验证 timeline/import 的 dark 主题。
- DOM/对比度/A11y 探针断言：每状态 `scrollWidth <= innerWidth+1`；无重复 id；可见可交互控件均有可访问名（aria-label/labelledby/title/文本/label）；可见 `img` 均有 alt；`nav`/`main` landmark 存在；错误态可见 `role=alert`；页面可见文本按合成背景计算对比度 ≥4.5（大号 ≥3:1）无失败。
- 探针发现并修复的对比度问题：`context-cleared` 分界内 meta/time 在小屏 tinted 背景上 4.48→使用 `--text`；Provider 未绑定 badge 4.49 / 不可恢复原因 3.04 / 深色 `刷新` 链接 3.10 / selected 行“已结束”胶囊 4.27→改用既有 token `color-mix` 配方，不新增 hex 或依赖。
- `ui-gate.mjs` 不适用说明：该脚本面向独立 `.html/.css` 交付物的设计地板检查；本项目改的是既有 Svelte PWA 组件，颜色/圆角/焦点沿用冻结 `web/src/app.css` tokens 与既有组件体系，无独立 HTML/CSS 产物，故用项目既有 Playwright 截图 + DOM/对比度/A11y 探针与全量 regression 覆盖。
