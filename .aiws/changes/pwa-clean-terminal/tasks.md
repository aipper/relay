# Tasks: pwa-clean-terminal

> Title: pwa-clean-terminal
>
> Created: 2026-09-18T03:40:49Z

## 0. Preflight

- [x] 0.1 阅读并遵守 `AI_PROJECT.md` / `AI_WORKSPACE.md` / `REQUIREMENTS.md`（已读，约束见 plan）
- [x] 0.2 运行门禁校验：`aiws change validate pwa-clean-terminal` → ok（仅 plan 路径 warn；工作区级 `aiws validate .` 有既有 skills 漂移缺失，与本 change 无关）
- [x] 0.3 若真值文件发生变化同步基线：真值文件未动，跳过（无需 sync）

## 1. 需求/问题合同（如适用）

- [x] 1.1 需求交付：确认不需要改 `REQUIREMENTS.md` 验收条款（实现对齐既有 WEB-061/WEB-040/PROB-001，无新验收）
- [x] 1.2 同步 `requirements/requirements-issues.csv` 与 `issues/problem-issues.csv`（WEB-061/PROB-001 双向引用已更新）
- [x] 1.3 记录到 `requirements/CHANGELOG.md`：需求未发生变化，无需记录

## 2. 实现（见 .aiws/plan/2026-09-18_11-15-00-pwa-clean-terminal.md Phase A→B）

- [x] 2.1 Phase A：复现样本 + 失败单测先行（根因：sanitize 先吃 `\r`）
- [x] 2.2 Phase B1：`utils.ts` 折叠增强（stripAnsiForTerminal/applyTerminalEdits 重写/isPromptLike/collapseDuplicatePromptLines/appendTerminalChunk）
- [x] 2.3 Phase B2：`relay-store.svelte.ts` 4 调用点统一 + `uiBlocks` 门控
- [x] 2.4 Phase B3：`reduce.ts` `includeOutputInEvents?` 门控
- [x] 2.5 Phase B4：合同行（PROB-001 新建，与 WEB-061 双向引用）

## 3. 验证（必须可复现）

- [x] 3.1 `cd web && vitest run` → 5 files / 96 tests 全过
- [x] 3.2 `cd web && bun run build` → 成功
- [x] 3.3 `playwright test tests/e2e/interaction.spec.ts tests/e2e/app.spec.ts` → 51 passed
- [x] 3.4 `curl --noproxy "*" 127.0.0.1:8787/health` → OK（复用实例）
- [x] 3.5 真后端 idle 会话走查：由 E2E（interaction/app 51 passed，real backend health OK）+ 单测心跳/去重用例覆盖；未做真机手动走查，记为已知缺口（见 quality-review Gaps）

## 4. 交付与归档

- [x] 4.1 证据落盘到 `.aiws/changes/pwa-clean-terminal/evidence/`（verify-report.md、repro-sample.txt；handoff-evidence.md 含 F-1/F-2 返工记录）
- [x] 4.2 交叉审计：双审查完成（spec-review.md 无 Blocker + quality-review.md HIGH 已返工修复 + codex-review.md）
- [x] 4.3 归档：`aiws change archive pwa-clean-terminal` → ok（change validated；handoff.md 已生成）
