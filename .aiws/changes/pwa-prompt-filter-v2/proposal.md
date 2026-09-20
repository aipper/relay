# Change Proposal: pwa-prompt-filter-v2

> Title: 事件视图prompt过滤v2：命中行中relay-run形态
>
> Created: 2026-09-20T03:32:52Z

- Change_ID: pwa-prompt-filter-v2
- Problem_ID: PROB-001
- Contract_Row: Problem_ID=PROB-001
- Plan_File: .aiws/plan/2026-09-20_11-40-00-pwa-prompt-filter-v2.md
- Evidence_Path(s): .aiws/changes/pwa-prompt-filter-v2/evidence/
- Change_Type: frontend-logic

## 目标与非目标

**目标：**
- PWA 事件视图不再显示 starship 空闲 prompt 行（含行中 `relay-run-<uuid>` 形态），用户在聊天框看不到 `relay-run-… inux …` 刷屏
- 终端视图行为不变；正常引用会话名的日志行不被误删

**非目标：**
- 不改 hostd PTY 采集与 server 事件口径；不改终端视图折叠逻辑

## 变更归因（强制二选一）

- 需求交付：无（纯问题修复收敛，不涉及新需求交付）
- 问题修复：`Problem_ID` = PROB-001

> 备注：若“问题阻塞需求”，两边都要在各自 CSV 的 `Notes` 字段互相引用对方 ID。

## 现状与问题

- v1（dc306d8）把 `relay-run-` 判定收紧为“行首 + 后接 in/on/字形”，但真实 starship prompt 行形如 `6f2b3d74-…  inux 11:28  relay-run-6f2b… inux 11:28 …`：不以 relay-run- 开头、字形在行中 → 漏判，聊天框继续刷屏（用户 2026-09-20 11:28 实报）
- web/dist 已包含 v1（构建产物确认有 stripPromptOnlyLines），排除“没部署”因素

## 方案概述（What changes）

- `web/src/lib/stores/utils.ts`：`isPromptLike` 新增一条——行内含 `relay-run-<uuid>`（uuid 形态 `[0-9a-f-]{8,}`）且同时含提示符字形（❯/➜/›，位置不限）或日期时间形态（`\d{4}-\d{2}-\d{2} \d{2}:\d{2}`）即判 prompt；纯文本引用（如 `connecting to relay-run-6f2b3d74 host`）因无字形/时间而不命中，F-1 约束保持
- 补单测：真实 prompt 行被滤、纯引用行保留、原有用例全过
- `cd web && bun run test:unit && bun run build`

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `web/src/lib/stores/utils.ts`（isPromptLike + 单测）、`web/src/lib/stores/clean-terminal.test.ts`
- 可能影响的外部接口/使用方：
  - 无；仅 PWA 事件视图渲染过滤

## 风险与回滚

- 风险：
  - 含时间戳的正常日志行若恰好引用 relay-run-uuid 可能被误滤；已由 reduce 内 `isImportantRunOutput` 整帧保护 + 字形/时间双条件收窄，残余风险低
- 回滚方案（必须可执行）：
  - `git revert` 本 change 提交并重跑 `cd web && bun run build`

## 验证计划（必须可复现）

> 从 `AI_WORKSPACE.md` 选择最贴近本变更的验证入口，写成可直接复制执行的命令。

- 命令：
  - `cd web && bun run test:unit`（新增用例覆盖真实 prompt 行/纯引用行）
  - `cd web && bun run build`
- 期望结果：
  - 单测全过；build 成功，dist 含新规则

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：不需要（PROB-001 验收条款已存在，本 change 是同一问题的修复收敛）
- `requirements/CHANGELOG.md`：不需要
- `requirements/requirements-issues.csv`：不需要
- `issues/problem-issues.csv`：不需要（PROB-001 行已存在，不新增问题）
- 证据落盘（`.agentdocs/tmp/...`）：不需要；验证证据为 vitest/build 输出 + review 文件
