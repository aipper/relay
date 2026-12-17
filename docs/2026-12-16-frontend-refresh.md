# Frontend plan — relay web (PWA) 视觉与信息密度重做

> Date: 2026-12-16 · 已绑定 change `pwa-refresh`（分支 `change/pwa-refresh`）
> Status: **已吸收进 `.aiws/plan/2026-12-17_00-30-00-pwa-refresh.md` 的 `## Frontend plan`（9 卡 + 卡 10 项目轴 + 卡 11 渲染性能 = 11 卡，2026-12-17 冻结）；本文保留为实测原始草案**
> 参照系（本 session 已精读）：stablyai/orca `docs/site`、pingdotgg/t3code `docs/internals`、getpaseo/paseo `docs/timeline-sync.md` + `docs/glossary.md`
> 截图证据：`/home/ab/relay-shots/{desktop,tablet,mobile}-*.png`（1440/768/390，共 18 张，2026-12-16 实测）

## Problem（实测坐实，不是印象）

实测方式：`web/dist` 构建产物 + 一次性 mock 后端（`http://127.0.0.1:4174`，14 条 run / 3 host / 8 项目，
含 running、awaiting_input、awaiting_input 带 questions、exited、awaiting_approval），
Playwright 1.61 无头 Chromium，`page.evaluate` 取真实计算样式与盒模型。原始指标见「实测补充」。

1. **详情态整页溢出视口**：1440×960 下 `.sessions-layout` 高 **1632px**；`.sessions-main` 自己是
   `height: calc(100dvh - 60px - 72px …)`（viewport-bound），而 `.sessions-sidebar` 列表无高度上限（1442px）
   → 两列不等高，整页出现第二条滚动，**输入框（输入消息…）落在 y≈1010，视口外**，被 bottom nav 压住。
2. **概览态无信息**：未选中会话时 `grid-template-columns: 1fr`，列表独占 1408px；行内容只有
   `13px 标题 + 11px 工具·路径·时间 + 一个 ›`，右侧 **~600px 空白**；14 条 run 首屏只装得下 10 行。
3. **双品牌 + 双搜索框**：外层 topbar `Relay`，`SessionList` 内层又渲染 `sl-appbar` = `CodeRemote` + `Agent Live` + `↻`；
   同时存在两个搜索框：`搜索会话（标题/项目/host）`（宽屏专用，移动端隐藏）与 `Search sessions, repos, tools…`（列表内，中英混排）。
4. **状态是"色点"而不是"状态"**：`.sl-row-status` 实测不存在（返回 null），运行中/等待输入/已结束只有 8px 圆点
   （绿/灰/深灰），只有 `待审批` 例外地是橙色文字 → 同一种信息两套表达；灰点（已结束）在浅色下最弱。
5. **审批有 4 个入口**：context bar 的 `审批` 按钮、transcript 内嵌审批块、粘滞条（`本会话…` + `同意/拒绝/中止运行`）、
   `ApprovalModal`（`取消/同意/拒绝/中止运行`）。模态卡 550×216，四个按钮**全是深绿实心**，无主次；
   `EXEC` 徽章是内部术语；**Esc 不关闭模态**（实测 `MODAL_ESCAPE_CLOSES false`，点遮罩可关）。
6. **tab 条空转**：`SessionDetail` 只渲染一个 `role="tab"`＝`事件`，右侧孤零零一个 `刷新`，占 ~60px 灰带。
7. **provider 原始行被当成助手消息**：`tool_call bash {"command":"cargo test -p hostd spool"}`、
   `tool_result bash ok=true 4 passed in 1.2s` 以气泡正文渲染，无角色/类型区分、无折叠，时间戳裸放在气泡之间。
8. **移动端上下文/宿主信息消失**：390 详情态 context bar（`tool/run/cwd` 三枚 pill）与 `上下文` 计量条不可见，
   header 只剩 `返回/中断/停止` → 手机上看不出这条 run 在哪台机器、哪个目录。
9. **bottom nav 在桌面也渲染**（55px 全宽），桌面既无顶部 tabbar 也无关闭入口。

## 保留（不动）

浅色 token 家族本身、语义 `--success/--warn/--danger` 与 `data-kind` 约定、行内块流（BashBlock/ApprovalBlock）、
`[已截断]` 显式截断标记、spool/replay 数据形状、`上下文` 计量条（只是要把它从"消息条数估算"升级为真 usage）。

## Tokens（冻结）

```css
/* type */
--font-display: 500 13px/1.25 var(--font-ui);   /* 页面/行标题 */
--font-body:    400 14px/1.55 var(--font-ui);   /* 正文、输入 */
--font-meta:    400 12px/1.45 var(--font-mono); /* 时间·host·run·cwd（原 11px，实测偏小） */
--font-label:   600 11px/1.3 var(--font-ui);    /* 分组头，letter-spacing .05em */

/* spacing（4px 基数）*/
--s-1: 4px; --s-2: 8px; --s-3: 12px; --s-4: 16px; --s-5: 24px; --s-6: 32px; --s-8: 48px;

/* density */
--row-h: 56px; --row-pad: 10px 12px; --feed-gap: 10px; --block-gap: 8px; --pane-max: 72ch;

/* layout rail（实测：未选中时列表吃满 1408px）*/
--rail-list: 400px; --rail-detail: minmax(0, 1fr); /* 概览态也两列 */

/* radius / elevation */
--r-sm: 6px; --r-md: 10px; --r-pill: 999px;
--elev-flat: none; --elev-card: 0 1px 2px rgb(21 43 33 / .10); --elev-pop: 0 10px 30px rgb(21 43 33 / .20);
```

**对比度实测（不需改，别顺手"加深"）**：`#14201A` on `#F7F9F8` = **15.9:1**；`#5A6F63` on `#F7F9F8` = **5.11:1**；
on 白卡 = 5.40:1，均过 AA。问题在字号与信息架构，不在颜色。

**删除**：`web/src/app.css` 内联 13 条 `@keyframes` + `--transition-fast/base/slow` + 各组件 `svelte-1h8243g` 级散落动画；
只留 `--t-fast: 120ms`、`--t-base: 180ms`，动效仅限 `opacity/transform`，并加 `prefers-reduced-motion` 总开关。

## States（冻结）

- 会话状态用**文字 + 形状 + 颜色**三通道，不再只靠圆点：`运行中` / `等待输入` / `待审批` / `已结束` / `离线`。
  统一为 `.run-state[data-state]`（11px 胶囊，实测行内 `statusText` 目前为空）。
- 选中态：左侧 2px accent rail + 1px border（实测现在只有一圈 1px 绿框，浅底几乎看不见）。
- 空态：一句 `还没有会话` + 一个动作；错误态：`主机离线` / `会话已结束` / `没有权限` 分开写。
- 禁用态一律 55% 不透明 + 去饱和，不用灰底白字（实测 `已停止` 与 `停止` 目前区分不足）。

## Design decisions（6 张卡）

### 卡 1 首屏列表密度
1440 概览首屏可见 run 数。
- `grid-template-columns: var(--rail-list) var(--rail-detail)`，**概览态也两列**（右列放状态摘要，不再是空白）。
- 行内三列对齐：标题（13px，`cwd` basename）/ 状态胶囊（11px）/ meta（12px：`host · tool · 3分钟前`）。
  实测行 meta 是 `opencode · /home/ab/code/relay · 3分钟前`（路径吃掉整行）→ 完整 cwd 移到详情。
- 行不再 `max-width:100%` 满铺：`.sl-rows` 上限 400px（实测 `rowW` 1408）。

### 卡 2 概览右栏
1440/768 概览态右列显示什么（实测为 178px 高的 `选择一个会话来查看详情`）。
- 上：`14 总会话 / 5 活跃 / 2 在线 · 3 主机` 改成 4 枚统计卡（实测现在是一条 1408px 宽的横条 + 一句文字）。
- 下：`待你处理` 清单（审批 / 等待输入），空则整块不渲染（实测 `待办` 面板被推到 y≈1130，永远看不见）。

### 卡 3 详情上下文条 + transcript
选中 run 后首屏可见多少条会话、多少条控制信息。
- 上下文条常驻（桌面 + 移动都要有）：`host · cwd · run · tool`，12px（实测 390 下整条被隐藏）。
- transcript 单列 `--pane-max: 72ch`，居中，左右留白，气泡不再 450px 宽吊在 1056px pane 里。
- **布局骨架**：整页 `height: 100dvh` 定死，两列各自 `min-height: 0` 内部滚动，composer 固定在列尾；
  禁止出现第二条页面滚动（实测 `.sessions-layout` 1632 > 视口 960）。
- 时间戳收进气泡 meta 行（实测裸时间戳 + ~40px 间距，4 条消息吃掉 570px）。

### 卡 4 审批与输入卡（最高优先）
一次审批从"看见"到"落点"的步数（实测 4 入口）。
- 决策面只留两处：粘滞条（列表内快速批/拒）+ 模态（需要看参数时）。删除 context bar 的 `审批` 按钮入口（改为跳转粘滞条）。
- 按钮层级：**一个** primary（`同意`，accent 实心）、`拒绝` outline、`中止运行` danger-outline、`取消` ghost。
- `EXEC` → `执行`；参数区用等宽 + 折叠；**Esc 关闭**、遮罩点击关闭、焦点收进卡内（实测 Esc 无效）。

### 卡 5 事件流与类型徽章
100 条事件里 provider 原始行、工具调用、审批请求、用户输入一眼可辨。
- 统一徽章词表（借 paseo glossary 的"一个概念一个词"纪律）：`用户输入` / `助手` / `工具调用` / `工具结果` / `审批` / `系统`。
  实测现状是 `tool codex` / `op bash` / `EXEC` 混排，且 `tool_call …{}` 直接当正文。
- 工具结果默认折叠成一行（`bash ok=true 4 passed in 1.2s`），点开看全文——对应 paseo「一条 lifecycle 是一个 projected item」。

### 卡 6 密度与留白
1440 详情留白比例、composer 到列表的净间距。
- 桌面 composer 净间距 ≥ 24px（实测被 55px bottom nav 挤压，且落在视口外）。
- 桌面（≥1024）不渲染 bottom nav：三枚按钮移入 topbar 右侧；bottom nav 只留 ≤768。
- 页面 padding 从 `60px 16px 72px` 收到 `--s-4/--s-6` 体系（实测值）。

## 实测补充（3 张新卡，2026-12-16 实测后追加）

### 卡 7 品牌与搜索去重
删除 `SessionList` 内层 `sl-appbar`（`CodeRemote` + `Agent Live` + 独立 `↻`），只保留 `TopBar` 一处品牌与连接状态；
搜索框合并成一个，占位符统一中文（`搜索会话（标题 / 项目 / host）`），移动端不再隐藏。

### 卡 8 移动端上下文常驻
390 详情态必须显示 `host · cwd`（可折成一行 11px）与 `上下文` 计量；
多主机产品的前提是"在任何宽度都能看出这条 run 在哪台机器"（t3code：执行留在拥有 workspace 的环境，客户端不得替换自己的文件系统/凭据）。

### 卡 9 tab 条要么补齐要么删除
`SessionDetail` 现在只渲染一个 `事件` tab + 一个 `刷新`（60px 灰带）。补齐成 `事件 / 终端 / 文件 / 审批`，
或删掉 tab 条把 `刷新` 收进上下文条右侧。不允许只有一个 tab 的 tab 条。

## 顺序（不可乱）

1. 卡 4 审批（决策面唯一 + 按钮层级 + Esc）——风险最高、用户影响最大。
2. 卡 7 品牌/搜索去重 —— 纯删除，先做能立刻减少一屏噪声。
3. 布局骨架（卡 3 的定高 + 单滚动）+ 卡 1 行密度 —— 骨架先立，否则密度改动会被溢出抵消。
4. 卡 5 类型徽章 —— 需要先把 block 类型收敛成词表（与 `docs/protocol.md` 的事件类型对齐，不动协议）。
5. 卡 2 概览右栏。
6. 卡 3 其余（单列 transcript、时间戳收纳）+ 卡 6 留白/nav + 卡 9 tab。
7. Token 收敛 + 动画删除（最后一步：前面几张卡会改样式，先收敛会返工）。

## 绑定（先决定再动手）

当前分支已是 `change/pwa-piweb-batch2`（proposal：PWA 对齐 pi-web 侧栏 + 模型切换，`Req_ID: WEB-078`）。
本计划与它重叠但不等价（本计划是视觉/密度/审批决策面）。两个选项，必须先选一个：
- A：并入 `pwa-piweb-batch2`（若其 scope 已含侧栏与状态展示）。
- B：`aiws change create` 新开一个 change（建议 `pwa-density-and-approval`），把卡 1–9 写进 scope。
另外：`.aiws/core` 在当前工作树不存在，`aiws status` 报 `LEGACY_SURFACE .aiws/journal`，
写入前需先确认 canonical surface（见「环境告警」）。

## Acceptance（逐条对照截图）

- [ ] 1440/768/390 各留 `overview / detail / approval / awaiting-input / settings` 五态截图，逐条对照本文件
- [ ] 1440 详情态**整页无第二条滚动**：`document.scrollingElement.scrollHeight <= innerHeight`（实测 1632 > 960）
- [ ] composer 在 1440/768/390 首屏可见（实测 1440 下 y≈1010）
- [ ] 概览态首屏可见 run ≥ 12（实测 10，行高 68px）
- [ ] 审批决策入口 ≤ 2 处（实测 4）；模态内 primary 唯一；Esc 可关（实测 false）
- [ ] 品牌出现次数 == 1（实测 2：Relay + CodeRemote），搜索框 == 1（实测 2）
- [ ] 状态在 390 详情态可读（host/cwd 可见，实测隐藏）
- [ ] 每个状态同时有文字与非颜色线索（实测 3 种状态只有色点）
- [ ] 无 11px 以下的长句 meta（实测 11px）；对比度保持 ≥ 4.5（实测 5.11）

## 环境告警（写给自己，下个 session 必读）

- 本文件**第一次写入后被外部进程删除**（`docs/` 目录 mtime 仍为 9月21日，文件不存在），已第二次重写。
  同一目录里有另一个活跃 agent 会话：tmux `pi-relay-1972`（`pi`，已运行 4h10m，cwd 同为 `/home/ab/code/relay`）。
  动文件前先确认谁是当前 driver，避免两个 agent 互相覆盖。
- 当前工作树有 **247 个 tracked 文件被删除**（全部在 `.opencode/skills`、`.opencode/command(s)`、`.pi/skills`、`.pi/extensions`），
  源码目录完好（`git ls-files web/src` 45 个文件，`web/src` 实体存在）。这不是本 session 造成的，但提交前需处理。
