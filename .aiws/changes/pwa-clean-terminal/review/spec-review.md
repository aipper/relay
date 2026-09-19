# Spec/Gate Review: pwa-clean-terminal

> 范围：**规范与门禁审查**（归因 / 绑定 / scope / 证据 / gate），不含代码质量结论（属 quality-review）。
> 审查时间：2026-09-20
> 分支：`change/pwa-clean-terminal`
> 结论：**PASS（0 BLOCKER；7 WARNING）**

## Bindings

| 字段 | 值 | 核对 |
|---|---|---|
| Change_ID | `pwa-clean-terminal` | ✅ proposal/plan/tasks 一致，分支名一致 |
| Req_ID | `WEB-061`（structured-first） | ✅ `REQUIREMENTS.md:L324`/`L356`；`requirements-issues.csv:23`（当前 Status=TODO） |
| Req_ID补充 | `WEB-040`（全屏/TUI 快照） | ⚠️ 仅 proposal/plan 声明，tasks/代码/csv 无落地，见 W4 |
| Problem_ID | `PROB-001` | ✅ `problem-issues.csv` 新增行（当前 Status=DOING） |
| Contract_Row | `Req_ID=WEB-061;Problem_ID=PROB-001` | ✅ 双向引用已落盘：WEB-061 `Notes` 回引 PROB-001；PROB-001 `Notes` 写“阻塞 WEB-061” |
| Plan_File | `plan/2026-09-18_11-15-00-pwa-clean-terminal.md` | ⚠️ 文件存在但位于仓库根 `plan/`，非 `.aiws/plan/`，见 W1 |
| Evidence_Path | `.aiws/changes/pwa-clean-terminal/evidence/` | ✅ 存在：`repro-sample.txt`、`verify-report.md` |

## Scope verdict

**PASS（frontend-logic，未越界）。**

`git diff --stat HEAD` 改动集合：

- `web/src/lib/blocks/reduce.ts`、`web/src/lib/blocks/reduce.test.ts`
- `web/src/lib/stores/relay-store.svelte.ts`
- `web/src/lib/stores/utils.ts`
- 未跟踪：`web/src/lib/stores/clean-terminal.test.ts`（新增单测）
- `.aiws/issues/problem-issues.csv`、`.aiws/requirements/requirements-issues.csv`

- ✅ 无 `server/` / `hostd/` / `protocol/` 改动，符合 proposal/plan 的 Non-goals（frontend-only）。
- ✅ `AI_PROJECT.md §5.1` 判定 `frontend-logic` → 要求真实后端 + Playwright 浏览器级验证；证据 `verify-report.md` 记录 interaction 27 + app 24 = 51 passed、health OK（本次 spec-review 只读未重跑，采信证据）。
- ✅ 主目标（空闲 prompt 重绘折叠 + 终端干净化）与 WEB-061 structured-first 方向一致；`reduce.ts` 对 opencode 保留 `run.output`（与 `REQUIREMENTS.md:L356` “默认仅对 tool=opencode 会话保留 run.output 作为结构化 text 承载”一致），并剥离纯 prompt 行，不违 WEB-061。
- ✅ 回滚方案可执行（proposal/plan 已给出 `git checkout … -- web/`）。

## Blockers

**无（0 HIGH blocker）。**

未发现需求违背、越界改动、缺失关键 gate 或不可回滚项。以下均为文档/口径/状态一致性问题，不阻断进入 quality-review。

## Warnings

- **W1｜计划路径漂移**：Bindings 的 `Plan_File` 为 `plan/…`，实际文件在仓库根 `plan/2026-09-18_11-15-00-pwa-clean-terminal.md`，而非约定目录 `.aiws/plan/`（即 plan-verify / `aiws validate` 报出的 plan 路径 warning 来源）。按任务要求记为 WARNING。建议 finish 前 `aiws change sync` 或将计划迁入 `.aiws/plan/` 以消 warning。
- **W2｜完成证据与代码口径冲突**：`evidence/verify-report.md` L18 与 `handoff-evidence.md` L14 称 `uiBlocks` 传 `includeOutputInEvents: false`；但实际 `relay-store.svelte.ts` 对 opencode 传的是 **`true`**（`codex-review.md` L10 亦记为 true，与代码一致）。代码方向与 `REQUIREMENTS.md:L356` 相符；**需修正上述两份证据文档**，否则归档留下错误记录。
- **W3｜单测数量口径不一**：`verify-report.md`/`handoff-evidence.md`/`tasks.md` 记 **83**；`codex-review.md` 与本次任务上下文记 **93**。finish 前以实际 `vitest run` 输出统一口径并回填证据。
- **W4｜WEB-040 归因悬空**：proposal/plan 声明 `Req_ID补充=WEB-040`，但 WEB-040（全屏/TUI 快照）本 change 未实现，tasks/代码无对应项，`requirements-issues.csv` WEB-040 行 Notes 也未回引。建议二选一：移除 WEB-040 补充归因，或在其 CSV `Notes` 明确“关联但不覆盖（由本 change 的终端干净化间接改善）”。
- **W5｜合同行状态未收敛**：`requirements-issues.csv` WEB-061=**TODO**、`problem-issues.csv` PROB-001=**DOING**。finish 前需依 review 结论收敛（PROB-001 → DONE；WEB-061 视 structured-first/移动端默认入口是否满足决定 TODO/READY）。
- **W6｜tasks.md 未闭合**：`3.5`（真后端 idle 手动走查、截图）与 `4.1–4.3`（证据收敛、review、archive）仍为未勾选。E2E 已覆盖浏览器级，但计划项未闭合，finish 前应补走查或显式降级说明。
- **W7｜未跟踪产物卫生**：工作区存在 `.playwright-mcp/`、`.omo/run-continuation/*.json`、`.aiws/journal/*.jsonl` 等未跟踪文件；`.playwright-mcp/` 不应随 change 提交。属提交前清理项（非本 change 源码范围）。

## Next

1. 修正完成证据口径：W2（`includeOutputInEvents` → opencode=true）与 W3（单测数统一）。
2. 处理归因/状态：W4（WEB-040 去留）、W5（WEB-061 / PROB-001 状态）、W1（plan 路径）。
3. 闭合计划项 W6：补真后端 idle 走查（或声明 E2E 已覆盖的降级理由）；收敛证据到 `evidence/`。
4. 清理提交卫生 W7（勿提交 `.playwright-mcp/`）。
5. 进入 **quality-review**（补 codex-review Top risks #1/#2 的边界用例：正常行含 `relay-run-` 保留、错误行 prompt 形态仍保留），随后 `aiws change validate` → finish。
