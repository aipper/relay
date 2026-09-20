# Change Proposal: pwa-same-origin-default

> Title: pwa-same-origin-default
>
> Created: 2026-09-20T05:43:53Z

## 目标与非目标

**目标：**
- PWA 登录页的 fetch/API 地址默认与访问地址同源（scheme+host，不硬编码端口）；未自定义服务器的用户零配置可用（Req WEB-065 可验收）。

**非目标：**
- 不改动已手动配置过服务器地址的用户行为；不改动 hostd/server；不碰终端输出过滤逻辑。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = WEB-065（.aiws/requirements/requirements-issues.csv）
- 问题修复：`Problem_ID` = PROB-001（排查关联：用户在验证 PROB-001 修复时因 fetch 地址与访问地址不一致而困惑）

> 备注：若“问题阻塞需求”，两边都要在各自 CSV 的 `Notes` 字段互相引用对方 ID。

## 现状与问题

- 现状：`inferDefaultApiBaseUrl`（web/src/lib/stores/utils.ts）在页面不在 :8787 时硬拼 `http://<host>:8787`；LoginForm 文案却写“当前页面（同源）”，名实不符。用户原话：“你那个 fetch 的地址，不能和访问的地址保持一致吗。”
- 证据：用户在 :28080（nginx 旧页面）访问时 fetch 仍指向 :8787，造成困惑。

## 方案概述（What changes）

- `inferDefaultApiBaseUrl` 改为返回 `window.location.origin`（同源默认，不拼端口）；ws/wss 连接跟随同源 origin 推导（ws→ws、https→wss）。
- 仅当 localStorage 无 `relay.baseUrl` / `relay.useCustomServer` 自定义时生效；已自定义用户行为不变。
- 更新 LoginForm 相关文案/注释使其与行为一致；补单测锁定同源语义。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - web/src/lib/stores/utils.ts（`inferDefaultApiBaseUrl`）
  - web 登录页组件（LoginForm，文案/默认值消费处）
  - web 单测（新增/更新 utils 相关 spec）
- 可能影响的外部接口/使用方：
  - 无 API 变更；仅改变 PWA 默认连接地址。已手动配过服务器的用户不受影响。

## 风险与回滚

- 风险：
  - 反向代理/多端口部署下，同源 origin 可能不是 relay-server 真实地址 → 仅影响默认值，用户仍可手动改；LoginForm 保留手动输入入口。
- 回滚方案（必须可执行）：
  - `git revert` 本 change 提交；用户侧可手动填写原 :8787 地址恢复。

## 验证计划（必须可复现）

> 从 `AI_WORKSPACE.md` 选择最贴近本变更的验证入口，写成可直接复制执行的命令。

- 命令：
  - `cd web && bun run test:unit`（期望：全绿，含新增同源默认用例）
  - `cd web && bun run build`（期望：构建成功）
- 期望结果：
  - 未自定义用户打开登录页，API 地址预填 = 当前页面 origin；已自定义用户保持原值。

## 真值文件/合同更新清单

- `REQUIREMENTS.md`：不需要（WEB-065 行内验收已覆盖）
- `requirements/CHANGELOG.md`：不需要
- `requirements/requirements-issues.csv`：需要（已新增 WEB-065 行，状态 TODO→DONE 随交付更新）
- `issues/problem-issues.csv`：不需要（仅 Notes 关联 PROB-001）
- 证据落盘（`.agentdocs/tmp/...`）：`.aiws/changes/pwa-same-origin-default/evidence/verify.md`（单测+构建输出）
