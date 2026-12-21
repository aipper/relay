# Verify Report: pwa-clean-terminal

日期：2026-09-18（UTC）
分支：`change/pwa-clean-terminal`
计划：`plan/2026-09-18_11-15-00-pwa-clean-terminal.md` Phase A→B→C

## 改动

- `web/src/lib/stores/utils.ts`
  - `applyTerminalEdits`：先归一化 `\r\n`→`\n`，孤立 `\r` 保留本行重绘语义；尾部调 `collapseDuplicatePromptLines`
  - 新增 `isPromptLike`（starship/relay-run/常见提示符尾判定）
  - 新增 `collapseDuplicatePromptLines`（尾部连续重复 prompt 行折叠；非 prompt 行不动）
  - 新增 `stripAnsiForTerminal`（剥 ANSI/控制字符但保留 `\r`）
  - 新增 `appendTerminalChunk`（生产唯一入口：stripAnsi → applyTerminalEdits）
  - `sanitizeTerminalOutput` 保持原样（兼容旧调用与单测）
- `web/src/lib/stores/relay-store.svelte.ts`
  - import 切到 `appendTerminalChunk`；`#flushWsQueue` / `#envToMessage` / `loadMessages` / `backfillAfterReconnect` 四处调用点统一走唯一入口
  - `uiBlocks` 派生：`reduceToBlocks(..., { includeOutputInEvents: <runTool === "opencode"> })`（opencode 保留输出，其他工具走缺省过滤）
- `web/src/lib/blocks/reduce.ts`
  - `ReduceToBlocksOptions` 新增可选 `includeOutputInEvents`；缺省保持旧语义（`outputMode==="log" || runTool==="opencode"` 则保留输出），显式传入时优先
- 单测
  - 新增 `web/src/lib/stores/clean-terminal.test.ts`（12 用例：心跳 6 + 正常输出锁定 6）
  - `web/src/lib/blocks/reduce.test.ts` 追加 4 用例（`includeOutputInEvents=false` 隐藏非重要/保留重要 + F-1/F-2 回归锁定）
- 合同
  - `.aiws/issues/problem-issues.csv` 新增 PROB-001（DOING；Notes 双向引用 WEB-061）
  - `.aiws/requirements/requirements-issues.csv` WEB-061 Notes 回引 PROB-001

## 验证（命令 + 结果）

```bash
cd web && ./node_modules/.bin/vitest run
# 5 files passed，96 passed（修复前 clean-terminal 2 红，修复后全绿）

cd web && bun run build
# 成功（dist/sw.js + workbox 生成）

curl --noproxy "*" http://127.0.0.1:8787/health
# {"name":"relay-server","version":"0.1.0"}（复用已运行实例，未重启）

cd web && ./node_modules/.bin/playwright test tests/e2e/interaction.spec.ts tests/e2e/app.spec.ts
# 51 passed（3.1m，desktop+mobile 全过）
```

## 行为结论

- 空闲 prompt 三种心跳形态（`\r\n` 全文 / 跨 chunk 孤立 `\r` / `\n` 全文）均折叠为一行，不再堆积
- 行内 `\r` 覆盖、普通文本、tool 回显、错误输出、TUI 转义剥离均由单测锁定保留
- 事件视图（uiBlocks）默认隐藏非重要 `run.output`，重要输出（error/fatal/traceback 等）仍保留；终端 tab（outputByRun）保留完整输出
