# Handoff Evidence - pwa-paper-redesign

Mode: mid-flight

## One line

在保留 Svelte 5 + Vite 的前提下，把 relay PWA 按「纸面编辑器（Paper & Ink）」方向完成视觉重构（明暗 tokens、自托管 Geist、共享纸面画布、详情/工作台/审批/设置/登录与 390 H5）；第二轮按用户反馈把全站字号统一为 12/13/14/15/16/18/24 单一阶梯、字体栈全部走 token；第三轮进一步把 `--font-sans` 改为 CJK 一体字体优先并移除 Geist sans，混合中文的 meta/时间/待办来源改用 sans，保证中英文一致；协议、store、后端与既有 testid 不变。

## State chain

- 需求 `WEB-087` → change `pwa-paper-redesign`（active，revision 2）。
- Tasks `t01-plan` … `t08-landing` 全部 completed（canonical 见 `aiws task list pwa-paper-redesign`）。
- Runs：无（本 change 未创建 Core Run）。
- Review：`review/spec-review.md`、`review/quality-review.md` 全部勾选通过。
- Landing：实现与证据已提交在 `change/pwa-paper-redesign` 分支（本提交）；未合并 main、未 push、未归档。

## Evidence anchors

| Phase | Artifact |
|---|---|
| Design | `.aiws/plan/2026-12-25-pwa-paper-redesign.md`（含冻结九字段 Frontend plan）、`.aiws/changes/pwa-paper-redesign/proposal.md` |
| Implementation | `web/src/app.css`、`web/src/main.ts`、`web/index.html`、`web/src/lib/pages/*`、`web/src/lib/components/*`、`web/package.json`、`web/bun.lock` |
| Verify | `.aiws/changes/pwa-paper-redesign/evidence/verify-2026-12-25.md`、`evidence/shots/`（18 张 1440/768/390 明暗截图） |
| Review | `.aiws/changes/pwa-paper-redesign/review/spec-review.md`、`review/quality-review.md` |
| Landing | 提交在 `change/pwa-paper-redesign`（首版 `291cd29`、排版精修 `ffbedb6` + 第三轮中英文字体一致性修正，见 `git log`）；canonical tasks completed；`web/src/ui-version.json` 由提交钩子 bump |

## Behavior delta

- New：纸面编辑器视觉系统（暖纸面/墨字/单一深墨绿强调/三语义状态色）；CJK 一体 sans + 自托管 Geist Mono（代码/终端）；概览共享画布与发丝线分栏；下划线工作台标签；390 移动端字号/抽屉/触控精修；第二轮统一 12/13/14/15/16/18/24 字号阶梯与 token 字体栈（去除 11px 与所有硬编码字体栈）。
- Changed：会话侧栏宽度 1440→320、1024→288、768→280（e2e 断言同步为 318–322 / 286–290 / 278–282）；聊天用户气泡紧凑化；审批元信息 pill 去胶囊；字号统一 12/13/14/15/16/18/24；`--font-sans` 改为 CJK 一体字体；`web/src/ui-version.json` 递增。
- Unchanged：Svelte 5 + Vite、store 数据流、WS/HTTP 协议、Rust 后端、PWA manifest、既有 `data-testid` 与交互行为。

## Verification

- `cd web && bun run test:unit` → 9 files / 155 passed（第三轮最终树）。
- `cd web && bun run build` → 成功，Geist/Geist Mono woff2 本地打包。
- 聚焦 Playwright（refresh-layout/workbench/refresh-overview/refresh-contrast/refresh-mobile/refresh-transcript，desktop）→ 19 passed（第二轮）；第三轮回归 refresh-overview/refresh-layout/refresh-contrast 8 passed + 行探针通过。
- 全量 Playwright（`bun run test:e2e`）→ 238 passed、80 skipped、0 failed（10.6m，exit 0，第三轮最终树）。
- `node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs web/dist/index.html --render` → pass 26 / fail 1 / waived 0；唯一 FAIL 为既有 W8 SPA 壳 h1=0，P1/P2/P3 探针 PASS。
- `python3 .aiws/tools/requirements_contract.py validate` → OK。
- `python3 .aiws/tools/ws_change_check.py --strict --check-evidence --check-scope` → exit 0。
- `aiws validate .` → valid: true，issues: []。

## Residual

- 分支 `change/pwa-paper-redesign` 尚未合并到 `main`、尚未 push、尚未归档；合并与推送需要用户明确授权（用户当前仅要求“重构一版来看看”）。
- 登录页在空账号时按钮显示 disabled 浅色态，属既有登录校验逻辑，不是样式缺陷。
- ui-gate W8（h1 count 0）为既有 Vite SPA 壳 known fail，非本 change 引入。
- 未跑 Rust 后端测试：本 change 未改动任何 Rust/协议文件。

## Rollback

- 回滚本分支两个提交（`git revert <commit2> <commit1>`）或删除分支 `change/pwa-paper-redesign` 即可恢复旧 `app.css`、组件样式、2 条 e2e 断言与 2 个字体依赖；无数据库/协议/后端变化，无数据迁移。

## Resume

- next command（需用户验收并授权后）：`git checkout main && git merge --no-ff change/pwa-paper-redesign -m "merge change/pwa-paper-redesign: 纸面编辑器 PWA 视觉重构（WEB-087）" && git push origin main`
- in flight：change `pwa-paper-redesign`（active，revision 2）；t08-landing 完成后等待合并授权。
- uncommitted：无（若存在 `web/playwright-report/index.html`/`web/test-results/` 产物需先清理）。
- blocked on：authorization（merge/push/archive）。
- already verified：2026-12-25 第三轮最终树 unit 155 passed、build 成功、回归 8 passed、全量 Playwright 238 passed/80 skipped/0 failed（10.6m）、ui-gate 26 pass/1 known fail、18 张新截图、合同/change/aiws 校验通过；未验证 merge 后 main 树与远端 CI。
