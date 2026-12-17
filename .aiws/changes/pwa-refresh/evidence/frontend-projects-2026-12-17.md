# 前端项目轴（卡 10 / WEB-080，tasks 3.3–3.4）验证记录 — 2026-12-17

## 交付内容

- `web/src/lib/stores/types.ts` / `utils.ts`：新增 `ProjectRow/ProjectCounts/ProjectGroup` 与纯函数 `buildProjectGroups`；分组只读显式 `run.project_id` / `projects.id`，缺失 `project_id` 的 run 落入 `未归属项目`（单元测试覆盖「cwd 字符串等于项目根也不归属」）。
- `web/src/lib/stores/relay-store.svelte.ts`：
  - `GET /projects?include_archived=true&limit=500`（`refreshProjects`，与 hosts/runs 一起在登录、恢复、刷新、后台重连、run 启动后调用）。
  - `rpc.projects.ensure`（`ensureProject`）、`rpc.projects.rename`（`renameProject`）、`rpc.projects.archive`（`archiveProject`，支持归档/取消归档；归档不修改 runs）。
  - 项目筛选 `selectedProjectId`（再次点击选中项目切换取消；搜索 haystack 增加项目名/根路径/remote）；项目折叠持久化 `relay.projectCollapsed.v1`；项目操作 busy/error 状态。
  - `prepareNewSessionInProject`：预填 `startHostId=project.host_id`、`startCwd=project.root_path`、`startProjectId` 并跳转启动页；归档项目拒绝新建；LaunchPage 修改 host/cwd 时清除绑定。
  - `startRun`：绑定的 project 仍匹配 host+cwd 时直接携带 `project_id`；否则当 cwd 非空时先调用 `rpc.projects.ensure` 解析项目再携带 `project_id` 启动；`dead-session` 重建保留原 run 的 host/cwd/project。
  - `#rpcCall` 支持 `hostLevel` 选项（host 级 RPC 不再附带 `run_id`）。
  - WS `run.started` 解析 server/ hostd 的 `project` 描述符与 `project_id`，即时写入本地项目表；`run.started` 被 server 在广播前注入解析后的 `project_id`（`server/src/main.rs`，配套更新 `docs/protocol.md`）。
- `web/src/lib/components/SessionList.svelte`：移除按 cwd 的旧嵌套分组；改为显式项目分组列表：项目折叠按钮、项目名+host 徽标（+已归档徽章）、running/awaiting 计数、项目筛选（`aria-pressed` + 仅显示项目 chip + 显示全部）、项目菜单（在此项目新建会话/重命名/归档|取消归档；桌面 popover、≤640 底部 sheet，Esc 关闭并归还焦点，移动 sheet 初始焦点 Cancel）、行内重命名表单（保存/取消，错误 `role=alert`）、项目加载/错误重试/空态。
- `web/src/lib/pages/SessionsPage.svelte` / `LaunchPage.svelte` / `App.svelte`：接入项目 props/回调；启动页显示目标项目提示并清除手工修改后的绑定；后台刷新包含 projects。
- `web/tests/e2e/fixtures/app.ts`：新增 `DEFAULT_PROJECTS`、sessions `project_id`、`GET /projects`、`rpc.projects.ensure/rename/archive`、`rpc.run.start` 真实携带 `project_id`/project 描述符并记录 `__e2eLastRunStart`。
- e2e：新增 `projects.spec.ts` 6 例；更新 `app.spec.ts` 主机徽标断言与 `sidebar.spec.ts` 项目分组折叠断言（保留原「分组折叠 + 计数」与行右键菜单语义）。

## 门禁结果

- `cd web && bun run test:unit`：5 files / **111 passed**（新增 `buildProjectGroups` 2 例：显式 project_id 分组排序/counts/host 标签/归档标记；无 project_id 时绝不按 cwd 猜测）。
- `cd web && node node_modules/vite/bin/vite.js build`：成功；dist CSS 91.49 kB（gzip 13.22 kB）、JS 447.86 kB（gzip 88.39 kB，map 870.74 kB），PWA precache 5 entries / 528.06 KiB；仅既有 `.chat-bubble pre` unused selector 告警。
- `cd web && ./node_modules/.bin/playwright test tests/e2e/projects.spec.ts --project=desktop`：**6 passed**。
- desktop 回归子集（app/sidebar/interaction/dead-session/refresh-approval/model-switch/session-new）：**29 passed**。
- 全量 `./node_modules/.bin/playwright test`（desktop + tablet + mobile，147 tests）：**143 passed / 4 failed**；desktop 与 tablet 全通过，4 项失败全部位于 mobile 且为本批之前既有布局/验收约束（不属于 3.3/3.4 改动路径）：
  1. `dead-session.spec.ts` mobile：详情打开时既有 `.sessions-sidebar.hidden { display:none }` 使 `.sl-row[data-stale="1"]` 不可见（移动抽屉/详情布局待 4.1/4.4）。
  2. `interaction.spec.ts`「切换到主机视图」mobile 与 `sessions.spec.ts`「登录后显示导航栏」mobile：mobile 会话页不渲染桌面 `tools-bar`（含「主机诊断」），故找不到匹配 `主机` 的按钮（既有移动布局，待 4.1/4.4）。
  3. `model-switch.spec.ts` mobile：`.detail-meta` 在 ≤767px 隐藏导致 `host-default-model` 不可见（batch2 已记录并接受为 desktop e2e 验收项，待 4.4 移动详情头改造）。
- `cargo fmt --check`、`cargo clippy --all-targets --all-features`（exit 0，仅既有告警）、`cargo test -p relay-server -p relay-hostd`（20 + 41 passed，含新 `run.started` 注入后的编译/测试回归）。
- `python3 .aiws/tools/requirements_contract.py validate`：OK；`ws_change_check.py --strict --check-evidence --check-scope`：exit 0。

## 备注 / 后续

- 本切片未做视觉截图与 11 卡布局/性能验收（属于 4.x/5.x/6.2）；项目轴 UI 复用了既有 token，新增项目菜单/重命名/空态/错误态样式，最终 1440/768/390 五态截图与 DOM 探针在布局阶段统一采集。
- 4.4 移动端改造时应一并处理上述 4 项既有 mobile Playwright 失败，确保全量 `bunx playwright test` 零失败。
