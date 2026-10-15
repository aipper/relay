# SPEC 审查报告：change `pwa-redesign-batch1`（只读）

审查基线：分支 `change/pwa-redesign-batch1`，HEAD `44b9faa`（与 main 同点，零新提交），全部改动均为工作区未提交状态。

## (a) 变更工件完整性与一致性

- [Info] SPEC — 工件齐全：`.ws-change.json`、`proposal.md`、`tasks.md`、`design.md`、`metrics.json`、`evidence/stitch-screens.md`、`evidence/verify-2026-10-02.md` 均存在；proposal/plan 双向绑定（Change_ID/Req_ID/Plan_File/Evidence_Path）一致，均指向 WEB-077 与同一 plan 文件。
- [Info] SPEC — 真值基线同步：`.ws-change.json` 记录的三个真值文件 sha256 与当前 `AI_PROJECT.md`/`AI_WORKSPACE.md`/`REQUIREMENTS.md` 逐一相符，无需 `change sync`。
- [Info] SPEC — `stitch-screens.md` 记录 1 project + 2 design system + 3 screen ID，与 plan 步骤 1–4 一一对应，满足"Stitch 产出落盘"要求。
- [Info] SPEC — `.ws-change.json` `phase` 仍为 `"plan"`，而实际已过 dev+verify 进入 review 前夕；ws_change_check 不校验该字段，属元数据滞后，finish 前建议随 sync/finish 更新。
- [Info] SPEC — `design.md` 是未填写的模板（全文 `<!-- WS:TODO -->`）。design.md 为可选文件，不阻断，但交付空模板属噪音。
- [Info] SPEC — `tasks.md` 4.1 写"证据落盘到 `.agentdocs/tmp/...`"（模板默认值），与 proposal 的 `Evidence_Path: .aiws/changes/.../evidence/` 矛盾；实际证据落在正确位置，属模板未本地化。
- [Info] SPEC — intake 文件头仍为 `Status: in_discussion`、`Ready for ws-plan: no`，但 plan 已产出并执行完毕；intake 状态未回填。
- [Info] SPEC — 计划文件尾部存在唯一 suffix 标记 `[workflow-state:plan:in_progress]`；proposal/tasks/evidence 内无其他 suffix。语义上 plan 阶段早已完成、当前实为 review 前置，标记滞后但无冲突引用。

## (b) Change_Type: pure-ui 约束

- [Info] SPEC — `git diff --stat HEAD -- web/src/lib/stores web/src/lib/blocks` 输出为空，退出码 0：逻辑层零改动约束成立（与 evidence 门禁 A 一致，本审查独立复核通过）。
- [Info] SPEC — 全部 14 个已改文件均在 `web/` 或 `.aiws/` 内，无 server/hostd/cli 触碰；`web/index.html` 新增的是 `color-scheme` meta + 防闪烁主题解析内联脚本（读 `relay.theme`、设 `data-theme`），属 plan 步骤 5 声明的"auto 跟系统首屏注入脚本"，可归表现层，不构成交互/状态逻辑变更。
- [Info] SPEC — 验证强度超出 pure-ui 门槛（要求 lint+build）：实际执行了 unit 105 + build + Playwright desktop 37 全绿，属向上兼容，无问题。

## (c) 逐文件 WEB-077 归因（14 个已改文件）

| 文件 | 判定 |
|---|---|
| `web/src/app.css`、`SessionList/ChatFeed/BlocksRenderer/ChatInput.svelte` | ✅ 在 proposal+plan 明示 scope 内 |
| `web/index.html` | ✅ 归 plan 步骤 5（首屏注入脚本），落点在 index.html 而非 plan 字面写的 app.css，属合理实现位置 |
| `web/tests/e2e/{app,dead-session,session-switch}.spec.ts` | ✅ 改动全部是选择器/文案断言适配新 DOM（`.sl-row`、`.chat-feed`、`.sl-dot[data-kind]`、`+ New Session`），保留 `[data-stale]` 语义，"换皮不破测试"隐含需要，归 WEB-077 |
| `.aiws/requirements/requirements-issues.csv` | ✅ 仅追加 WEB-077 一行（+1 行），属本 change 合同工件 |
| `.aiws/memory-bank/.index.yaml` | ✅ 仅追加 `decision://pwa-redesign-batch1/plan` 条目（+10 行），对应磁盘上 `.aiws/memory-bank/decision/pwa-redesign-batch1/plan.md` 存在，属 plan 阶段工作流产物 |
| `web/src/lib/components/SessionDetail.svelte`（+187/−14） | ⚠️ 见下条 Warning |
| `web/src/lib/pages/PageShell.svelte`（+11） | ⚠️ 同上 |
| `web/playwright-report/index.html` | ⚠️ 见下条 Warning |

- [Warning] SPEC — **scope 漂移**：`SessionDetail.svelte`（187 增行，体量不小）与 `PageShell.svelte`（移动端 bottom-nav CSS 微调）均不在 proposal"影响范围"、plan"Scope"、tasks 2.2"4 个组件"的任何一处声明中。两者内容本身是纯表现层、可归因 WEB-077，但**声明与实际不符**——应在 proposal Scope 补录或在 review 中出具豁免说明，否则属"改了但计划没批"。
- [Warning] SPEC — `web/playwright-report/index.html`（1 行生成物改写）为 reporter 副作用，非 WEB-077 交付物；evidence 已自报并建议 finish 前 `git checkout HEAD -- web/playwright-report/index.html` 或入 `.gitignore`——**建议已被记录但尚未执行**，提交前必须处理，避免生成物混入需求交付提交。
- [Warning] SPEC — 工作树存在大量未跟踪文件将污染归因：`.aiws/memory-bank/change/*.md`（9/17–9/21 共 11 个，属前序 change）、`.aiws/journal/2026-09-{21,22}.jsonl`+`2026-10-02.jsonl`、`.omo/run-continuation/*.json`（26 个，`.gitignore` 未覆盖 `.omo`）。且 `.index.yaml`（已跟踪）中 `change://paseo-absorb`、`change://pwa-e2e-green`、`change://host-run-resilience` 条目指向的 md 文件本身未跟踪（悬空引用，先于本 change 存在）。提交必须逐文件 stage，禁止 `git add -A`，否则前序 change 产物与工具状态会被记到 WEB-077 头上。

## (d) tasks.md 勾选状态 vs 实际完成情况

- [Warning] SPEC — **全部 20 个 checkbox 均为 `[ ]` 未勾**，但多项实际已完成：0.1（已读真值）、1.2（csv WEB-077 行已追加）、2.1（stitch-screens.md 已落盘）、2.2（组件已改）、3.1/3.2 前半（verify-2026-10-02.md 四门全绿、stores/blocks diff 空）。evidence 结论行自己写着"下一步：勾选 tasks.md"——**该步未执行**。勾选状态与事实严重脱节，tasks.md 当前不可作为进度真值。
- [Warning] SPEC — 合同行状态滞后：`requirements-issues.csv` WEB-077 行 `Impl_Status=TODO`、`Evidence=TODO`，但实现与证据（`evidence/verify-2026-10-02.md`）均已存在。proposal 声明"TODO→DONE 随 finish 翻"，可接受为 finish 前暂态，但 `Evidence` 字段至少应指向已落盘的 verify 报告；否则 validate/requirements_contract 与人工核对都看不到证据链。
- [Warning] SPEC — 验证覆盖缺口：csv `Tests` 列、plan Verify、proposal 验证计划三处均含"**真机走查/用户手机装机验收**"，verify-2026-10-02.md 只覆盖门禁 A–D（逻辑层/单测/构建/Playwright），无真机走查记录。属 WEB-077 验收条款的一部分，finish 前需补证据或在合同行明确降级。
- [Warning] SPEC — 无本 change 的 `aiws validate .` 证据：csv `Tests` 列含 `aiws validate .`、tasks 0.2 未勾；`.aiws/tmp/aiws-validate/` 最新为 9/21（前序 change）。`core.hooksPath=.githooks` 已启用，提交时 pre-commit 会跑，但当前无可引用的 validate 落盘结果。

## (e) workflow-state suffix 使用

- [Info] SPEC — 全部工件中仅 plan 文件含 `[workflow-state:plan:in_progress]` 一处；无互相矛盾的多标记、无与 `.ws-change.json` 冲突的显式声明。标记语义（plan/in_progress）落后于实际（verify 完成、待 review），建议 finish 流程中一并刷新，不构成阻断。

## (f) finish 就绪性

**结论：spec 侧尚不可 finish。** 工件骨架、归因主链、pure-ui 约束、验证证据均成立且质量良好（四门验证有退出码、有副作用说明、有复查），但以下清单未清：

1. 勾选 tasks.md（至少 0.1/1.2/2.1/2.2/3.1/3.2 前半），或按实际改写任务描述；
2. `review/` 目录为空——ws-review 未产出，流程要求 review 过门后才能 finish；
3. 提交：零新 commit，全部改动仍在工作区；
4. 处理 `playwright-report/index.html`（restore 或 .gitignore）；
5. 补录 SessionDetail/PageShell（及 index.html 落点）进 proposal Scope 或出豁免记录；
6. 合同行 `Impl_Status`/`Evidence` 翻状态并挂 verify 报告路径；真机走查证据补齐或声明降级；
7. 运行并落盘 `aiws validate .`；
8. 精确 stage（排除 `.omo/`、前序 change 的 memory-bank 未跟踪文件——或另行补提交归位）。

---

**Verdict: SPEC PASS WITH NOTES**

（工件齐全、基线同步、pure-ui 零逻辑层 diff 经独立复核成立、主体文件均可归因 WEB-077；无 Critical 项。8 条 Warning 全部为 finish 前可修复的流程/记账缺口，其中 scope 补录与提交卫生两项若不处理将在 commit/finish 门禁处转化为实质阻断。）
