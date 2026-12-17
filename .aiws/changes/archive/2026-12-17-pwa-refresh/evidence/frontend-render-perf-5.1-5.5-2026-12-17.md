# 5.1–5.5 渲染性能（卡 11 / WEB-081）验证记录 — 2026-12-17

## 5.1 每 run 增量 uiBlocks 缓存

- `web/src/lib/blocks/reduce.ts` 新增 `reduceToBlocksIncremental(cache, msgs, opts)` / `ReduceCache`：
  - 缓存 `blocks`、`messageCount`、`firstKey/lastKey/optsKey`；追加消息时只从缓存尾部继续 reduce；
  - 跨边界处理：末尾未配对 `tool.call` 回退 1 条消息以便与追加的 `tool.result` 配对；assistant `run.output` 合并进上一 assistant 块；
  - 前缀替换/截断或 `runTool`/`includeOutputInEvents` 选项变化时回退全量 reduce；重复派生调用直接复用缓存（返回同一块数组）。
  - `mergeOutputFrames` 合并改为替换末块对象而非就地修改，避免污染已缓存块。
- `relay-store.svelte.ts`：
  - 新增 `#blockCaches = new Map<string, ReduceCache>()`，`uiBlocks` 按 `selectedRunId` 取缓存并调用 `reduceToBlocksIncremental`；
  - `messagesByRun` 改为 `$state.raw`（所有写入都是整表替换），消除 1500 条消息的深代理读取开销（4× CPU 下 1500 条 reduce 从 ~185ms 降到 ~25–34ms）；
  - `MAX_LOADED_MESSAGES_PER_RUN = 5000`（支撑 1500+ 事件会话及显式加载更早分页）；
  - 新增 `hasOlderMessagesByRun` / `loadingEarlierByRun` 及 `selectedHasOlderMessages`、`selectedLoadingEarlierMessages` 派生；
  - `loadMessages` / `backfillAfterReconnect` / `loadEarlierMessages` 共用 `#chatMessageFromApi`，消息保存 `api_id`（服务端 `events.id`），`loadEarlierMessages` 以最小 `api_id` 作为 `before_id` 分页（`after_seq` 回填沿用 `backfillAfterReconnect`）；
  - 单测：`reduce.test.ts` 新增 3 例（追加复用旧块引用 / 跨边界 tool 配对 / 替换与选项切换回退）。
- `web/src/lib/stores/types.ts`：`ChatMessage.api_id?: number`。

## 5.2 ChatFeed 窗口化与更早分页

- `ChatFeed.svelte`：
  - 可见窗口固定为最后 `150` 块（`visibleBlocks = uiBlocks.slice(-150)`）；
  - 首帧先渲染尾部 `40` 块（`INITIAL_RENDER_BATCH`），后续在 `requestAnimationFrame` 中以 40 块/批补齐到 150，避免主线程一次创建全部块；最终 DOM 仍为完整 150 块窗口；
  - 顶部显示 `.earlier-bar`：`加载更早` 按钮 + `还有 N 块更早内容暂未渲染` 提示 / `正在加载更早…`；
  - `handleLoadEarlier`：先展开窗口（+150），若 `hasOlderMessages` 则调用 `onLoadEarlierMessages`（store `loadEarlierMessages` 走 `GET /sessions/:id/messages?limit=200&before_id=<oldest api_id>`），按实际返回块数扩大 `visibleCount`/`progressiveCount` 并保持滚动位置；
  - 滚动监听用 `requestAnimationFrame` 合并，`overflow-anchor: none`，`onDestroy` 取消待执行帧。
- `SessionDetail.svelte` / `SessionsPage.svelte`：透传 `hasOlderMessages`、`loadingEarlierMessages`、`onLoadEarlierMessages`（`relay.selectedHasOlderMessages` / `relay.selectedLoadingEarlierMessages` / `relay.loadEarlierMessages`）。
- 新 e2e `refresh-paged.spec.ts`（`?e2e_paged=1` 380 条消息）：初始最新 200 条 → DOM 精确 150 行且首行 `较早提问 #231`、提示 `还有 50 块`；点击 `加载更早` 请求含 `before_id=181`，展开到 380 行、首行 `较早提问 #1`、提示消失、390 无整页溢出。

## 5.3 content-visibility 与 xterm 清理

- `BlocksRenderer.svelte`：
  - `.chat-row` 增加 `content-visibility: auto; contain-intrinsic-size: auto 80px`；
  - tool card 正文改为 `openTools` 状态按需渲染（`<details on:toggle>` 展开后才挂载 `.tool-card-body`），关闭状态不再创建正文 DOM；markdown 复制按钮改为 CSS `::before` 字形，去掉每行内联 SVG；
  - 行布局改为 flex-wrap：移除每条消息的 `.chat-meta` 包装层（徽章/时间直挂 `.chat-row`），390 下列表 DOM 节点从 2121 降到 1220；
  - 时间格式改用本地字段拼接（不再每条 `toLocaleString()`）。
- `web/package.json` 移除 `xterm`、`xterm-addon-fit`；`web/bun.lock` 移除依赖与两个包条目；删除 `web/src/XtermTerminal.svelte`；`cd web && bun install --frozen-lockfile --ignore-scripts` 通过。

## 5.4 性能 e2e 门禁

- fixture 新增 `?e2e_perf=1`：为 `run-001` 生成 1500 条消息（含用户输入 / assistant 输出 / tool.call+result 配对；JSON 约 256 KB）；所有消息响应带 `X-E2E-Messages: 1`，`Response.prototype.json` 包装单独记录 `parseStart/parseEnd/parseMs`；`?e2e_paged=1` 为 380 条分页数据。
- 新 e2e `refresh-perf.spec.ts`（`test.use({ trace:"off", video:"off", screenshot:"off" })`，desktop 项目内显式 390×844 + CDP `Emulation.setCPUThrottlingRate: 4`）：
  - 首次有 `.chat-row` 的 rAF 记为 `firstRowsFrameAt`，`renderMs = firstRowsFrameAt - parseEnd` 单独与网络/解析分开记录；
  - 断言 1500 行取回、最终 `.chat-row` = 150、`renderMs < 200`、`document.querySelectorAll("*").length < 4000`、`.chat-feed` 内部可滚动；
  - 300 帧往返平滑滚动（覆盖整个滚动高度）取 rAF 间隔最大值，断言 `< 34ms`。
- 实测（多次运行，4× CPU / 390×844）：
  - `PERF_METRICS`：`rowsFetched=1500`、`rowCount=150`、`domNodes=1220`、`feedScrollHeight=14841`、`feedClientHeight=461`；
    - 首开渲染 `renderMs`：117.7 / 122.9 / 143–154 ms（均 < 200 ms）；
    - 单独记录：解析 `parseMs` 136–152 ms、网络/Response `networkFetchMs` 83–108 ms；
  - `PERF_SCROLL_MAX_FRAME_MS`：33.3–33.4 ms（多次运行均 < 34 ms；4× 降速下约等于 2 个 vsync 间隔）。
- 说明：perf 测试关闭 Playwright trace/video/screenshot，避免 snapshotter 遍历 DOM 干扰渲染计时。

## 5.5 web 单测与构建

- `cd web && bun run test:unit`：6 files / **118 passed**（新增 incremental reduce 3 例）。
- `cd web && bun run build`：通过；`dist/assets/index-Damt04cb.css` 94.96 kB（gzip 13.63 kB），`index-ouNsN6FU.js` 473.69 kB（gzip 93.13 kB，map 901.79 kB）；PWA generateSW precache 5 entries / 556.68 KiB；仅余既有 LaunchPage/ApprovalModal a11y 与 SessionDetail 未用输出 props 告警（`.detail-actions .m-hide` 已删）。
- `cd web && ./node_modules/.bin/playwright test --project=desktop`：**64 passed**（2.8m；含 refresh-paged 1、refresh-perf 1）。
- `python3 .aiws/tools/requirements_contract.py validate`：OK。
