# Handoff: web-074-structured-todo

Mode: session-boundary

## Resume

- first action: read `proposal.md` / `tasks.md`, then on branch `change/web-074-structured-todo` run `aiws change advance web-074-structured-todo --to active --expected-revision 1`; start t01-design 调研 OpenCode structured todo 真实来源与字段并冻结 D1–D3
- next command: `aiws goal driver-prompt relay-backlog`（then execute the reported next action: resume_candidate web-074-structured-todo）
- plan: `.aiws/changes/web-074-structured-todo/proposal.md`, `.aiws/changes/web-074-structured-todo/tasks.md`
- entry checks: `git status --short --branch`, `aiws change show web-074-structured-todo`, `requirements-issues.csv` 第 28 行 WEB-074, `web/src/lib/stores/relay-store.svelte.ts` todos 段、`web/src/lib/components/TodoPanel.svelte`、`web/src/lib/components/WorkbenchPanel.svelte`
- carry over: WEB-032 已完成并归档（main `e3990c6`，实现 `b02816d`，全量 Playwright 226 passed / 80 skipped / 0 failed；cargo 69 passed；unit 9 files/152 passed）；当前 goal `relay-backlog` 仅剩 `web-074-structured-todo`（open, revision 2）；WEB-074 需求要求优先 OpenCode structured session todo、完成自动刷新、缺失才回落文本建议，当前 hostd/server/protocol 无 todo 实现，TodoPanel 仅 localStorage + 文本建议
- blocked on: none（用户此前已授权按 AIWS goal 推进；driver prompt 未附 authorization 文件，沿用前序用户授权的提交/合并/推送流程并在落地前复核）
