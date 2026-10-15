# QUALITY 审查报告 — change/pwa-redesign-batch1（HEAD 44b9faa，只读）

- 审查类型：QUALITY（行为回归 / 测试覆盖 / 实现质量）
- 分支：`change/pwa-redesign-batch1`，HEAD 44b9faa（与 main 同点，已 git 核实）
- 需求：Req WEB-077（pure-ui 第一批）
- 方式：只读（未编辑源码、未执行 build/test/playwright、未切换分支）

## (a) 范围符合性（纯 UI 声明 vs 实际 diff）

**前置确认**：`git diff --stat HEAD -- web/src/lib/stores web/src/lib/blocks` → **空** ✅；分支 `change/pwa-redesign-batch1`；`main..HEAD` / `HEAD..main` 均为空（与证据"与 main 同点"一致）。11 个代码/测试文件全部改动，无计划外源码文件入库（Stitch 生成物未入库 ✅）。

- [Info] **QUALITY** — `web/src/app.css`、`PageShell.svelte`、`ChatFeed.svelte`：diff 纯 CSS（token 重写 + 媒体查询），无模板/脚本改动。ChatFeed 的 diff 从 `<style>` 段开始（ChatFeed.svelte:99 起），脚本与事件回调零变化。✅
- [Warning] **QUALITY** — 范围小幅超出 plan/proposal 声明：plan（`.aiws/plan/2026-09-22_12-05-00-pwa-redesign-batch1.md:23-37`）声明改 app.css + 4 组件 + index.html 注入脚本；实际还改了 `SessionDetail.svelte`（约 +200 行）、`PageShell.svelte`、3 个 e2e spec。这些是 class 重命名（session-item→sl-row 等）与布局包裹（`chat-tab-layout` div）的连带必要修改，可接受，但属于**未声明的 scope 扩张**，建议在 proposal/tasks 中补记。
- [Warning] **QUALITY** — "纯表现层" 大体成立但不严格：存在三处新运行时逻辑（均不触 store/协议/回调签名）：
  1. `web/index.html:8-24` 新增首屏 theme 注入 inline script（plan:33 已声明 ✅，但它是新 JS 行为，非纯 CSS）；
  2. `ChatInput.svelte:160-166` 新增 `insertSlash()`（点击 `/` 按钮插入斜杠命令并 focus）——纯 UI 便利功能，无外部影响；
  3. `BlocksRenderer.svelte:94-104` 新增 `{:else if b.kind === "thinking" || b.kind === "reasoning" || (b.text || "").startsWith("Thought for")}` 渲染分支 + `BlocksRenderer.svelte:26-31` 新增 `ok` 未定义时的 "… running" 分支——**模板逻辑变化**，改变了特定 block 的渲染输出。
- [Info] **QUALITY** — 回调/props 签名核对：SessionList 的 `onSelectSession/onRefresh/toggleHostGroup/toggleProject`、ChatInput 的 `onSendChatInput/onOpenInputModal` 与 disabled 条件（`!selectedRunId || status !== "connected" || !localText.trim()`）逐字未变 ✅；SessionDetail 对 ChatInput 的传参集合不变 ✅。

## (b) 3 个 e2e spec diff 审查

- [Info] **REGRESSION** — `dead-session.spec.ts`：仅 selector 适配（`button`+`/^relay /`→`button.sl-row`+`"relay"`；`.session-item[data-stale]`→`.sl-row[data-stale]`），banner 文案断言（"会话已结束"）、`dead-session-new` 点击、发送前确认流程**全部保留**，无弱化 ✅。
- [Info] **REGRESSION** — `session-switch.spec.ts`：`"切换"`→`"+ New Session"` 为纯 copy 适配（SessionList.svelte 新按钮文案），3 个测试结构与后续 `.session-item`（SessionSelector 内部，该组件未改）断言不变 ✅。测试名仍叫"显示切换按钮"，略滞后但无害。
- [Warning] **REGRESSION** — `app.spec.ts` 两处轻微弱化：
  1. `app.spec.ts:52`（会话详情 beforeEach）：`filter({hasText: /^relay /})` → `page.locator('button.sl-row').first()` —— **丢失了目标会话的名称过滤**，改为依赖 fixture 排序点击第一行；若列表排序变化会静默打开错误会话。
  2. `app.spec.ts:59`：`getByText("tool.call fs.read")` → `getByText(/fs\.read/).first()` —— 未锚定前缀，任意含 fs.read 的元素即可通过。
  3. `app.spec.ts:31-32`：`"运行中"/"已结束"` 文本断言 → `.sl-dot[data-kind=...]` 可见性断言——属性值仍由 store 状态决定，等价性成立，但**不再校验状态的可读文本**（与下面 a11y 问题叠加）。
  其余（`exact: true` 的 "relay"/"web"、`button.sl-row` 过滤）为合理适配，非弱化。无 skip/删除断言 ✅。
- [Info] **QUALITY** — 未改动的 6 个 spec（auth/interaction/responsive/session-fork/session-new/sessions）grep 确认不引用被删的 "刷新"/"更多" 按钮文本或 `.session-item` 列表类，与 37 passed 自洽 ✅。

## (c) 证据可信度（evidence/verify-2026-10-02.md）

- [Info] **QUALITY** — 证据路径实为 `.aiws/changes/pwa-redesign-batch1/evidence/verify-2026-10-02.md`（非仓库根 `evidence/`）。四门禁命令与 `web/package.json` scripts 逐一核对：`test:unit` = `vitest run` ✅、`build` = `vite build` ✅、`test:e2e` = `playwright test` ✅；desktop 用 `bunx playwright test --project=desktop` 并**如实披露**"仓库无 desktop 专用脚本" ✅。
- [Info] **QUALITY** — 单测"5 文件"与实际 5 个 `*.test.ts`（utils/clean-terminal/utils-extra/reconcile/reduce）吻合 ✅；105 数字无法离线复算（未被允许重跑），但与 5 文件规模相称，标称可信。"HEAD 与 main 同点"已用 git 独立核实 ✅。
- [Info] **QUALITY** — e2e 计数小瑕疵：实际 `test("` 计数 app=8，证据分项写 app 7，分项求和 36 ≠ 总数 37（总数 37 与实际 37 吻合，分项是笔误）。无实质影响。
- [Warning] **REGRESSION** — 证据仅覆盖 **desktop** project；playwright.config.ts 定义了 tablet/mobile 项目，而本批改动**以 ≤767px 移动端为主**（SessionDetail/ChatFeed/ChatInput/PageShell 全部是 mobile 媒体查询）。mobile/tablet 自动化未跑，plan 3.2 的"用户真机走查"也尚无证据落盘；`tasks.md` 全部复选框仍未勾选。移动侧目前基本靠人眼，是最大验证缺口。

## (d) WEB-077 边界条件与未测风险

- [Warning] **QUALITY** — **状态 kind 词表错配**：`statusLabel`（`relay-store.svelte.ts:1015-1023`，只读确认）返回 `running/warning/error/done/stale`；而 `SessionList.svelte` 的 `.sl-dot` CSS 写的是 `awaiting`/`awaiting_approval`/`exited`/`dead`——**永远匹配不到**。后果：待审批/待输入（warning）与错误（error）的圆点全部落回默认灰色 `#6b7280`，与 done/stale 无差别；"amber 待审批点"的样式意图实际未生效。CSS 是死规则，颜色编码较旧 UI（红/绿/橙 pill）明显退化。
- [Warning] **REGRESSION** — **列表状态文本丢失**：旧行内始终渲染 `.session-status` 文本 pill；新行只有 `aria-hidden="true"` + `title={st.label}` 的圆点（SessionList sessionCard），非 awaiting 行的"运行中/已结束/已结束(死因)/待输入"文本全部消失：
  1. 屏幕阅读器无法感知会话状态（title 在 aria-hidden 上不朗读）——a11y 回退；
  2. WEB-076 的死会话原因（`deadReasonText`）在列表中降级为 hover tooltip；dead-session spec 只查 `data-stale`，此退化无测试兜底；
  3. `awaiting_input`（待输入）行既非 `awaiting_approval` 不显示 sl-await 文本，圆点又是灰色——状态在列表中完全不可辨。
- [Warning] **REGRESSION** — **信息删除**：旧 host 分组头的在线点（`g.online`）与 `host-last-seen`（最后活跃时间）在新 SessionList 头部中被整体移除，`data-online` 现仅剩 SessionDetail 详情页使用。分组头只剩名称+计数+折叠箭头。若是有意为之应记入 proposal；现为未声明的功能性显示回退。
- [Info] **QUALITY** — `BlocksRenderer.svelte:26-31`：`ok === undefined` 时显示 "… running"——若某类 tool_pair 永不回填 `ok`，会永久显示 running；原行为是不显示标签。属展示正确性风险，无单测覆盖 renderer。
- [Info] **QUALITY** — 未测面：light 主题路径（`data-theme=light`）、`insertSlash` 按钮、thinking 折叠分支、SessionDetail 移动端 `!important` 布局、会话列表空态在新 sl-* 结构下的表现——单测只覆盖 stores/blocks reducer，e2e 只覆盖 desktop 主流程，以上均无自动化。

## (e) playwright-report/index.html 生成物问题

- [Warning] **QUALITY** — `web/playwright-report/index.html` **被 git 跟踪且未进 .gitignore**（根 `.gitignore` 与 `web/.gitignore` 均无 playwright 条目），每次 `playwright test` 都会重写；本次 diff 是一行内嵌 base64 ZIP 的整报告（约 567KB），噪音极大、不可 review、且把本机测试痕迹固化进历史。证据文件已察觉（verify:14）并建议 finish 前 `git checkout HEAD --` 恢复——**这是权宜之计**。
  **建议处理**（顺序）：1) `.gitignore` 增加 `web/playwright-report/`、`web/test-results/`；2) `git rm -r --cached web/playwright-report`；3) 本 change 内先恢复该文件使 diff 干净，再在第二批或独立小变更中落 ignore+untrack。恢复步骤可回滚（该文件本就是生成物）。

## (f) 代码坏味道

- [Warning] **QUALITY** — **样式双写**：`BlocksRenderer.svelte:124+` 新增的整套 `.chat-row/.chat-bubble/.tool-card/.copy-btn` 样式与 `ChatFeed.svelte` 中 `:global()` 版本**逐段重复**（本轮两处同步改出来的同款 diff）。BlocksRenderer 若渲染在 ChatFeed DOM 内，Svelte 作用域选择器（`.chat-row.svelte-xxx`，0,2,0）会压过 `:global(.chat-row)`（0,1,0），两套规则并存，后续必然漂移。应二选一（保留 ChatFeed 的 :global 或提炼共享样式）。
- [Warning] **QUALITY** — **跨组件全局镇压**：`SessionDetail.svelte` 移动端媒体查询用 `:global(.page-content > .stats-strip)` 等 + `!important` 去隐藏 **SessionsPage/其余页面**的 chrome，并用 `:has()` 改别人的 padding（SessionDetail.svelte 尾部 media 段，注释自认是 hack）。加上 `height: calc(100dvh - 60px - 72px - …)` 硬编码 60/72 魔数——组件卸载即失效的设计使耦合脆弱（注释已说明动机，可接受但需在第二批收敛）。
- [Warning] **QUALITY** — **绕过 token 的硬编码色**：`SessionList.svelte` 内 `#22c55e`、`rgba(34,197,94,…)`、`#6b7280`、`.sl-new { color:#fff }` 直接写死，未走 `--accent/--success` 体系；`.sl-new:hover` 用 `--accent-bright`（dark 下 `#7ccba0` 浅绿）配 `#fff` 白字，**dark 主题 hover 对比度约 1.9:1，不达 WCAG**。`sl-dot`/`sl-online-dot` 同理。
- [Info] **QUALITY** — `index.html` 写 `relay.theme` 的读取端，但 `web/src` 中**没有任何写入端/设置项**（batch 2 才有）——当前是"只读未来键"，默认 auto 可接受，属轻度投机性设计。
- [Info] **QUALITY** — 文案/品牌不一致：新 chrome 用英文与 "CodeRemote" 品牌（`sl-brand`、"Agent Live"、"Search sessions…"、"+ New Session"），存量 UI 为中文且 `<title>` 为 relay；中英混排 + 品牌名分裂，建议第二批统一。
- [Info] **QUALITY** — `BlocksRenderer` thinking 分支用 `b.text.startsWith("Thought for")` 做内容嗅探派发——字符串启发式脆弱（本地化/文案变动即失效），后续应改用 block kind。

---

## 结论

**QUALITY PASS WITH NOTES**

无 Critical；逻辑层零改动已独立核实，e2e 调整总体是适配而非弱化，证据命令与 repo scripts 吻合、总数自洽。需在 finish 前/后处理的要点：① 修复 `.sl-dot` 死 kind 规则（warning/error 不应落灰）；② 处理 playwright-report 跟踪问题（至少本 change 恢复该文件）；③ 补记 SessionDetail/PageShell/3 specs 的 scope 扩张；④ 移动端验证缺口（补跑 mobile project 或落盘真机走查证据）；⑤ 状态文本 a11y 与 host last-seen/在线点移除属产品决策，需在 proposal 中显式确认而非默改。
