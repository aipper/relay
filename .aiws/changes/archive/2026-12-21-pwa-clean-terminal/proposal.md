# Change Proposal: pwa-clean-terminal

> Title: PWA 会话终端干净化（对齐 opencode TUI 观感）
>
> Created: 2026-09-18T03:40:49Z

## Bindings

- Change_ID: pwa-clean-terminal
- Req_ID: WEB-061
- Req_ID补充: WEB-040
- Problem_ID: PROB-001
- Contract_Row: Req_ID=WEB-061;Problem_ID=PROB-001
- Plan_File: .aiws/plan/2026-09-18_11-15-00-pwa-clean-terminal.md
- Evidence_Path(s): .aiws/changes/pwa-clean-terminal/evidence/

## 目标与非目标

**目标：**
- PWA 会话视图不再出现原始 PTY 刷屏（重复 shell prompt、转义序列残留、spinner/progress 重绘堆积），观感接近直接用 opencode TUI 对话
- 空闲会话的 prompt 心跳重绘被折叠/抑制，不再逐行堆积
- 事件（卡片）视图默认不被非重要 `run.output` 淹没（对齐 WEB-061 structured-first）

**非目标：**
- 不改 hostd/server 传输与落盘（`run.output` 原始 chunk 照常持久化，3 天 retention 不变）
- 不把前端换成完整 xterm 全仿真（除非定位证明 sanitize 路线修不好）
- 不做视觉重设计，只做输出干净化

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = WEB-061（补充 WEB-040）
- 问题修复：`Problem_ID` = PROB-001（ws-dev 阶段新建行并双向引用 WEB-061）

> 备注：若“问题阻塞需求”，两边都要在各自 CSV 的 `Notes` 字段互相引用对方 ID。

## 现状与问题

- 现状：hostd 以 80x24 PTY 抓 opencode 输出，`run.output.text` 为原始 chunk（含 ESC、`\r`、重绘）经 server 5ms coalescer 原样推给 PWA；前端仅 `sanitizeTerminalOutput` + `applyTerminalEdits` + `truncateTail 200k`（`web/src/lib/stores/utils.ts`、`relay-store.svelte.ts`），事件视图靠 `reduce.ts` 的 `isImportantRunOutput` 过滤。
- 痛点（2026-09-18 实战）：opencode 分析会话跑完变空闲 shell 后，会话视图刷出约 10 行重复 starship prompt（`relay-run-6f2b3d74-… inux 2026-09-18 10:59` 反复出现）；TUI 运行期转义序列残留也曾出现。证据：`.aiws/tmp/bkmarks-pwa-fieldtest-2026-09-18.md`。
- 初判根因（待 ws-dev 实证）：空闲 prompt 每次重绘以 `\r\n<全文prompt>` 或独立 chunk 到达，`applyTerminalEdits` 只折叠行内 `\r`，且若 sanitize 先把 `\r\n` 归一化为 `\n`，跨 chunk 的 `\r` 语义丢失，导致相同 prompt 行无限追加。

## 方案概述（What changes）

- `web/src/lib/stores/utils.ts`：增强重绘折叠——跨 chunk `\r` 处理、连续相同行去重折叠、空闲 prompt 心跳抑制；补 vitest 单测。
- `web/src/lib/stores/relay-store.svelte.ts`：调整 sanitize→applyTerminalEdits 调用顺序/合并策略，保证 `\r` 语义不丢失（以实证为准，不预设）。
- `web/src/lib/blocks/reduce.ts`：事件视图默认隐藏非重要 `run.output`（对齐 WEB-061），终端 tab 保留完整输出。
- 不碰 `server/`、`hostd/`、`protocol/`（frontend-logic，见 plan）。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `web/src/lib/stores/utils.ts`、`web/src/lib/stores/relay-store.svelte.ts`、`web/src/lib/blocks/reduce.ts`、可能 `web/src/lib/components/OutputView.svelte`
  - 新增 `web/` vitest spec（prompt 重绘折叠、TUI 序列、跨 chunk `\r`）
- 可能影响的外部接口/使用方：
  - 无 API/schema 变更；仅 PWA 渲染行为变化

## 风险与回滚

- 风险：
  - 过度过滤洗掉有用输出 → 用单测锁定正常输出用例（opencode 正常文本、tool.call 回显、错误输出必须保留）
  - PWA 缓存导致验证时看到 stale 前端 → 验证前 hard refresh / 无痕窗口
- 回滚方案（必须可执行）：
  - `git checkout change/pwa-clean-terminal -- web/` 或整分支放弃；`git stash list` 中 `pre-change pwa-clean-terminal session byproducts` 可恢复之前副产物

## 验证计划（必须可复现）

> 从 `AI_WORKSPACE.md` 选择最贴近本变更的验证入口，写成可直接复制执行的命令。

- 命令：
  - `cd web && bun run build`（期望：构建成功）
  - `cd web && bun run test:u`（若存在；期望：新增单测 + 存量全过）
  - 后端健康：`curl --noproxy "*" http://127.0.0.1:8787/health`（期望：OK；若改动仅前端且后端未动，可复用已运行实例）
  - `cd web && ./node_modules/.bin/playwright test tests/e2e/interaction.spec.ts tests/e2e/app.spec.ts`（期望：通过；frontend-logic 必须浏览器级验证）
- 期望结果：
  - 空闲会话 prompt 不再堆积；TUI 序列无残留；事件视图干净；构建/单测/E2E 全过

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：不需要（WEB-061/WEB-040 已覆盖）
- `requirements/CHANGELOG.md`：不需要
- `requirements/requirements-issues.csv`：不需要（实为 `.aiws/requirements/requirements-issues.csv`， stavu TODO→验证后可更新）
- `issues/problem-issues.csv`：需要（实为 `.aiws/issues/problem-issues.csv`，ws-dev 新建 PROB-001 行并与 WEB-061 双向引用）
- 证据落盘（`.aiws/changes/pwa-clean-terminal/evidence/`）：复现样本、验证报告、validate 记录
