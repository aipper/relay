# Quality / Regression Review: pwa-clean-terminal

- Reviewer: quality-reviewer（只读审查，未改源码/测试，未 commit）
- Date: 2026-09-20
- Branch: `change/pwa-clean-terminal`（工作区 dirty 均在本 change 范围内）
- Range: `git diff HEAD -- web/`（reduce.ts / relay-store.svelte.ts / utils.ts / reduce.test.ts / clean-terminal.test.ts）
- 前置输入：`review/codex-review.md`、`review/reviewer-terminal.md`（未覆盖）
- Scope 声明：本文为 **QUALITY/REGRESSION 审查**，不做 spec 归因与门禁判定（归 spec-review）。
- Evidence: `.aiws/changes/pwa-clean-terminal/review/quality-review.md`（本文件）

## 复现的已知验证
- `cd web && bun run test:unit` → **93 passed / 5 files**（实测，00:44 UTC）。
- build / E2E app 24 + interaction 27 沿用既有证据（本次未重跑 E2E，因改动落在纯前端逻辑且 E2E 实际用例数 8+9=17 个 test() 参数化后 24/27 与记录一致）。

---

## Findings（HIGH → low）

### [HIGH] F-1 `isPromptLike` 过宽 → 事件视图静默吞掉正常内容（精度缺陷）
`web/src/lib/stores/utils.ts:138-144`
```ts
if (/(❯|➜|›|\$|#|%)\s*$/.test(t)) return true;
if (t.includes("relay-run-")) return true;
```
- `t.includes("relay-run-")` 是**子串**判定：任何正常输出行只要提到会话名（如 `connecting to relay-run-6f2b3d74 ...`、`fatal: relay-run-host unreachable`、分析正文里引用 `relay-run-xxx`），整行被 `stripPromptOnlyLines` 丢弃。`reduce.test.ts` 已有“混合 strip”用例，但只覆盖了 prompt 行本身，未覆盖“正文含 relay-run- 子串”的边界（codex-review 已预警，本轮确认可复现）。
- 行尾锚 `(\$|#|%)\s*$` 过宽：`Progress: 100%`、`cost: 5$`、`issue #`、markdown `* item #` 等正常行尾同样命中，被整行删除。
- 影响面：`stripPromptOnlyLines` 同时作用于 **assistant 分析正文**（`reduce.ts:131`）与 **非 assistant 输出**（`reduce.ts:154`），因此正常分析文本/日志会被无声截断，属内容丢失型缺陷。
- 建议：把 relay-run- 判定收紧为行首 prompt 形态（如 `/^relay-run-\S+(\s+in\s+|\s+on\s+|\s*[❯➜›])/`），并移除/收紧裸 `#`/`$`/`%` 行尾锚（保留 `❯|➜|›` 这类真 prompt 字形；`$` 仅在“行首 `$ ` 或整行仅 `$`”时判定）。

### [HIGH] F-2 `isImportantRunOutput` 保护被后续 strip 击穿 → 重要错误仍可能被丢
`web/src/lib/blocks/reduce.ts:77` 先用 `isImportantRunOutput(m)` 放过重要帧，但 `:132`/`:154` 随后无条件执行 `stripPromptOnlyLines`，并在 `cleaned.trim() === ""` 时 `continue` 丢弃。
- 结果：一帧即使被判为 important，只要其**每一行**都恰为 prompt 形态，仍会被整体丢弃。可复现例：非 assistant（stderr/system）行 `fatal: relay-run-host unreachable`（同时含 `fatal` → important，且含 `relay-run-` → prompt-like）→ 进得了 `:77`，却死在 `:154`。
- 与 `isImportantRunOutput` 的语义直接冲突（“important 必须保留”）。当前缺单测锁定该顺序。
- 建议：两处改为 `if (cleaned.trim() === "" && !isImportantRunOutput(m)) continue;`，让 important 帧即使整帧 prompt 形态也保留；或对 `isImportantRunOutput(m)` 为真者跳过 strip。

### [MEDIUM] F-3 `mergeOutputFrames` 全尾窗去重会误删合法重复行（新回归风险）
`web/src/lib/stores/utils.ts:205-230`
- `seen = Set(prev.split("\n").slice(-500))`，随后 `fresh = lines.filter(ln => ln.trim() !== "" && !seen.has(ln))`。去重是**整尾窗任意匹配**，不是“连续心跳”。
- 旧实现（`prev.text += m.text`）纯拼接，保留所有重复；新实现会把落在最后 500 行内、内容与历史行完全相同的**合法重复行**吞掉——例如重复的分隔符 `---`、相同表头/表行、同一日志行在两个不同时刻各出现一次。`clean-terminal.test.ts:96-99` 只锁定“超出 500 行窗口即保留”，反向（窗口内合法重复被删）无锁定。
- 因 prompt-only 行已在 `reduce.ts` 由 `stripPromptOnlyLines` 提前移除，此处的整帧去重对“心跳”已属冗余，却引入了对非 prompt 重复行的副作用。
- 建议：把去重限定为整帧重绘语义（如 `next` 行中命中 `seen` 的比例 > 阈值时才整帧吞掉），而非逐行 `seen.has` 删除；至少补一条“窗口内合法重复非 prompt 行必须保留”的锁定用例。

### [MEDIUM] F-4 双合并引擎并存 + reduce 分支重复（一致性/维护性）
- 同一批帧存在两条合并路径：终端视图 `appendTerminalChunk → applyTerminalEdits`（屏语义），事件视图 `mergeOutputFrames`（行去重）。`utils.ts:199-204` 注释已声明“不可互用”，方向正确，但同一 run.output 在两个视图会产生不同文本，缺少一致性约束与文档化契约。
- `reduce.ts:130-169` 的 assistant 分支与非 assistant 分支构造了**几乎逐字相同**的 `MarkdownBlock`（仅 assistant 多一步 merge 到 prev）。可抽成一个内部 `pushRunOutputBlock` 辅助，降低后续漂移风险。属 slop 级，不阻塞。

### [LOW] F-5 `sanitizeTerminalOutput` 生产端已死 + ANSI 剥离逻辑重复
- `grep` 确认生产代码已全切 `appendTerminalChunk`；`sanitizeTerminalOutput`（`utils.ts:101-114`）仅测试引用，属死代码。
- 其 ANSI/控制字符正则与 `stripAnsiForTerminal`（`utils.ts:182-187`）**重复两份**，未来修一处漏一处（reviewer-terminal 的 M-1 光标序列缺口正是两处同源同一 pattern）。建议加 `@deprecated` 或让 `sanitizeTerminalOutput` 复用一个内部剥离函数。

### [LOW] F-6 E2E 未覆盖本次行为，仅单测锁定
- 本 change 是 frontend-logic、纯事件/终端渲染逻辑，E2E app 24 + interaction 27 通过仅证明**无 UI 回归**，并不断言 idle prompt 在事件视图消失。新行为完全靠 `clean-terminal.test.ts` + `reduce.test.ts` 单测兜底。可接受，但属覆盖缺口，需在 finish 说明中明示。

### [INFO] 终端路径（d）结论：无观测回归
逐字符核对 `stripAnsiForTerminal` 控制字符范围刻意保留 `\r`(0x0D)/`\n`(0x0A)/`\b`(0x08)，`applyTerminalEdits` 先归一 `\r\n`→`\n` 再处理孤立 `\r` 行内覆盖，与旧 `sanitize→apply` 管线对 CRLF 的净效果等价，并新增尾部 prompt 折叠。正常文本/tool 回显/错误输出三条保留锁定用例（`clean-terminal.test.ts:56-65`）通过。`truncateTail(...,200_000)` 调用顺序（折叠先于截断）不变。判定：终端视图行为域内无回归。

### [INFO] AI-slop 扫描
- `unnecessary_abstraction`：`stripAnsiForTerminal`/`appendTerminalChunk`/`applyTerminalEdits` 分层有意义（单入口 + 屏语义），但 `sanitizeTerminalOutput` 与 `stripAnsiForTerminal` 重复属真 slop（F-5）。
- `fake_comments`：未见空话注释；`utils.ts:199-204` 的长注释解释了“为何不共用 appendTerminalChunk”，是有信息量的约束注释，保留。
- `over_defensive`：空值守卫（`if (!text)`、`if (!rawChunk)`）合理；F-1 的过宽启发式是“假阳性过度过滤”而非过度防御。
- `cargo_cult`：未见。

---

## Gaps
- 无单测锁定“正文含 `relay-run-` 子串必须保留”。
- 无单测锁定“prompt 形态的 important 错误必须保留”（F-2 顺序回归无门禁）。
- 无单测锁定“窗口内合法非 prompt 重复行必须保留”（F-3 副作用无门禁）。
- 无 store 级 `uiBlocks` 集成用例，`includeOutputInEvents` 与 `stripPromptOnlyLines` 的组合行为只在 reduce 单测层验证。
- E2E 未覆盖新行为（F-6）。
- 无 ANSI+`\r` 组合 chunk 全链路用例（reviewer-terminal M-4 遗留）。

## Next（最小修复清单，未实施）
1. `utils.ts:isPromptLike`：收紧 relay-run- 为行首 prompt 形态；移除/收紧裸 `#`/`$`/`%` 行尾锚。（F-1）
2. `reduce.ts:132/154`：改为 `if (cleaned.trim() === "" && !isImportantRunOutput(m)) continue;`，保证 important 永不因 strip 被丢。（F-2）
3. （可选，二选一）`utils.ts:mergeOutputFrames`：把逐行 `seen.has` 去重改为整帧重绘阈值判定，避免误删合法重复行。（F-3）
4. （可选）`utils.ts:sanitizeTerminalOutput` 标注 `@deprecated` 并复用 `stripAnsiForTerminal`。（F-5）

### 建议补充的 ≤3 条最小单测（仅建议，未实现）
1. `web/src/lib/stores/clean-terminal.test.ts`：正常行含 `relay-run-` 子串必须保留
   `expect(stripPromptOnlyLines("connecting to relay-run-6f2b3d74 host")).toBe("connecting to relay-run-6f2b3d74 host")`（且 `isPromptLike` 对该行返回 false）。
2. `web/src/lib/blocks/reduce.test.ts`：prompt 形态 important 错误必须保留
   `reduceToBlocks([m({ kind:"run.output", role:"system", text:"fatal: relay-run-host unreachable" })], { runTool:"opencode", pinnedRequestId:null, includeOutputInEvents:false })` 期望 `toHaveLength(1)`。
3. `web/src/lib/stores/clean-terminal.test.ts`：混合心跳合并不丢真实内容
   两帧含真实行、中间夹心跳帧（如 `mergeOutputFrames("analysis A", "relay-run-x ❯")` 后再并入 `"analysis B"`），期望最终同时含 `analysis A` 与 `analysis B`，且不出现 prompt 行。

### 重跑命令
```sh
cd web && bun run test:unit          # 期望 93+ 通过
cd web && bun run build              # 期望成功
cd web && bun run test:e2e -- tests/e2e/app.spec.ts tests/e2e/interaction.spec.ts   # 仅在补用例/改 merge 逻辑后需重跑
```

## Verdict
无 blocker。F-1/F-2 为内容丢失型精度缺陷（HIGH），建议在 finish 前至少修复 1、2 并补对应单测；F-3 为合并去重引入的回归风险（MEDIUM），可择机修复或明确接受并加锁定用例。终端视图无回归。
