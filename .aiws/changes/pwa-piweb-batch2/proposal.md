# Change Proposal: pwa-piweb-batch2

> Title: PWA 对齐 pi-web（侧栏整套 + 模型切换）
>
> Created: 2026-10-15T09:54:12Z

## Bindings

- `Change_ID:` pwa-piweb-batch2
- `Req_ID:` WEB-078（新建，侧栏对齐；待 `ws-req-change` 落盘）+ WEB-075（既有，模型切换）
- `Problem_ID:` none
- `Contract_Row:` WEB-078
- `Plan_File:` .aiws/plan/2026-10-15_17-45-00-pwa-piweb-batch2.md
- `Evidence_Path:` .aiws/changes/pwa-piweb-batch2/evidence/
- `Change_Type:` full-stack

## 目标与非目标

**目标：**
- 侧栏按 pi-web 重做：`Sessions | Files` 双 tab、host 分组折叠（带运行/待审批计数）、单行紧凑会话行、悬停/右键菜单（桌面）与底部弹层（手机）。
- 详情头部模型下拉：opencode 会话可切换默认模型（读既有 host info 模型列表；写回 host 本机 `opencode.json` 的 `model` 字段）。

**非目标：**
- 不做 skill 安装/管理；手机不改 key；不搬单机配置面（Provider/API Key/MCP/插件）。
- pi-web 与 Stitch 生成代码不入库；不改事件协议既有字段（只 additive 新增 RPC）。
- server 不落库任何密钥（本批无密钥字段）。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = WEB-078（新建）+ WEB-075（模型切换既有行）
- 问题修复：`Problem_ID` = none

## 现状与问题

- batch1（WEB-077）只换了 token 与三组件样式，布局仍是旧结构（统计条+工具条+列表）；用户对标 pi-web（`agegr/pi-web`，MIT）要求重做侧栏。
- 模型选择只在启动页，详情头部仅展示不可切（WEB-075 READY/TODO 未交付）。
- intake：`.aiws/plan/2026-10-15_17-30-00-pi-web-align.intake.md`（四题已冻结）。

## 方案概述（What changes）

- 参考 pi-web 源码（只读，冻结 commit/tag；重点 `SessionSidebar/SessionTree/SidebarMenu/ChatInput`），Svelte 手工还原侧栏三件套。
- hostd 新增 local API：写默认模型（回写本机 `opencode.json` 的 `model`）；serve 热生效先 spike，不行由 hostd 重拉 serve。
- server 新增 WS-RPC 透传（additive），PWA 详情头部模型下拉消费；e2e 选择器适配 + 新增模型用例。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `web/src/lib/components/SessionList.svelte`、`ToolsPanel.svelte`、`SessionDetail.svelte`、`PageShell.svelte`、`web/tests/e2e/*`
  - `hostd/src/`（模型读写 local API + 单测）、`server/src/`（WS-RPC 透传）、`docs/protocol.md`（additive 说明）
- 可能影响的外部接口/使用方：
  - 新增 WS-RPC（旧 client 忽略未知字段，保持兼容）；`opencode.json` 写操作仅改 `model` 字段。

## 风险与回滚

- 风险：
  - R1 pi-web 信息密度高，小屏照搬拥挤 → PWA 适配（沿 batch1 做法）。
  - R2 serve 改配置不热生效 → spike 先行，不行 hostd 重拉（已有拉起/重拉机制）。
  - R3 写坏用户 `opencode.json` → 写前备份 + 只改 `model` 字段 + 失败回滚文件。
- 回滚方案（必须可执行）：
  - 前端：`git checkout main -- web/src web/tests`。
  - 后端：`git checkout main -- hostd/src server/src`；`opencode.json` 从备份恢复。

## 验证计划（必须可复现）

- 命令：
  - `cd web && bun run test:unit`
  - `cd web && bun run build`
  - `cd web && bunx playwright test --project=desktop`
  - `cargo test -p relay-hostd`
  - `git diff --stat HEAD -- web/src/lib/stores web/src/lib/blocks`（模型透传行除外应为空）
- 期望结果：
  - 单测通过、构建成功、Playwright desktop 零失败、hostd 单测通过；真机走查转下批（intake F4）。

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：需要（新增 WEB-078 验收条款，走 `ws-req-change`）。
- `requirements/CHANGELOG.md`：需要（如需求新增，按流程记录）。
- `requirements/requirements-issues.csv`：需要（新增 WEB-078 行；交付后 WEB-078 + WEB-075 翻 DONE）。
- `issues/problem-issues.csv`：不需要。
- 证据落盘（`.aiws/changes/pwa-piweb-batch2/evidence/`）：pi-web 对照笔记、spike 报告、verify 报告。
