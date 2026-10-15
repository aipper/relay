# Change Proposal: pwa-redesign-batch1

> Title: pwa-redesign-batch1
>
> Created: 2026-09-22T04:00:02Z

## Bindings

- `Change_ID:` pwa-redesign-batch1
- `Req_ID:` WEB-077
- `Problem_ID:` none
- `Contract_Row:` WEB-077
- `Plan_File:` .aiws/plan/2026-09-22_12-05-00-pwa-redesign-batch1.md
- `Evidence_Path:` .aiws/changes/pwa-redesign-batch1/evidence/
- `Change_Type:` pure-ui
- `TestDB:` N/A

## 目标与非目标

**目标：**
- PWA 视觉重构第一批：会话列表（`SessionList.svelte`）+ 聊天区（`ChatFeed.svelte` + `BlocksRenderer.svelte`）+ 输入框（`ChatInput.svelte`），Stitch 出设计稿，Svelte 手工还原；深浅双 token，默认跟系统。

**非目标：**
- 逻辑层零改动：`web/src/lib/stores/*`、`web/src/lib/blocks/*` 只读不改。
- 不做弹窗/启动页/设置页（第二批）；死文件删除顺延第二批；Stitch 生成代码不入库；不碰 `server/`、`hostd/`。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = WEB-077
- 问题修复：`Problem_ID` = none

## 现状与问题

- PWA 功能稳定但视觉过时（默认白底黑字）；用户要求按 paseo（布局交互）+ pi-web（聊天模式）重构。intake：`.aiws/plan/2026-09-22_11-35-00-pwa-stitch-redesign.intake.md`。

## 方案概述（What changes）

- Stitch 建 project + design system（paseo 色板深浅两套）+ 3 屏生成。
- `web/src/app.css` 换 token（CSS 变量 + auto 跟系统首屏注入）。
- 3 个组件重写表现层，store 字段与事件回调保持原签名。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `web/src/app.css`、`web/src/lib/components/SessionList.svelte`、`ChatFeed.svelte`、`BlocksRenderer.svelte`、`ChatInput.svelte`
- 可能影响的外部接口/使用方：
  - 无（纯表现层；逻辑层只读 `relay-store.svelte.ts`、`blocks/types.ts` 确认消费字段）

## 风险与回滚

- 风险：
  - Stitch 设计偏离：在 Stitch 内回退版本，不污染 git。
  - 还原翻车：`git checkout` 对应文件恢复旧组件；逻辑层未动，测试即门禁。
- 回滚方案（必须可执行）：
  - `git checkout main -- web/src` 或整 change 废弃。

## 验证计划（必须可复现）

> 从 `AI_WORKSPACE.md` 选择最贴近本变更的验证入口，写成可直接复制执行的命令。

- 命令：
  - `cd web && bun run test:unit`（期望 105 passed）
  - `cd web && bun run build`（期望成功）
  - Playwright desktop 全量（期望零失败）
  - 用户手机装机走查（期望肉眼验收）
- 期望结果：
  - 上述全绿；逻辑层零 diff。

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：不需要（纯换皮，无行为/验收变更）。
- `requirements/CHANGELOG.md`：不需要。
- `requirements/requirements-issues.csv`：已追加 WEB-077（TODO→DONE 随 finish 翻）。
- `issues/problem-issues.csv`：不需要。
- 证据落盘（`.aiws/changes/pwa-redesign-batch1/evidence/`）：Stitch 导出、verify 报告。

## Scope 补录 (2026-10-02)

> 由 spec/quality 双审查发现实际改动集大于上文"影响范围"声明（`review/spec-review.md`、`review/quality-review.md` 均记为 Warning，无 Critical）。此处补录，全部归因 WEB-077，均为连带修改或纯表现层小增，**无 store/协议/回调签名改动**。

| 额外文件（原声明之外） | 改动性质 | 归因说明 |
|---|---|---|
| `web/src/lib/components/SessionDetail.svelte`（约 +200 行） | class 重命名 + 布局包裹（新增 `chat-tab-layout` div） | 配合新 `sl-*` 类名与聊天区布局的连带修改，逻辑与传参集合不变 |
| `web/src/lib/pages/PageShell.svelte`（+11） | 移动端 bottom-nav CSS 微调 | 新底部导航的连带样式适配 |
| `web/tests/e2e/app.spec.ts`、`dead-session.spec.ts`、`session-switch.spec.ts` | 选择器/文案断言适配新 DOM | "换皮不破测试"的必需适配（`.sl-row`、`.chat-feed`、`.sl-dot[data-kind]`、`+ New Session`），断言语义保留 |
| `web/src/lib/components/ChatInput.svelte`（新增 `insertSlash()`） | 新增 `/` 按钮，插入斜杠命令并 focus | 纯 UI 便利功能，无外部影响 |
| `web/src/lib/components/BlocksRenderer.svelte`（thinking/reasoning + ok-undefined 分支） | 新增渲染分支 | 模板逻辑变化，改变特定 block 渲染输出；未触 store/协议 |
| `web/index.html`（+18） | 首屏 theme 注入 inline script | plan 步骤 5 已声明的"auto 跟系统首屏注入脚本"，落点在 index.html 而非 app.css |

验证与审查证据已在盘：

- 四门禁（逻辑层零 diff / 单测 105 passed / 构建成功 / Playwright desktop 37 passed）见 `evidence/verify-2026-10-02.md`。
- spec 与 quality 审查见 `review/spec-review.md`、`review/quality-review.md`。
