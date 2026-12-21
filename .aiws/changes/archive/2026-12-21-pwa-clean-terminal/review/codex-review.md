# Review: pwa-clean-terminal（idle prompt 泄漏修复）

Triage: dual-review: required
Rationale: 6 文件改动且准备 finish，需 spec + quality 双审查；本文件为通用 review，dual gate 仍待补。
Spec review scope: WEB-061 structured-first / PROB-001 归因、proposal 非目标（不碰 hostd/server）是否守住。
Quality review scope: stripPromptOnlyLines 过滤精度、终端视图无回归、单测/E2E 覆盖。

## Scope（git diff HEAD）
- web/src/lib/stores/utils.ts (+109)：CRLF 归一化、isPromptLike/collapseDuplicatePromptLines/stripAnsiForTerminal/appendTerminalChunk/mergeOutputFrames/stripPromptOnlyLines
- web/src/lib/stores/relay-store.svelte.ts：sanitize→appendTerminalChunk 统一入口；uiBlocks 对 opencode 传 includeOutputInEvents=true（PROB-001 注释）
- web/src/lib/blocks/reduce.ts (+39)：run.output 先 stripPromptOnlyLines，空则整条丢；assistant 合并走 mergeOutputFrames(cleaned)
- web/src/lib/blocks/reduce.test.ts (+39)：idle 丢弃/混合 strip/合并防污染
- .aiws/issues/problem-issues.csv / .aiws/requirements/requirements-issues.csv：PROB-001 双向引用
- 未越界：无 server/hostd/protocol 改动，符合 proposal 非目标。

## Findings
- [Info][SPEC] opencode 传 includeOutputInEvents=true 有 PROB-001 注释，守住事件视图不变空；codex 走缺省过滤。对齐 WEB-061。
- [Warning][QUALITY] stripPromptOnlyLines 按行 isPromptLike：含 relay-run- 子串即判 prompt。若正常输出行内提及会话名会被整行吞掉。当前单测未覆盖此边界，建议 quality-review 补一例含 relay-run- 的正常文本行必须保留（或收紧为整行匹配 prompt 形态）。
- [Warning][QUALITY] reduce 对非 assistant run.output 也整条 strip+丢空；stderr 错误行若恰为 prompt 形态会被丢。isImportantRunOutput 在 strip 之前未先行，建议 quality-review 确认重要错误永远优先保留。
- [Info][REGRESSION] 终端路径 appendTerminalChunk 行为保持（单 prompt 保留），事件路径才丢 prompt；clean-terminal.test.ts 已用注释区分两者，方向正确。
- [Info][REGRESSION] 验证齐：unit 93 passed / build 成功 / app 24 passed / interaction 27 passed / aiws validate + change validate ok（仅 plan 路径/步数 warn）。

## Top risks
1. 过度过滤：正常文本含 relay-run- 被误杀（中）。
2. 错误输出被 prompt 形态误判丢弃（中低）。
3. relay-store 全量切 appendTerminalChunk：存量 200k 输出语义变化，大会话需走查（低）。
4. hostd PTY 侧未动：高频 run.output 仍落盘/推送，仅前端隐藏，带宽/DB 未省（已知非目标，需在 finish 说明）。
5. PWA 缓存 stale 导致验证误判（低，已用 hard refresh 提示）。

## Next
- quality-review 补 2 用例：正常行含 relay-run- 保留；错误行 prompt 形态仍保留（或先 isImportant 再 strip）。
- spec-review 确认 WEB-061/PROB-001 双向引用落盘。
- 最小验证：`cd web && bun run test:u` / `cd web && bun run build`（已过）；E2E 已过无需重跑，除非补用例后。
