# Spec Review: host-run-resilience

- Change: `host-run-resilience`（分支 `change/host-run-resilience`）
- Date: 2026-09-21
- Scope: full-stack（server stale+410 / 保活脚本+docs / PWA 410 提示）
- Inputs: `AI_PROJECT.md` / `REQUIREMENTS.md`（SRV-001/HST-024/WEB-076）/ `AI_WORKSPACE.md` / `.aiws/plan/2026-09-21_11-50-00-host-run-resilience.md` / `proposal.md` / `tasks.md` / `git diff HEAD` / CSV + CHANGELOG + evidence
- Verdict: **PASS，无 Critical blocker，可进入 quality-review / verify-commit 门禁**（有 2 个 Warning，需在 finish 前处理）。

## 需求归因（SPEC）

| Req | REQUIREMENTS 条款 | 实现位置（diff 确认） | 一致性 |
|---|---|---|---|
| SRV-001 | 心跳超 `RELAY_HOST_OFFLINE_STALE_SECS`（默认 60s）其 running runs 标 stale；`POST /runs/:id/input` 未知 run 410 `{"reason":"unknown_run"}`、stale run 410 `{"reason":"stale_run"}`、正常 run 204 不变，成功 204 不入库 | `server/src/config.rs`（env 名 + 默认 60 + `>0` 过滤）、`server/src/db.rs`（`mark_stale_runs_for_host`/`unstale_runs_for_host`/`host_last_seen_at`）、`server/src/main.rs`（`InputTarget::{Unknown,Stale,Live}` + `classify_input_target` + 410 分支 + 心跳恢复 `unstale`） | ✅ 一致 |
| HST-024 | 保活交付（`scripts/hostd-keepalive.sh` + `scripts/relay-hostd.service` + `docs/deploy.md`）；server 对超阈值离线 host 写 WARN 告警；不改 spool/事件协议 | `scripts/hostd-keepalive.sh`（新增）、`scripts/relay-hostd.service`（新增）、`docs/deploy.md`（新增 HST-024 一节，含 env 表/spool 隔离/kill 预期）、`server/src/main.rs`（后台 watchdog WARN） | ✅ 一致 |
| WEB-076 | PWA 收到 410 弹“会话已结束”提示 + 一键新建会话（复用 `rpc.run.start`）；stale 会话视觉区分（发送按钮置灰或先确认）；正常会话零打扰 | `web/src/lib/stores/relay-store.svelte.ts`（`postRunInput` 集中 410 处理 + `deadSessionByRun` + `ensureRunAliveForSend`）、`SessionDetail.svelte`（`role=alert` 横幅 + 新建按钮 + stale 确认框）、`SessionList.svelte`/`app.css`（stale 置灰徽标）、`SessionsPage.svelte`/`ChatInput.svelte`、`web/tests/e2e/dead-session.spec.ts`（新增 4 例）+ `fixtures/app.ts` 桩 | ✅ 一致 |

## Gate 完整性

- [x] CSV 三行：`SRV-001` / `HST-024` / `WEB-076` 均在 `.aiws/requirements/requirements-issues.csv`（Spec_Status=READY）。
- [x] REQUIREMENTS 三条款与实现一致：410 形状（`unknown_run`/`stale_run`）、心跳阈值 env 名（`RELAY_HOST_OFFLINE_STALE_SECS`，默认 60）、保活交付物（sh + service + deploy.md）。
- [x] CHANGELOG 已记：`.aiws/requirements/CHANGELOG.md` 2026-09-21 一节含三条。
- [x] evidence 三份 verify 文件存在：`evidence/srv-001-verify.md` / `hst-024-verify.md` / `web-076-verify.md`，内容与 plan Verify 条目对应（单测 13 过、kill 拉起实测、Playwright dead-session 4/4）。
- [x] 改动可归因：server/web/scripts/docs 改动均落在 SRV-001/HST-024/WEB-076 范围内；未见无关文件改动（除 `.omo/run-continuation/*.json` 与 `.aiws/journal` 为运行副产物，不属交付）。

## Findings

- [Info] SPEC/SRV-001：stale 410 body 为 `{"reason":"stale_run","run_id","status":"stale"}`，比 REQUIREMENTS 示例多 `status` 字段。属 additive 扩展，不违反“410 形状”条款，无需修改。
- [Info] SPEC/SRV-001：WS `run.send_input` 路径仍为 fire-and-forget、无 410（web-076-verify.md 已明示）。REQUIREMENTS 只约束 `POST /runs/:id/input`，PWA 已切到 HTTP `postRunInput()` 集中处理，故不算偏离；CLI/WS 直发死会话仍静默丢弃，建议后续 change 跟踪，不阻塞本轮。
- [Warning] SPEC/合同：CSV 三行 `Impl_Status` 仍为 `TODO`，而代码 + evidence 显示三条款均已实现并验证。finish 前应由 ws-dev 收尾更新为 `DONE`（或按合同状态机推进），否则 `requirements_contract` 门禁口径与实际交付不一致。
- [Warning] SPEC/工件：`tasks.md` 中 2.x（实现）/3.x（验证）/4.x（交付）复选框仍全为 `[ ]`，与 evidence（cargo test 13 过、build 成功、Playwright 4/4、kill 拉起实测）矛盾。finish 前应勾选已完成项并补 `aiws change validate --strict --check-evidence` 结果，避免归档时“做了但没记”。

## Blockers

无 Critical blocker。

## Warnings

1. CSV `Impl_Status` 三行仍 TODO → 更新为 DONE（含 Tests/Evidence 列已填，可直接翻状态）。
2. `tasks.md` 复选框未同步实际进度 → 勾选 2.1–2.3 / 3.1–3.2 / 4.1 已完成部分。

## Next

1. 由 ws-dev 收尾：翻 CSV `Impl_Status= DONE`（三行）+ 勾选 tasks.md + 跑 `aiws change validate --strict --check-evidence`。
2. 进入 `ws-quality-review`（实现质量/测试覆盖），再走 verify/commit/finish。
3. 可选后续 change：WS `run.send_input` 死会话语义（与 HTTP 410 对齐与否）单独立项，不在本轮扩散。
