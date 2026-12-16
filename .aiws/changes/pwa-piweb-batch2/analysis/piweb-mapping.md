# pi-web → relay 侧栏对照映射（Phase 1 只读产出）

> 本文档为只读源码对照，不含业务代码改动。pi-web 代码未入库 relay，
> 参考克隆位于 `/tmp/pi-web-ref`（用完可删）。

## 1. pi-web 版本冻结信息

- Repo：`https://github.com/agegr/pi-web.git`
- Tag：`v0.12.1`（最新正式 release，已排除 `*-beta.*` / `*-fork` 后缀）
- Commit：`f83b1a502f8e434555a7153fe08e1c135dd65ca9`（`2026-10-13 Release v0.12.1`）
- 对照文件：`components/SessionSidebar.tsx`（2891 行）、`components/SessionTree.tsx`
  （1071 行）、`components/SidebarMenu.tsx`（776 行）、`components/ChatInput.tsx`
  （模型/工具控制行，约 2400–2560 行）、`components/ProjectWorktreePicker.tsx`
  （600 行）；另及 `lib/sidebar-prefs.ts`、`lib/session-tree.ts`、
  `lib/sidebar-actions.ts`、`hooks/useFilesPlacement.ts`、`hooks/useIsMobile.ts`、
  `lib/panel-layout.ts`、`components/ChatWindow.tsx`（ChatMinimap 挂载点）、
  `components/FileExplorer.tsx`（能力清单）。

## 2. pi-web 侧栏结构摘要

- **双 tab**：`SidebarTab = "sessions" | "files"`（`lib/sidebar-prefs.ts:36`），
  localStorage `pi-web:sidebar-tab` 记忆，默认 `sessions`。桌面另有
  `filesPlacement: "below" | "tab"` 设置（`hooks/useFilesPlacement.ts`，
  key `pi-web:sidebar-files-placement`，默认 `below` 即文件区堆在会话下方）；
  **手机恒为 tabs**（`stacked = !isMobile && filesPlacement === "below"`）。
- **Files tab 内容** = `FileExplorer`（目录树：`onOpenFile` 打开文件、
  `/api/files/…?type=download` 下载、`uploadFiles` 上传、删除/重命名、
  `showIgnoredFiles` 开关 key `pi-web:sidebar-files-show-ignored`、刷新）+
  头部工具行（打开终端、文件管理器、上传、刷新、显示忽略文件）+
  变更数徽标（`changesCount` → tab 上 `sidebar-tab-count`）+
  `ProjectWorktreePicker`（project 菜单 + worktree 菜单 + New-worktree 表单 +
  脏 worktree 删除确认，手机用 sheet）。
- **项目分组折叠**：分组键为**服务端计算的稳定 `projectKey`**
  （`familyProjectKey` → `workspaceKeyOf`，注释明确“never derive OS path
  semantics”）；组头 = chevron + 项目名（+ pin 图标）+ **折叠时才显示**
  `ActivitySummary`（running/unread 计数）+ 右侧 `+`（组内新建）与 `⋯`
  （组菜单）；折叠状态持久化 `pi-web:sidebar-groups-v2`（上限 300 项），
  Alt+点击全组联动。另有 pinned 分区（可折叠）、show-more 分页、archive 视图。
- **会话行**（`SessionRowView`）：标题（`name || firstMessage 前 50 字符 || id 前 12`）
  + worktree branch 徽标（`⑂ branch`）+ **右列只显示一件事**
  （awaiting 琥珀点 > running spinner > unread 蓝点 > pinned 显示项目名 /
  archive 显示归档时间 / 默认相对时间）+ 桌面 hover 快捷归档/恢复
  （运行中无）+ `⋯` 菜单钮。行本体是 `<a href=sessionDeepLink>`（中键/新标签页
  打开），无文件的 transient 会话退化为 `<button>`。删除确认与重命名均为
  **行内替换**（`DeleteConfirm` / `RenameInput`）。
- **菜单**（`SidebarMenu`）：桌面锚定弹出，手机 `sheet=true` → **底部弹层**
  （`sidebar-sheet-layer` + backdrop，`role=dialog aria-modal`，Cancel 按钮，
  打开时焦点给 Cancel）；≥8 项自动过滤框；快捷键 P/R/F/U/A/D/T。
  会话菜单（`sessionMenuEntries`，`lib/sidebar-actions.ts:40`）：
  pin/unpin、rename、fork、mark-read/mark-unread、archive（运行中禁用）、
  open-new-tab、delete；组菜单：pin/unpin-project、rename/reset、move-up/down、
  删除项目会话（含 running 提示）。
- **状态来源**：`runningIds`（轮询 `/api/sessions` + `/api/agent/running` 的
  awaitingIds）；**`unreadIds` 是纯客户端 localStorage**
  （`pi-web:unread-session-ids`，`SessionSidebar.tsx:286,524`，选中/已读清除，
  后台完成经 `onBackgroundTaskDone` 提示音）——**服务端无未读字段**。
- **宽度/断点**：默认 260、可拖拽 180–480（`lib/panel-layout.ts`，
  记忆 key `pi-sidebar-width`）；手机断点 `max-width:640px`
  （`hooks/useIsMobile.ts`，窄手机 480px），手机侧栏为 drawer。
- **ChatMinimap**：挂 `ChatWindow` 右侧宽 36px，仅桌面且非滚动恢复时渲染
  （`ChatWindow.tsx:1325`）。
- **ChatInput 控制行**：左 = 附件 + `ModelSelector`（`modelOptions/model/modelError/
  onModelChange`，`modelSwitching` busy，`defaultModel` + 星标默认）；
  右 = thinking 下拉 + tools preset + compact + sound（idle），Stop + sound
  （streaming）；手机右侧收进 moreControls 弹出层。模型切换经 `onModelChange`
  回调上抛。
- **ProjectWorktreePicker**：受控组件，`{project, worktrees}` + 回调
 （`onPick/onCreateWorktree/onRemoveWorktree…`），选择结果**回调状态提升**
  给调用方（侧栏 cwd + 新会话上下文条），非 URL 携带。

## 3. relay 现状摘要

- `web/src/lib/components/SessionList.svelte`（476 行）：顶栏品牌 + Agent Live +
  刷新；搜索框；`SessionSelector` 新建；**两层分组** host（`runGroups`，
  `host_id`，显示 `display_name` + 会话数，折叠仅内存）→ 项目层
  （`groupByProject` 按 **cwd 字符串**分组，仅 `projects.length>=2` 时显示，
  折叠仅内存）；会话卡片为双行卡（状态点 + 标题 / tool·pending_op·summary·时间
  + `›`）。无 tab、无菜单、无未读、无 pin/archive/rename/delete/fork、无文件区。
- `web/src/lib/pages/SessionsPage.svelte`（布局部分 389–410 行）：
  stats-strip + tools-bar（工具/主机诊断/看板 + 搜索）+ `ToolsPanel` 页面级条件
  渲染 + `sessions-layout` 网格（单栏；≥768px 且有详情时
  `clamp(280px,34vw,340px)+1fr`，可左右互换）；手机详情打开时侧栏直接 hidden
  （非 drawer）。
- `web/src/lib/components/ToolsPanel.svelte`（75 行）：纯手输表单——文件读取
  （`filePath→fileContent`）、搜索（`searchQuery→searchMatches`）、Git
  （status/diff + `gitDiffPath`）。无目录树、无点击浏览、无上传下载、无变更徽标。
- 数据层：`RunRow`（`web/src/lib/stores/types.ts:4`）**无 unread 字段**，
  后端无 pin/archive/rename/fork/delete 能力；`statusLabel` 覆盖
  running/awaiting_approval/awaiting_input/exited/stale；
  `isMobile` 由 `App.svelte` 的 `matchMedia("(max-width:640px)")` 驱动
  （与 pi-web 同断点）。

## 4. 逐块映射表（判定：照搬 / 适配 / 不做）

| # | pi-web 结构 | relay 数据/组件/文件 | 判定与说明 |
|---|---|---|---|
| M1 | Sessions\|Files 双 tab + `pi-web:sidebar-tab` 记忆 | `SessionList.svelte` 顶部加 tab（记忆 key 另取如 `relay:sidebar-tab`）；Files 面板挂文件区 | **照搬**（交互语义），样式用 relay token 适配 |
| M2 | `filesPlacement` below/tab 设置 | 无对应 | **不做**：首批只做 tabs；below 堆叠增布局复杂度，手机恒 tabs 已覆盖；可转下批 |
| M3 | 项目分组折叠 + 组头计数 + 持久化（v2 key/300 上限/Alt 联动） | `runGroups`（host 层）+ `groupByProject`（cwd 层）；计数 `sl-count` 已有会话数，运行中数可由 `status==="running"` 派生 | **适配**：分组键沿用 `host_id + cwd`（relay 无服务端 projectKey，不自创语义）；折叠改 localStorage 持久化；Alt 联动照搬 |
| M4 | 未读点/未读计数（`unreadIds`） | `RunRow` 无字段，事件协议无字段 | **不做**：服务端无未读字段（pi-web 自身也是纯 localStorage 标记，跨设备不同步）；如需对齐，用“选中清除 + 手动 mark-read/unread”客户端方案转下批 |
| M5 | 会话紧凑行（单标题 + 右列单一 meta + branch 徽标 + hover 快捷归档） | `sessionCard` snippet（`SessionList.svelte:100`）+ `statusLabel` | **适配**：改紧凑单行，右列取 running spinner / 待审批·待输入 / 相对时间三者其一；branch 徽标**不做**（relay 无 worktree 概念）；快捷归档**不做**（无 archive 后端） |
| M6 | 会话 `⋯` 菜单 + 右键 + 手机 bottom sheet（含焦点/Cancel/过滤语义） | 新建轻量菜单组件（建议 `SessionMenu.svelte`） | **适配（容器）/ 不做（菜单项）**：容器照搬 sheet 语义；pin/archive/rename/fork/delete/open-new-tab 均**不做**（后端无对应能力，relay 无会话深链接路由）；首批若无可用项，整个菜单推迟到有后端能力时 |
| M7 | 手机 drawer + 底部弹层 | `SessionsPage.svelte` 手机 `hidden` 切换 + `App.svelte` 640px 断点 | **适配**：手机侧栏改为 drawer 覆盖（照搬行为，断点已一致）；弹层随 M6 容器 |
| M8 | 侧栏宽 260 + 拖拽（180–480 + 记忆） | `sessions-layout` 网格 `clamp(280px,34vw,340px)` | **适配**：默认宽向 260 对齐 + 宽度记忆；拖拽手柄为 Nice，可选 |
| M9 | Files tab：目录树 / 上传下载 / 终端入口 / 忽略开关 / 变更徽标 / ProjectWorktreePicker | `ToolsPanel.svelte`（读取/搜索/Git） | 见 §5；目录树、上传下载、终端、变更数、Picker 均**不做**（需 hostd 新 API/字段，超出侧栏批范围） |
| M10 | ChatMinimap 入口（ChatWindow 右 36px，桌面 only） | 无对应 | **不做**：首批范围=侧栏（intake F1），且 relay 输出渲染与 pi-web 消息结构不同；转聊天批 |
| M11 | ChatInput 模型/思考/工具控制行 | 模型下拉同批（intake F3：放**详情头部**，非输入行——位置与 pi-web 不同，特此注明） | 模型下拉**适配**（位置改详情头部）；thinking/tools preset/sound/附件**不做**（relay 无对应后端概念） |
| M12 | 侧栏内搜索框 | `SessionList.svelte:86` 搜索 + tools-bar 搜索（两处并存） | **照搬**（侧栏内保留搜索）；顺带去重两处搜索为适配项，不得改搜索语义 |
| M13 | stats-strip / 底导 / 看板 | relay 特有（pi-web 无对应） | 非对齐范围，原样保留 |

## 5. Files tab ↔ ToolsPanel 对应关系

| pi-web Files 能力 | ToolsPanel 现有能力 | 判定 |
|---|---|---|
| FileExplorer 目录树点击浏览 | 无（手输 `filePath` 读取） | **不做**（需 hostd 文件树 API，后端新增超出本批） |
| 打开文件 `onOpenFile` / 下载 `/api/files/…?type=download` | 仅文本读取展示 | **不做**（无下载通道） |
| `uploadFiles` 上传 | 无 | **不做** |
| 头部工具行：终端 / 文件管理器 / 刷新 / 忽略开关 | 无（刷新=整页 `refreshAll`） | **不做** |
| 变更数徽标 `changesCount` | 无字段 | **不做**（无服务端字段，同 M4 原因） |
| ProjectWorktreePicker + 新会话上下文条 | `SessionSelector` / LaunchPage（无 worktree 概念） | **不做** |
| 文件读取 / 内容搜索 / Git status-diff | `filePath→fileContent` / `searchQuery→searchMatches` / `gitStatus+gitDiff` 全有 | **适配**：Files tab 内复用这三块能力，仅做紧凑展示改造，不增新后端调用 |
