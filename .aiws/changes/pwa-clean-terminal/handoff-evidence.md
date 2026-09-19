# Handoff Evidence: pwa-clean-terminal

> 本文件为本 change 的完成证据（缺失=未完成）。计划：`.aiws/plan/2026-09-18_11-15-00-pwa-clean-terminal.md`（原 `plan/` 路径已迁入 `.aiws/plan/`）。

## Status

DONE（实现 + 验证全过；未 commit，按任务要求）

## Completed

- [x] Phase A：复现定位 — 抓 idle prompt 三种 chunk 形态，`clean-terminal.test.ts` 先红（2 failed）后绿；样本见 `evidence/repro-sample.txt`
- [x] Phase B：
  - [x] `web/src/lib/stores/utils.ts` — 跨 chunk `\r`（stripAnsi 保留 `\r` + applyTerminalEdits 区分 `\r\n` 换行/孤立 `\r` 重绘）、连续相同行折叠（`collapseDuplicatePromptLines`）、空闲 prompt 心跳抑制（`isPromptLike`）
  - [x] `web/src/lib/stores/relay-store.svelte.ts` — 四处调用点统一走 `appendTerminalChunk` 唯一入口；`uiBlocks` 派生 `includeOutputInEvents: <runTool === "opencode">`（opencode=true 保留输出）
  - [x] `web/src/lib/blocks/reduce.ts` — 新增可选 `includeOutputInEvents` 门控（缺省保持旧语义）
  - [x] `.aiws/issues/problem-issues.csv` 新增 PROB-001 行，与 WEB-061 双向引用（requirements 侧已回引）
- [x] Phase C：`bun run build` 成功；vitest 96 全过；`playwright test tests/e2e/interaction.spec.ts tests/e2e/app.spec.ts` 51 全过；后端健康 OK（复用实例，未重启）

## Files Changed

| 文件 | 变更 |
|---|---|
| `web/src/lib/stores/utils.ts` | +61/-~13：`applyTerminalEdits` 重写 + 新增 `isPromptLike`/`collapseDuplicatePromptLines`/`stripAnsiForTerminal`/`appendTerminalChunk` |
| `web/src/lib/stores/relay-store.svelte.ts` | import + 4 调用点切唯一入口；`uiBlocks` 事件视图门控 |
| `web/src/lib/blocks/reduce.ts` | `ReduceToBlocksOptions.includeOutputInEvents?` + 门控优先显式值 |
| `web/src/lib/stores/clean-terminal.test.ts` | 新增 12 用例 |
| `web/src/lib/blocks/reduce.test.ts` | +4 用例（事件视图门控 + F-1/F-2 回归） |
| `.aiws/issues/problem-issues.csv` | +PROB-001（DOING） |
| `.aiws/requirements/requirements-issues.csv` | WEB-061 Notes 回引 PROB-001 |
| `.aiws/changes/pwa-clean-terminal/evidence/repro-sample.txt` | 复现样本 |
| `.aiws/changes/pwa-clean-terminal/evidence/verify-report.md` | 验证报告 |

未改动（按 MUST NOT DO）：`server/`、`hostd/`、`protocol/`、`.relay-tmp`、其他运行会话；未 commit；无 secrets。

## Verification

- `cd web && ./node_modules/.bin/vitest run` → 5 files / 96 tests 全过
- `cd web && bun run build` → 成功（dist + sw/workbox 生成）
- `curl --noproxy "*" http://127.0.0.1:8787/health` → `{"name":"relay-server","version":"0.1.0"}`
- `cd web && ./node_modules/.bin/playwright test tests/e2e/interaction.spec.ts tests/e2e/app.spec.ts` → 51 passed（desktop+mobile，3.1m）
- 约束遵守：AI_PROJECT §7（未重启服务/未删会话/未污染证据）；验证命令均来自 AI_WORKSPACE.md 入口；单测锁定正常输出（普通文本/tool 回显/错误输出保留）；PWA 缓存注意事项已写入 proposal/plan（验证用 E2E 真浏览器，无痕语义由 playwright 新 context 保证）

## Artifacts

- `evidence/repro-sample.txt` — 复现样本 + 根因
- `evidence/verify-report.md` — 验证报告（命令 + 期望结果）
- 本文件 `handoff-evidence.md` — 完成证据

## Concerns

1. `reduce.ts` 缺省语义保持旧行为（`runTool==="opencode"` 仍保留输出）；`relay-store` 显式传 `includeOutputInEvents: <runTool === "opencode">`（opencode=true 保留输出，其他工具=false 触发缺省过滤）；若未来有其他 `reduceToBlocks` 调用方，需逐个确认是否传参。
2. `isPromptLike` 为启发式（行尾提示符字形 `❯/➜/›`、整行 `$` 或行首 `$ `、行首 `relay-run-… in/on/❯` 形态；F-1 已移除裸 `#`/`%` 行尾与 relay-run- 子串判定）；极端自定义 prompt 可能漏折叠，可后续加样本补规则，单测已覆盖扩展点。
3. 手动走查（PWA 真后端 idle 会话截图）未执行 — E2E 浏览器级验证已全过，真机无痕走查建议 finish 前补一次。
4. PROB-001 状态为 DOING；关闭需 finish/review 环节确认后置 DONE。
