# Change Proposal: host-run-resilience

> Title: hostd 保活 + 死会话明确报错（修 204 陷阱）
>
> Created: 2026-09-21

## Bindings（机器可读）

- Change_ID: host-run-resilience
- Req_ID: SRV-001
- Problem_ID: none
- Contract_Row: SRV-001, HST-024, WEB-076
- Plan_File: .aiws/plan/2026-09-21_11-50-00-host-run-resilience.md
- Evidence_Path: .aiws/changes/host-run-resilience/evidence/
- Change_Type: full-stack

## 目标与非目标

**目标（可验收）：**
- hostd 崩溃后可自恢复；server 对长期离线 host 有可见告警（HST-024）。
- host 失联超阈值，其 running runs 自动标 stale；往未知/stale run 发 input 返回 410 Gone，不再 204 假成功（SRV-001）。
- PWA 在 410/stale 会话给出“会话已结束”提示 + 一键新建会话（WEB-076）。

**非目标：**
- 不做 paseo 式的 daemon 侧终端网格快照/断线画面恢复（本次只做到“明确报错+可重建”，不做状态续接）。
- 不改 spool/ack/事件协议，不改短进程/serve 路由。
- 不做跨端加密同步、离线合并策略。

## 变更归因（强制二选一）

- 需求交付：`Req_ID` = SRV-001, HST-024, WEB-076（见 `.aiws/requirements/requirements-issues.csv`）
- 问题修复：`Problem_ID` = 无（本次为线上事故驱动的新需求；事故经过见 Evidence 事故复盘）

## 现状与问题

- 2026-09-20 线上事故：hostd（host-dev）进程死亡约 20 小时无人知晓（last_seen 停在 2026-09-20T07:27Z）；期间用户经 PWA 发消息，server 因 host offline 直接 502，消息未入库。
- host 救活后，旧 run（run-6f2b3d74，进程死在老 hostd 里）仍标 `running`；往其发 input，server 只做 WS 转发即回 204，hostd 不认该 run 直接丢弃——用户对着“发送成功”界面打字，消息全部丢失（204 陷阱，已用 probe-2/probe-3 实测确认）。
- server `http_send_input` 成功路径不入库，`run.input` 全靠 host 回显（server/src/main.rs:131-179）。

## 方案概述（What changes）

1. **SRV-001（server）**：host 心跳超时（阈值可配，默认如 60s）→ 其 running runs 标 `stale`；`POST /runs/:id/input` 对未知 run 或 stale run 返回 410 Gone（body 含 reason + run 状态），正常 run 仍 204。成功 204 仍不入库（保持现有回显语义）。
2. **HST-024（hostd/部署）**：交付保活脚本（systemd unit 或自重启 wrapper，落 `scripts/`）+ docs；server 侧 host 离线超阈值写告警日志（联动 SRV-001 的 stale 标记）。
3. **WEB-076（web）**：PWA 捕获 410（及 stale 状态展示）：会话视图“会话已结束”提示 + 一键新建会话按钮；stale 会话发送按钮置灰或先确认。正常会话零打扰。

## 影响范围（Scope）

- 影响的服务/模块/目录：
  - `server/src/`（心跳超时判定、runs 状态机、input 路由 410）
  - `hostd/` 不动逻辑；新增 `scripts/` 保活脚本 + `docs/` 部署说明
  - `web/src/`（410 处理、死会话提示、新建入口复用）
  - `.aiws/requirements/requirements-issues.csv`（已追加 3 行）、`REQUIREMENTS.md`（待补 3 条款 via ws-req-change）
- 可能影响的外部接口/使用方：
  - `POST /runs/:id/input` 对死 run 由 204 变 410——属 bugfix 级语义收紧，PWA 同步适配（WEB-076）；CLI/其他调用方收到 410 属预期新行为，需在 docs 注明。

## 风险与回滚

- 风险：
  - 心跳阈值误伤：正常 host 短暂抖动被标 stale → 阈值默认宽松（60s）+ 恢复心跳后自动取消 stale。
  - 410 误伤正常 run：仅未知/stale 触发；单测锁定正常路径仍 204。
  - 保活脚本在目标机器无 systemd → wrapper 脚本兼容 nohup 模式。
- 回滚方案（必须可执行）：
  - `git switch main`（finish 前）或 `git revert <commit>`（finish 后）；server/hostd 二进制回滚到上一版；stale 标记为纯内存/DB 状态位，回滚后可批量清零（SQL 见 evidence）。

## 验证计划（必须可复现）

- 命令：
  - `cargo test -p relay-server`（SRV-001 单测：未知 run 410、stale run 410、正常 run 204）
  - `cargo build -p relay-server -p relay-hostd`（编译门禁，改 server 后必须重启；遵守 AI_PROJECT 服务重启与会话清理条款）
  - `cd web && bun run build` + `cd web && ./node_modules/.bin/playwright test`（WEB-076：410 会话断言提示+新建跳转）
  - 保活：kill hostd → 脚本自动拉起（HST-024 手动验证，日志为证）
- 期望结果：
  - 单测全绿；410/204 行为与上表一致；Playwright 相关用例过；kill 后 hostd 进程恢复且 server heartbeat 恢复。

## 真值文件/合同更新清单
- TestDB: N/A（单测用 sqlite 内存/临时库：server 单测内存 DB、hostd 演练临时库；无外部测试 DB）

- `REQUIREMENTS.md`：需要，新增 SRV-001/HST-024/WEB-076 三条验收条款（走 ws-req-change）。
- `requirements/CHANGELOG.md`：需要（实际路径 `.aiws/requirements/CHANGELOG.md`），记一笔。
- `requirements/requirements-issues.csv`：已追加 3 行（SRV-001/HST-024/WEB-076，READY/TODO）。
- `issues/problem-issues.csv`：不需要（新需求，无历史问题 ID）。
- 证据落盘（`.aiws/changes/host-run-resilience/evidence/`）：事故复盘、410 复现 curl 日志、单测/E2E 输出、保活验证日志。
