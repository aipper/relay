# Handoff — thread-model（P3 第一步：Thread / Provider Session 模型）

- 状态：**已归档 / 自动化验收通过**；`change/thread-model` ff 合并到本地 `main`（未 push）。
- 需求：`SRV-004`（server/hostd/protocol Thread/Provider Session）+ `WEB-073`（PWA Thread 生命周期）；归档后由单独提交翻 `Impl_Status=DONE`，Evidence 指向 `.aiws/changes/archive/2026-12-18-thread-model/evidence/verify-2026-12-18.md`。
- 交付：
  - 协议/数据：`threads`/`provider_sessions`、`runs.thread_id` 不可改与同 Thread 单活动 Run 约束、幂等迁移；`/threads*` 断式替换 `/sessions*`（旧路径 404）、跨 Run 消息投影与全局 `events.id` 游标；`rpc.provider_sessions.list/search/resume`；`run.context_cleared` 边界。
  - hostd：OpenCode 原生会话扫描/搜索/locator 校验/恢复（失败硬失败不回落新建）；Handoff Snapshot 原子写 Host relay 状态目录（0700/0600、不写工作区、可读校验）；`rpc.run.start` 显式新建 vs 恢复。
  - 编排：无活动 Run 自动恢复并按 `POST /threads/:id/input` 投递，失败 409 不建空 Run；clear 停旧 Run 等终态→新 Provider Session→新 Run 保留旧历史；Fork 有界快照→同 Project 新 Thread 不复制事件。
  - Web：侧栏一 Thread 一行（Project 分组）；跨 Run 时间线/Run 边界/清空分界；恢复提示/硬错与“开启新上下文”；“新上下文”“Fork 当前会话”busy/error；Launch 页 Provider Session 导入（未绑定/已绑定/不可恢复、搜索、未绑定必填 Project、恢复打开 Thread）；Run 深链 run→thread。
  - 测试/证据：Rust workspace 153 passed（protocol 30 / hostd 50 / server 67 / cli 1）；web vitest 8 files/139；vite build 成功；Playwright 全项目 202 passed / 56 skipped / 0 failed（8.3m）；1440/768/390 截图 + DOM/对比度/A11y 探针（`evidence/shots/` 24 张：7 状态 × 3 视口 + 3 张 clear 兼容命名）；`requirements_contract.py validate` OK；`ws_change_check.py --strict --check-evidence --check-scope` exit 0。
- 未运行 / 后续：
  1. 真实 OpenCode provider 恢复的真机/部署环境 smoke 未跑（自动化覆盖 API 契约、失败不回落新建与 in-browser 失败注入）；部署时需同批重建/安装 `relay-server`、`relay-hostd` 与 web dist，旧 `/sessions*` client 会失败（断式修订）。
  2. 真值 `REQUIREMENTS.md` 中 `host.hello` capabilities 上限已同步 16→32（SRV-002 文案同步）。
  3. 路线图剩余 P3 本体：**`context-events`（ADR 0012–0013）**，待新 change 规划（`run.context`/`run.compaction` 数值事件与上下文仪表）。
- 关键文件：`protocol/src/thread_model.rs`、`server/src/{db.rs,main.rs}`、`hostd/src/{provider_sessions.rs,run_manager.rs,local_api.rs}`、`web/src/lib/threads.ts`、`web/src/lib/stores/relay-store.svelte.ts`、`web/src/lib/pages/LaunchPage.svelte`、`web/src/lib/components/{SessionDetail.svelte,BlocksRenderer.svelte}`、`web/tests/e2e/{thread-model,session-fork,session-new,dead-session}.spec.ts`。
