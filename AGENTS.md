# Repository Guidelines

<!-- aiws:scaffold:begin -->
## AIWS 工作规则

> 本块由 `aiws init` / `aiws update` 维护，**块内改动会被覆盖**。项目规则请写在块外（下方）。

**真值优先级**：`AI_PROJECT.md` > `REQUIREMENTS.md` > `AI_WORKSPACE.md` > `.aiws/core/` >
`.aiws/changes/<change-id>/`（人读投影，不是第二权威）。

- `.aiws/core/` 是唯一机器可读真值，禁止手改；写入只经 `aiws change` / `aiws task` / `aiws run`。
- 每个实现绑定 `change/<change-id>` 分支：`aiws change create` → `aiws change advance --to active --expected-revision <n>`。
- build / test / lint 未跑完，不得提交、合并或发布。
- 不得写入 secrets、token、私钥或 `.env*`。
- 不得隐式启动 daemon、watcher、网络或后台服务。
- 前端改动（新建/改版页面，或改 `*.html`、`*.css`、`*.tsx`、`*.vue`、`*.svelte` 的页面与组件）：按 `ws-frontend-design` 先在 `.aiws/plan/<date>-<change-id>.md` 写 `## Frontend plan` 并冻结，再动标记；纯样式微调只写 Tokens 与 States，并标一句「light plan」。
- 页面交付前给 1440/768/390 截图并与计划逐条对照；跑不了的检查在 evidence 写明原因。

### 回答形状（面向人的回复）

- 第一行给结论或下一步动作，不写「让我先看看」这类开场。
- 多步任务用编号，一步一个可执行动作。
- 结尾给一个具体下一步，不写「还需要什么随时说」。
- 报错只说三件事：在哪、期望 vs 实际、怎么修。
- 只约束展示顺序；evidence、日志、阻断项照实全列，不因简洁删项。

常用入口：`aiws status`、`aiws validate`、`aiws verify`、`aiws change list`。
<!-- aiws:scaffold:end v4 -->

## Overview

This repo is a multi-component system to run AI coding CLIs on host machines and manage them remotely from a PWA.

- **`server/` (Rust)**: central controller (auth, routing, storage, WebSocket for PWA and hosts)
- **`hostd/` (Rust)**: host daemon (PTY process runner, event spool, connects outbound to `server`)
- **`cli/` (Bun)**: local command wrapper (starts runs via `hostd`, does not directly own tool processes)
- **`web/` (Svelte PWA)**: mobile-friendly UI (runs list, live logs, approve/deny/input)
- **`docs/`**: protocols, API notes, operational docs

## Build, Test, and Dev Commands

Rust (workspace):

- `cargo fmt` / `cargo fmt --check`: format Rust code
- `cargo clippy --all-targets --all-features`: lint Rust code
- `cargo test`: run Rust tests

Bun CLI:

- `cd cli && bun install`: install dependencies
- `cd cli && bun run dev`: run CLI in dev mode (if provided)

Web (Svelte PWA):

- `cd web && bun install`: install dependencies
- `cd web && bun run dev`: start dev server
- `cd web && bun run build`: build production assets

## Coding Style & Naming

- Keep changes scoped; avoid refactors unless required.
- Rust: `rustfmt` + clippy-clean; prefer explicit types at API boundaries.
- TypeScript: `eslint`/`prettier` if configured; keep file/module names kebab-case, exports named.
- Event types are stable API: add new fields compatibly; never remove/rename without a version bump.

## Testing Guidelines

- Prefer fast unit tests for pure logic (redaction, protocol parsing, routing).
- Add integration tests for host↔server event flow when stable.
- Test names should describe behavior (e.g., `redacts_bearer_tokens`).

## Commit & PR Guidelines

- Use clear, scoped messages (e.g., `server: add ws auth`, `hostd: spool ack logic`).
- PRs should include: what changed, how to verify, and any rollback steps.

## Security & Configuration

- Never commit secrets. Keep runtime config in `conf/env` (or `.env`) and add to `.gitignore`.
- Log retention is short by default (3 days). Inputs are stored **redacted**; raw input storage is off by default.


# fast-context MCP 工具使用指南
# AI 语义代码搜索工具使用优先级

## 核心原则
**任何需要理解代码上下文、探索性搜索、或自然语言定位代码的场景，优先使用 `mcp__fast-context__fast_context_search`**

## 使用场景

### 1️⃣ 必须用 fast_context_search
- 探索性搜索（不确定代码在哪个文件/目录）
- 用自然语言描述要找的逻辑（如"XX部署流程"、"XX事件处理"）
- 理解业务逻辑和调用链路
- 跨模块、跨层级查询（如从 router 追到 service 到 model）
- 新任务开始前的代码调研和架构理解
- 中文语义搜索（工具支持中英文双语查询）

### 2️⃣ 根据需求选择工具
- **语义搜索 / 不确定位置** → `fast_context_search`（返回文件+行号范围+grep关键词建议）
- **精确关键词搜索** → Grep
- **已知文件路径，查看内容** → Read
- **按文件名模式查找** → Glob
- **编辑已有文件** → Edit

### 3️⃣ fast_context_search 参数调优
- `tree_depth=1, max_turns=1` — 快速粗查，适合小项目或初步定位
- `tree_depth=3, max_turns=3`（默认）— 平衡精度与速度，适合大多数场景
- `max_turns=5` — 深度搜索，适合复杂调用链追踪
- `project_path` — 指定搜索的项目根目录，默认为当前工作目录
