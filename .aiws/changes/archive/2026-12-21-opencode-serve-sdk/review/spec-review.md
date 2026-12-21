# Spec / Gate Review — change opencode-serve-sdk

- Change_ID: `opencode-serve-sdk`（分支 `change/opencode-serve-sdk`）
- Verdict: **CONDITIONAL**（绑定完整、范围合规；放行条件见 Blocker）
- 审查方式：只读（Read + `git diff --stat HEAD` + `git log --oneline -3`），未改代码、未提交、未跑构建/测试
- 日期：2026-09-20

## 1. 归因一致性（Attribution）

| 绑定项 | 期望 | 实际 | 结论 |
|---|---|---|---|
| `Req_ID` | HST-023 | proposal.md / tasks.md / plan 均为 HST-023；`.aiws/requirements/requirements-issues.csv` 存在 HST-023 行（`hostd.opencode.serve_sdk_structured`，Spec_Status=READY，Notes 关联 PROB-001） | ✅ 一致 |
| `Problem_ID` | PROB-001 | proposal.md / tasks.md / plan 均为 PROB-001；`.aiws/issues/problem-issues.csv` 存在 PROB-001（BUG/P2，DOING，Notes 反向关联 WEB-061） | ✅ 一致 |
| `Contract_Row` | HST-023 | requirements-issues.csv 第 49 行即 HST-023 | ✅ 一致 |
| `Plan_File` | `.aiws/plan/2026-09-20_14-51-18-opencode-serve-sdk.md` | 文件存在；Bindings 节（Change_ID / Req_ID / Problem_ID / Contract_Row / Evidence_Path）与 proposal/tasks 互 consistent | ✅ 一致 |
| `Evidence_Path` | `.aiws/changes/opencode-serve-sdk/evidence/` | 目录存在，内有 `ws-dev-verify-2026-09-20.md`（实现 + 验证记录） | ✅ 一致 |
| REQUIREMENTS 条款 | HST-023 serve 常驻段落 | `REQUIREMENTS.md` L241–246 存在（serve 托管/SSE 映射/短进程移除/server-web 无变更/口令 env 注入） | ✅ 存在，但接口名漂移见 B1 |
| CHANGELOG | HST-023 一行 | `.aiws/requirements/CHANGELOG.md` 顶部 2026-09-20 HST-023 条目存在 | ✅ 一致 |

proposal.md（目标/非目标/范围/风险回滚/验证计划）与 plan（Phase 1–3、Verify 命令）与 tasks.md（1.x 实现 / 2.x 验证 / 3.x 交付）三方语义一致；tasks 全未勾选符合当前 pre-commit 状态，非缺陷。

## 2. 门禁完整性（Gate completeness）

- plan 文件存在 ✅（`.aiws/plan/2026-09-20_14-51-18-opencode-serve-sdk.md`）
- evidence 落盘 ✅（`evidence/ws-dev-verify-2026-09-20.md`：23 passed 记录、live 走查、deviations/Blocker 章节齐全）
- intake frozen ⚠️：plan 引用 `plan/2026-09-20_14-40-23-opencode-serve-sdk.intake.md`，但 `.aiws/plan/` 下该文件**不存在**（仅 plan 本体存在）。见 W2。
- `.ws-change.json` phase=`plan`，base_branch=`main` ✅
- quality-review 已并行落盘 ✅（`review/quality-review.md`，PASS WITH WARNINGS，W1–W6 + I1–I5）

## 3. 范围检查（Scope / Non-goals）

`git diff --stat HEAD`（已 tracked）+ untracked 新文件：

- 改动：`.aiws/requirements/CHANGELOG.md`、`requirements-issues.csv`、`REQUIREMENTS.md`、`docs/hostd-local-api.md`、`hostd/Cargo.toml`、`hostd/src/main.rs`、`hostd/src/run_manager.rs`（约 +1232/−756）
- 新增（untracked）：`hostd/src/opencode_serve.rs`
- **无 `server/` 改动，无 `web/` 改动** ✅——符合"server/web 无需变更"非目标
- `run_manager.rs` 大 diff 与"模式路由 + 删除短进程路径"目标相符；`docs/hostd-local-api.md` serve 小节符合 plan Step 3 docs 方向
- `git log --oneline -3` 顶部均为 `pwa-same-origin-default` finish 提交，本 change 尚未提交 ✅（符合 no-commit 约束）

## 4. W6 确认（docs-vs-code 接口名漂移）

**确认成立（CONFIRMED），升级为本审查 B1：**

- `REQUIREMENTS.md` L244 写："发消息走 `POST /session/:id/message`（或等价 prompt 接口）；审批走 `POST /session/:id/permissions/:id`"
- 实际实现（以 quality-review + `evidence/ws-dev-verify-2026-09-20.md` L49–53 为准）：发消息主路径 `POST /session/:id/prompt_async`（204），审批主路径 `POST /permission/:id/reply {reply}`、legacy `POST /session/:id/permissions/:id` 仅 404 回退
- "或等价"可勉强覆盖发消息端，但审批端主/备关系与文档完全倒置：文档把 legacy 接口写成主路径。REQUIREMENTS 是需求真值，此类漂移必须在 finish 前修正。

## Blocker（finish 前必须修）

- **B1（W6 转正）：REQUIREMENTS HST-023 段落接口名与实现对齐**——改为发消息 `POST /session/:id/prompt_async` 主、审批 `POST /permission/:id/reply` 主 + legacy `POST /session/:id/permissions/:id` 404 回退。最小改动两句，不涉及语义变更。

## Warning（建议修，不阻塞 verdict 但建议进 finish 前）

- **W1**：`requirements-issues.csv` HST-023 行 `Evidence` 列仍为占位 `REQUIREMENTS.md:TODO`，建议指向 `REQUIREMENTS.md` HST-023 段落 + `.aiws/changes/opencode-serve-sdk/evidence/`（finish/validate 前更新；`Impl_Status` 仍为 TODO 与当前未完成状态相符）。
- **W2**：intake 文件 `plan/2026-09-20_14-40-23-opencode-serve-sdk.intake.md` 缺失——若 intake 曾存在需补回落盘；若本 change 实际未走 intake，则 plan 对 intake 的引用应删除或注明豁免，避免悬空引用。
- **W3**：quality-review W1–W5（字符串匹配 404 / stop 错误静默 / catch-up 持锁 / 并发语义未写明 / 假测试）属代码质量域，本审查不复核，仅转录：建议至少修 W1、W3 后再 finish（同意 quality-review 意见）。
- **W4**：evidence 自报 Blocker（pump 收不到 `run.output`，emit/broadcast/observe 待隔离）截至证据落盘时仍 open；本审查只管 spec 门，功能 Blocker 由 ws-dev/verify 环节关闭，finish 前需确认已解决或已转 issue 跟踪。

## Next

1. 修 B1（REQUIREMENTS 两句接口名）→ `git diff REQUIREMENTS.md` 确认仅改接口名。
2. 处理 W1（contract Evidence 列）与 W2（intake 悬空引用二选一）。
3. quality-review W1/W3 最小修复 + `cargo test -p relay-hostd` 重跑（属 ws-dev 环节，本审查不执行）。
4. 确认 evidence Blocker（emit 链路）已关闭或转 issue。
5. 跑 `aiws change validate opencode-serve-sdk --strict` → verify-bc → commit → finish。
