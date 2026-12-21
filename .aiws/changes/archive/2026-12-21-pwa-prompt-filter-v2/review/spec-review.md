# Spec / Gate Review: pwa-prompt-filter-v2

> Type: spec/gate review ONLY（需求归因、plan/proposal/tasks/evidence 一致性）
> Code quality 不在本 review 范围（由 quality review 覆盖）。
> Date: 2026-09-20 | Branch: `change/pwa-prompt-filter-v2` | Reviewer: spec-reviewer

## Inputs checked

- `.aiws/changes/pwa-prompt-filter-v2/proposal.md`（64 行，归因/方案/验证计划完整）
- `.aiws/changes/pwa-prompt-filter-v2/tasks.md`（0–4 章，含验证与归档步骤）
- `.aiws/changes/pwa-prompt-filter-v2/.ws-change.json`（phase=plan, base_branch=main）
- `git diff --stat HEAD`：2 files changed, 26 insertions(+)
  - `web/src/lib/stores/utils.ts` (+2)
  - `web/src/lib/stores/clean-terminal.test.ts` (+24)
- `git log --oneline -3`：`6c3ff3e`（finish bookkeeping）/ `dc306d8`（pwa-clean-terminal PROB-001/WEB-061）/ `6dac935`
- `git diff HEAD` 全文已读：utils.ts 新增 v2 子句（行中 `relay-run-[0-9a-f-]{8,}` + 行内字形/日期时间），test 新增 4 用例（真实 prompt 行被滤 / 行中字形 / F-1 锁 / 裸 #/%/$）。
- 合同文件：`.aiws/issues/problem-issues.csv` 含 PROB-001 行（Notes 双向引用 WEB-061）；`.aiws/requirements/requirements-issues.csv` WEB-061 行 Notes 反向引用 PROB-001；`REQUIREMENTS.md` structured-first 条款（事件视图默认不展示海量 run.output）存在。
- `web/dist` 经 `git check-ignore` 确认被忽略：proposal 所写“(+ rebuilt web/dist)”为本地构建产物，不入 git，与 diff 范围一致。

## Attribution（需求/问题归因）

- ✅ proposal 声明 `Problem_ID = PROB-001`（pwa-clean-terminal 的后续：v1 行首锚定过严，真实 starship prompt 行行中含 relay-run 且字形不在行尾，isPromptLike 漏判），与 git 历史 `dc306d8/6c3ff3e on main` 吻合。
- ✅ `Req_ID = <!-- WS:TODO -->` 留空是正确的：本 change 为问题修复收敛，非新需求交付；PROB-001 ↔ WEB-061 双向引用已在两个 CSV 中存在，无需新增合同行。
- ✅ 现状描述（v1 漏判形态 `… inux 11:28 relay-run-… inux 11:28 …`、dist 已含 v1 排除未部署因素）与 diff 中的新增测试行（`2026-09-20 11:28` 真实行）一致。

## No-REQUIREMENTS-change decision

- ✅ proposal 明确 `REQUIREMENTS.md / CHANGELOG / requirements-issues.csv / problem-issues.csv` 均不需要变更，理由为“PROB-001 验收条款已存在，本 change 是同一问题的修复收敛”。成立：现有 WEB-061 structured-first + PROB-001 条款已覆盖“事件视图不被 prompt 刷屏”，v2 只收紧判定规则，不引入新行为契约。

## Scope consistency

- ✅ 实际 diff 范围 = proposal §影响范围（`utils.ts` isPromptLike + `clean-terminal.test.ts`），无 server/hostd/终端视图逻辑改动，与§非目标一致。
- ✅ 方案概述（uuid 形态 `[0-9a-f-]{8,}` + 字形 ❯/➜/› 位置不限或日期时间形态；纯文本引用因无字形/时间不命中，F-1 约束保持）与实际正则逐字一致。
- ✅ 回滚方案（`git revert` 本 change 提交 + 重跑 `cd web && bun run build`）可执行。

## Verification evidence consistency

- tasks §3 要求 `cd web && bun run test:unit` 全过 + `cd web && bun run build` 成功；implementer 报告 unit 100 pass + build 成功（按本次 review 指令采信，不重跑）。
- `evidence/` 目录当前为空，验证输出尚未落盘（见 Warnings）。

## Blockers

无（None）。

## Warnings

1. **验证证据未落盘**：`evidence/` 为空，tasks §4.1（`.agentdocs/tmp/...`）亦未见产物。unit/build 结果目前仅为 implementer 口头报告，无可审计日志。门禁建议：finish 前补 `evidence/`（vitest 输出 + build 输出摘要）。
2. **`design.md` 为全模板 TODO**：该文件为可选（changes/README 标为“可选”），不阻塞；若保留，建议 finish 前删除或补一行“无独立设计，见 proposal §方案概述”，避免后人误读为空设计。
3. **`tasks.md` checkbox 全未勾选**：实现与验证实际已发生（diff + implementer 报告），但 tasks 0–3 章仍为 `[ ]`。finish 前建议同步勾选已完成项，保持工件一致性。

## Next

- 由 quality review 覆盖代码质量（正则误杀/漏判边界、单测强度等，本 review 不作判断）。
- Implementer/owner 在 finish 前：① 补 `evidence/`（test:unit + build 输出）；② 勾选 tasks 已完成项；③ 处理 `design.md`（删或补一行说明）。
- 之后可进 `ws-commit` → `ws-finish`（目标分支 main，FF 合并）。
