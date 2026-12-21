# Tasks: host-run-resilience

> Title: hostd 保活 + 死会话明确报错（修 204 陷阱）
>
> Created: 2026-09-21

## 0. Preflight

- [x] 0.1 阅读并遵守 `AI_PROJECT.md` / `AI_WORKSPACE.md` / `REQUIREMENTS.md`
- [ ] 0.2 运行门禁校验：`aiws validate .`（或 `npx -y @aipper/aiws validate .`）
- [ ] 0.3 若真值文件发生变化（例如你更新了 REQUIREMENTS.md），同步基线：`aiws change sync host-run-resilience`

## 1. 需求/问题合同（如适用）

- [x] 1.1 需求交付：补齐/更新 `REQUIREMENTS.md` 验收条款（待 ws-dev 阶段走 ws-req-change 落盘 SRV-001/HST-024/WEB-076）
- [x] 1.2 同步 `requirements/requirements-issues.csv`（已追加 SRV-001/HST-024/WEB-076，READY/TODO）
- [x] 1.3 记录到 `requirements/CHANGELOG.md`（实际路径 `.aiws/requirements/CHANGELOG.md`，ws-dev 阶段补）

## 2. 实现

- [x] 2.1 SRV-001：server 心跳超时标 stale + input 410（改 server/src，单测锁定 204/410 边界）
- [x] 2.2 HST-024：保活脚本 + docs + server 离线告警日志
- [x] 2.3 WEB-076：PWA 410 提示 + 一键新建会话（复用既有创建入口）

## 3. 验证（必须可复现）

- [x] 3.1 `cargo test -p relay-server` 全绿（含新增 410/204 单测）；`cargo build -p relay-server -p relay-hostd` 成功
- [x] 3.2 `cd web && bun run build` 成功；`./node_modules/.bin/playwright test` 相关用例过（410 提示+新建跳转）；kill hostd 后自动拉起且 heartbeat 恢复（日志为证）

## 4. 交付与归档

- [x] 4.1 证据落盘到 `.aiws/changes/host-run-resilience/evidence/`（事故复盘/复现日志/测试输出）
- [x] 4.2 交叉审计（可选但推荐）：在 AI 工具内运行 `/ws-review`（或按 `AI_PROJECT.md` 手工审计）
- [ ] 4.3 归档：`aiws change archive host-run-resilience`
