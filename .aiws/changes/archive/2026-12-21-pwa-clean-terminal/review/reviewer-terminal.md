# Review: pwa-clean-terminal（终端干净化专项）

- Reviewer: terminal-reviewer（只读审查，未改代码）
- Date: 2026-09-18 UTC
- Branch: `change/pwa-clean-terminal`（未 commit，工作区 dirty 均为本 change 范围内文件）
- Baseline: `plan/2026-09-18_11-15-00-pwa-clean-terminal.md` + `.aiws/changes/pwa-clean-terminal/proposal.md`
- Evidence: `handoff-evidence.md` + `evidence/verify-report.md` + `evidence/repro-sample.txt`
- **Verdict: PASS**（无 blocker、无 major；minor × 5 + info × 2）

## 审查范围（逐文件）

| 文件 | diff 规模 | 结论 |
|---|---|---|
| `web/src/lib/stores/utils.ts` | +61/-~13：`applyTerminalEdits` 重写，新增 `isPromptLike`/`collapseDuplicatePromptLines`/`stripAnsiForTerminal`/`appendTerminalChunk` | 正确，见行为分析 |
| `web/src/lib/stores/relay-store.svelte.ts` | import + 4 调用点 + `uiBlocks` | 正确；附带修好了旧调用缺 `pinnedRequestId` 的问题 |
| `web/src/lib/blocks/reduce.ts` | +`includeOutputInEvents?` + 1 行语义 | 正确；缺省风险已证伪（见 I-1） |
| `web/src/lib/stores/clean-terminal.test.ts` | 新增 11 用例 | 充分，缺口仅 minor |
| `web/src/lib/blocks/reduce.test.ts` | +2 用例 | 充分 |
| `.aiws/issues/problem-issues.csv` / `.aiws/requirements/requirements-issues.csv` | PROB-001 新增 + WEB-061 回引 | 格式正确，双向引用齐全，状态 DOING（finish 前置 DONE 正确） |

## 行为正确性

1. **`\r\n` vs 孤立 `\r`（utils.ts:116-135）**：正确。先 `chunk.replace(/\r\n/g, "\n")` 把 CRLF 归一为换行，孤立 `\r` 保留“清空至行首”语义（`out.slice(0, lineStart)`）。根因链与 repro-sample 一致：旧管线 `sanitizeTerminalOutput` 先归一化导致语义丢失，新管线 `appendTerminalChunk`（utils.ts:179-182）走 `stripAnsiForTerminal`（utils.ts:163-176），其控制字符正则 `[\x00-\x07\x0B\x0C\x0E-\x1F\x7F]` 刻意保留 `\r`(0x0D)、`\n`(0x0A)、`\b`(0x08)，语义无损。已逐字符核对正则范围。
2. **跨 chunk `\r`（utils.ts:125-133）**：正确。`lineStart` 从 `existing` 的最后一个 `\n` 推导，`"\r"` 独立 chunk 到达时清空当前行（ transient，见 M-2），随后 prompt chunk 重建该行，单测 `clean-terminal.test.ts:22-29` 锁定。
3. **prompt 折叠误伤（utils.ts:147-160）**：正确。折叠条件是 `last === prev && isPromptLike(last)` 且只收敛尾部连续重复；非 prompt 重复行（`out1\nout1`）原样保留，单测 `clean-terminal.test.ts:42-44` 锁定。正常文本/tool 回显/错误输出三锁定用例（`:56-63`）均保留。
4. **ANSI 残留**：CSI/OSC/DCS 与旧 `sanitizeTerminalOutput` 同 pattern，单测覆盖 `\x1b[2K\x1b[0G` 与 `\x1b[31m`。残留缺口见 M-1（与旧实现 parity，非回归）。
5. **长输出截断**：`truncateTail(..., 200_000)` 调用点不变（relay-store.svelte.ts:333），折叠发生在截断前，顺序正确。`#envToMessage`/`loadMessages`/`backfillAfterReconnect`（`:413`、`:534`、`:575`）均为单消息 `appendTerminalChunk("", text)` 独立处理，不污染跨消息累积态；终端视图累积态只走 `#flushWsQueue`（`:333`），一致。
6. **事件视图门控（reduce.ts:69,76 + relay-store.svelte.ts:109）**：正确。`??` 使显式 `false` 优先于旧启发式；`uiBlocks` 传 `includeOutputInEvents: false` 后非重要 `run.output` 被隐藏、error/fatal/traceback 类仍保留（`isImportantRunOutput` 未动）；终端 tab 读 `outputByRun`（完整输出），符合 proposal“终端 tab 保留完整输出”。

## Issue 清单

### Minor

- **M-1 — `utils.ts:173`：`\x1b7`/`\x1b8`（存/取光标）与 `\x1b(B`（字符集）未被剥离。** `\\x1b[@-Z\\\\-_]` 只覆盖终结符 0x40-0x5F，`7`/`8`(0x37/0x38)、`(`(0x28) 漏网，会残留 `7`/`8`/`(B` 字符。与旧 `sanitizeTerminalOutput`（utils.ts:110）完全同 pattern，属 parity 缺口而非本 change 回归；TUI 主流 CSI 已覆盖。建议后续补单测 + 扩展正则，不阻塞本 change。
- **M-2 — `utils.ts:130`：孤立 `"\r"` chunk 会瞬时清空当前行。** `applyTerminalEdits(existing, "\r")` 返回行首截断态，下一个 chunk 到达前 `outputByRun` 显示空行。对展示态无害（下一 chunk 即恢复），且单测 `:22-29` 证明终态正确。记录备查，无需改。
- **M-3 — `utils.ts:101`：`sanitizeTerminalOutput` 已无生产调用方。** grep 确认生产引用只剩定义本身（relay-store 已全切 `appendTerminalChunk`；引用仅 tests）。保留做兼容无害，但建议加一句 `@deprecated` 注释指向 `appendTerminalChunk`，防后人误用旧入口重蹈 `\r` 语义丢失。不阻塞。
- **M-4 — 单测缺口（非阻塞）：** (a) 无 ANSI+`\r` 组合 chunk 用例（如 `"\x1b[2K\rPROMPT"` 走 strip→redraw 全链路）；(b) 无“中部 prompt-like 行不受影响”用例（代码只碰尾部，逻辑显然正确，缺锁定）；(c) 无 store 级 `uiBlocks` 集成用例。现有 13 用例已覆盖三心跳形态 + 三保留锁定，缺口后续补即可。
- **M-5 — 性能注记（非阻塞）：** 凡含 `\n` 的 chunk 都会触发全 buffer `split("\n")/join`（utils.ts:122,134 经 `collapseDuplicatePromptLines`）。200k 截断上限下单次约亚毫秒，PTY 速率下可接受；若日后 buffer 上限放宽，需改为只检查尾部 N 行。记录备查。

### Info

- **I-1 — worker concern #1（reduce.ts 缺省语义风险）已证伪。** grep 确认 `reduceToBlocks` 生产调用方唯一（relay-store.svelte.ts:109，已显式传参）；其余调用全在 `reduce.test.ts`。缺省分支只影响测试与未来调用方，当前无风险。
- **I-2 — worker concern #3（手动真机走查未执行）属实。** plan C3 的截图走查缺失，但 E2E（interaction + app，51 passed，据 verify-report）为真浏览器新 context，已覆盖 PWA 缓存顾虑。建议 finish 前补一次无痕真后端走查，不阻塞本评审。

## 验证证据抽查

- `cd web && ./node_modules/.bin/vitest run`（reviewer 实跑）：**5 files / 83 passed**，与 handoff 声称一致。
- `git diff HEAD --check`：干净，无空白错误。
- `aiws validate .`：本工作区报大段 missing-files 噪声（`.agents/skills/...` 等前置缺失，与本 change 无关），不作为本评审依据；改用 `git diff --check` + vitest 实跑代替。
- build / playwright 未重跑（只读审查约束内 vitest 已足够；其余采信 `evidence/verify-report.md`，命令与期望结果齐全）。

## Status / Concerns（回执）

- **Status: PASS** — 可进入下一环节（finish 前建议：补 M-3 一行 deprecation 注释 + I-2 真机走查；均为非阻塞）。
- **Concerns:** 无 blocker；最大风险点（reduce 缺省语义）经 grep 证伪为单调用方；`sanitizeTerminalOutput` 零生产调用需防误用（M-3）。
