# Plan: pwa-workbench-layout

> Title: PWA 工作台式详情改版：右侧文件/Diff/终端/待办面板
>
> Created: 2026-12-21T03:08:18Z

## Bindings

- `Change_ID:` pwa-workbench-layout
- `Req_ID:` WEB-085
- `Problem_ID:` none
- `Contract_Row:` WEB-085
- `Plan_File:` .aiws/plan/2026-12-21_11-08-18-pwa-workbench-layout.md
- `Evidence_Path:` .aiws/changes/pwa-workbench-layout/evidence/
- `Change_Type:` frontend-redesign

## Goal

- 参考 Kettu Web 工作台思路，把详情页从「单列对话」升级为可折叠的「对话 + 右侧工作台」：右侧面板提供 文件 / Diff / 终端 / 待办 四个只读工具视图，统一信息层级与操作反馈，桌面 1440 默认展开，窄屏按抽屉打开。
- 复用现有 store 能力与协议（`fetchFile/searchFiles/fetchGitStatus/fetchGitDiff`、`selectedOutput`、`todos`），不新增后端接口。

## Non-goals

- 不新增后端/RPC/协议字段，不实现 Kettu 的 Pi 权限门禁、扩展 UI、Fork/子代理或真实终端写入；终端视图只复用既有 OutputView 的只读输出/搜索/粘贴输入能力。
- 不改变既有概览、侧栏宽度（1440 400px）、会话行 56px、顶栏/底栏导航与 store 逻辑；不引入新依赖或外部字体/图片。

## Scope

- `web/src/lib/components/WorkbenchPanel.svelte`
- `web/src/lib/components/SessionDetail.svelte`
- `web/src/lib/pages/SessionsPage.svelte`
- `web/src/lib/components/ChatFeed.svelte`
- `web/src/lib/components/TodoPanel.svelte`
- `web/src/lib/components/OutputView.svelte`
- `web/src/app.css`
- `web/tests/e2e/workbench.spec.ts`
- `REQUIREMENTS.md`
- `.aiws/requirements/`
- `.aiws/plan/`
- `.aiws/core/changes/pwa-workbench-layout/`
- `.aiws/changes/pwa-workbench-layout/`

## Plan

1. 冻结 full Frontend plan（9 字段），定义三栏布局、面板 tabs、抽屉断点与状态。
2. 新增 `WorkbenchPanel.svelte`：tabs 文件/Diff/终端/待办，复用既有 props/actions，统一空态、错误态、加载反馈；文件与搜索支持回车触发。
3. 改 `SessionDetail.svelte`：包一层 `.detail-workspace` 网格，左侧 `.chat-pane` 保留原头部/上下文/聊天/输入；右侧挂载 WorkbenchPanel；头部「工作台」按钮切换；≥1280 默认展开并持久化偏好，<1280 以带遮罩抽屉打开；Esc/遮罩/关闭按钮关闭。
4. 调整 `app.css`/`ChatFeed.svelte`：补工作台面板 token、滚动条与无障碍焦点；确保 1440 对话区仍可读、composer 首屏可见、无横向溢出。
5. 补 `tests/e2e/workbench.spec.ts`：1440 默认展开与四 tab 切换、文件/Diff/终端/待办可见、1024/390 抽屉开关与 Esc、桌面/移动端无横向溢出与 composer 首屏；保持既有测试通过。
6. 验证：unit/build、focused 与全量 Playwright、1440/1024/768/390 截图与对比度；记录 evidence/spec/quality review，提交并归档。

## Verify

- `cd web && bun run test:unit` → 期望全部通过。
- `cd web && bun run build` → 期望构建成功。
- `cd web && bunx playwright test tests/e2e/workbench.spec.ts tests/e2e/refresh-layout.spec.ts tests/e2e/refresh-overview.spec.ts tests/e2e/refresh-contrast.spec.ts tests/e2e/refresh-mobile.spec.ts tests/e2e/sidebar.spec.ts --project=desktop` → 期望全绿。
- `cd web && bunx playwright test --reporter=line` → 期望 0 failed。
- 1440/1024/768/390 截图：detail（工作台展开/收起、四 tab）并人工对照 Frontend plan。
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render` → 记录结论/SPA 壳限制。
- `python3 .aiws/tools/requirements_contract.py validate`、`python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → 期望退出码 0。

## Risks & Rollback

- 风险：三栏挤占 1440 对话区，或 `<1280` 抽屉影响既有布局/移动端 composer 首屏；用断点默认关闭 + 全量布局/mobile e2e + 截图验证。
- 风险：五态对比度门禁覆盖新增面板文字；使用既有双主题 token，无颜色/背景过渡。
- 风险：OutputView 在窄面板内横向溢出；面板内 `min-width: 0` + 滚动容器 + 1440/1024/390 溢出探针。
- 回滚：`git revert` 本 change 提交即可恢复单列详情；无协议/数据/依赖迁移。

## Evidence

- `.aiws/changes/pwa-workbench-layout/evidence/verify-2026-12-21.md`
- `.aiws/changes/pwa-workbench-layout/evidence/shots/`（1440/1024/768/390 detail + 四 tab）
- `.aiws/changes/pwa-workbench-layout/review/spec-review.md`
- `.aiws/changes/pwa-workbench-layout/review/quality-review.md`

## Frontend plan

**1. Subject and action**
- kind: software（relay PWA，面向在手机/桌面远程管理 AI coding run 的开发者）。主操作：在会话详情一个屏幕内切换查看「对话 / 文件 / Diff / 终端 / 待办」，不离开当前 run。

**2. Direction**
- 意图：把会话详情做成「安静的对话区 + 可折叠工具台」，用一条竖向分隔线和低对比面板承接工具信息，减少上下文条与聊天区之间的视觉噪声。
- 拒绝方向 A：把文件/Diff 做成新的全屏路由（会打断当前会话上下文与返回栈）；拒绝方向 B：Kettu 式多窗口分屏（超出当前单 run PWA 的协议与屏幕预算）。

**3. Skeleton**
- `detail-workspace`：桌面 1440 三栏（左 400 会话侧栏 | 中对话 | 右 360 工作台）；首屏看到对话标题 + 工作台文件树入口；场景：运行中/待审批/查看文件/查看 Diff；视觉类型：software panel；holds a moment：对话区保持完整阅读节奏。
- `chat-pane`：原 SessionDetail 头部/动作 + context-bar + pinned actions + ChatFeed + ChatInput，保持既有顺序与文案；新增头部「工作台」开关按钮（`aria-expanded` / `aria-controls`）。
- `workbench-pane`：顶部标题「工作台」+ 当前 cwd basename + 关闭按钮；下方 4 个 tab（文件/Diff/终端/待办）；面板内容独立滚动。
  - 文件 tab：路径输入 + 读取按钮；内容 `pre`；搜索输入 + 搜索按钮；匹配列表（路径:行:列 + 文本）；空态/错误态。
  - Diff tab：可填相对路径 + 「状态 / 差异」按钮；status/diff `pre`；错误提示。
  - 终端 tab：嵌入既有 OutputView（输出/搜索/暂停/复制/Ctrl+C/输入）。
  - 待办 tab：嵌入既有 TodoPanel（新增/勾选/删除/建议），tab 显示未完成数 badge。
- 抽屉态（<1280）：工作台变右侧覆盖抽屉（宽 min(360px, 88vw)）+ 半透明遮罩；关闭按钮/遮罩/Esc 关闭。

**4. Tokens**
- 沿用 `app.css` 既有双主题 token（light | dark）：`--bg` #edf3ef | #0b1310，`--surface` #ffffff | #101a15，`--surface-2` #e6efe9 | #17251e，`--border` rgba(20,38,28,.09) | rgba(255,255,255,.08)，`--accent` #20744a | #217a4f，`--text` #14201a | #e9f2ec，`--text-dim` #596b60 | #9eb3a6，`--danger` #c64f43 | #cf5f53，`--warning` #9a6a16 | #d9a441。
- 面板：背景 `color-mix(in srgb, var(--surface-2) 36%, var(--surface))`，边框 1px `var(--border)`，圆角 `--radius-md`(12px)；抽屉阴影 `--shadow-md`。
- 字体：继承系统无衬线 + 等宽栈；面板标题 13px/700；tab 12px/600；正文 12-13px；meta 11px。间距 4px 基数，面板 padding 12px，tab 高 34px。
- 按钮形状：10px 圆角，主按钮 accent，次按钮 surface-2 + border；高度 30-32px（移动端 tab/按钮 40px 触达）。

**5. States**
- hover：tab hover 背景 `--surface-2`，高度 34px 不变；工具按钮 hover 边框 accent，高度 32px 不变；匹配行 hover 背景 `--surface-2`，行高 32px±1。
- focus：所有按钮/输入/tab 统一 `:focus-visible` 2px `--accent` outline offset 2px；切 tab 后焦点保持在该 tab。
- disabled：未连接/未选 run/加载中 `opacity:.55; cursor:not-allowed; transform:none`；按钮高度不位移。
- loading：读取/搜索/状态/差异按钮文案在请求期间可保持原样（不新增 spinner），禁用防重复；面板显示既有错误/空态 `(empty)` / `(no matches)` 语义保留，中文空态「尚未读取」「暂无匹配」「暂无变更」。
- empty：文件未读取显示「输入路径后读取」；search 无匹配显示「暂无匹配」；Diff 无输出显示「暂无变更」；待办无项显示「暂无待办」。
- error：使用 `--danger` 文本 + `role="alert"`，与输入同宽换行；success：沿用既有读取结果/状态输出，无 toast 新增。
- 抽屉：打开时遮罩点击/Esc/关闭按钮均可关闭；关闭后焦点归还「工作台」开关按钮。

**6. Breakpoints**
- 1440：左 400px 侧栏 + 中间对话 + 右侧 360px 工作台（默认展开，可收起恢复单列）；面板与对话之间有 1px 分隔和 10px 间距；对话区 composer 首屏可见，无横向溢出。
- 1024：侧栏 clamp(300px,30vw,360px) + 对话；工作台默认收起，点「工作台」以右侧抽屉打开（不挤压对话）；topbar nav 可见。
- 768：侧栏 280px + 对话；工作台默认收起，抽屉打开；bottom nav 保留。
- 390：单列详情；工作台默认收起，点「工作台」从右侧滑出抽屉（88vw），遮罩覆盖；关闭后回到对话；composer 首屏可见，无横向溢出。

**7. Accessibility**
- 文字对比度 ≥4.5（含面板 tab、空态、错误态，五态 × 明暗由 `refresh-contrast` 兜底）；信息不只靠颜色（状态保留文字/图标）。
- tablist 使用 `role="tablist"` / `role="tab"` / `aria-selected` / `aria-controls` / `role="tabpanel"`；工作台开关 `aria-expanded` + `aria-controls`；抽屉 `aria-label="会话工作台"`；Esc 关闭并归还焦点。
- 无新图片；图标用内联 SVG `aria-hidden`；保留 `prefers-reduced-motion` 分支；新过渡仅 opacity/transform。

**8. Assets**
- 无图片/外链字体/新依赖；图标复用内联 SVG（文件/差异/终端/列表/关闭/面板切换）与现有 CSS 形状。

**9. Non-goals and freeze**
- 非目标：不改后端 RPC/协议/存储；不实现真实终端可写 PTY（沿用 OutputView）；不改概览/侧栏/登录/顶栏；不复制 Kettu AGPL 源码。
- 冻结：用户在本轮选择「工作台式改版」并授权按参考 Kettu 的右侧文件/Diff/终端侧栏入口实施；后续改结构需先修订本 plan 并重新冻结。
