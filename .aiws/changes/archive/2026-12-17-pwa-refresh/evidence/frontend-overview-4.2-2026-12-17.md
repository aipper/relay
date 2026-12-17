# 4.2 概览密度与右栏（卡 1/2）验证记录 — 2026-12-17

## 交付内容

- **统一状态胶囊**：`web/src/lib/stores/utils.ts` 与 `relay-store.svelte.ts` 的 `statusLabel` 返回 `{ label, kind, state }`；新增状态词：运行中（`running`，圆环）/ 待审批（`awaiting_approval`，三角）/ 等待输入（`awaiting_input`，菱形）/ 已结束（`ended`，方点）/ 错误（`error`，菱形描边）/ 离线（`offline`，斜线）。`app.css` 增加主题无关 `.run-state[data-state]` 文字 + CSS 形状 + 语义颜色（新增 `--state-input` 浅/深色 token），列表行与详情头统一使用。
- **会话行三列（56px）**：`SessionList.svelte` 行结构改为 `标题 / run-state 胶囊 / meta(host_label · tool · 相对时间)` 三列 grid，移除旧 `.sl-dot` 色点、cwd 摘要与两行堆叠；选中态为 `--surface-2` + 左侧 3px accent rail；侧栏头把 Sessions|Files tabs 与 `+ New Session` 收进一行（保留既有可访问名与 SessionSelector 行为）；项目组头 28px、组间距 4px、行间距 0，保证高密度。
- **概览右栏（`SessionsPage.svelte`）**：未选会话时右列改为 `.overview-pane`：工具条（主机诊断/看板）+ 统计四卡（总会话 / 活跃 / 在线主机 `online/total` / 待处理）+ 「待你处理」清单（仅显示 `awaiting_approval`/`awaiting_input`，按最近活跃降序；空时整块不渲染；点击项选中该 run）。移除了顶部旧单行 stats-strip，统计不再挤压会话列表；移动端概览保留四枚统计卡 + 工具条（`.mobile-overview-chrome`），详情态隐藏；主机诊断面板仍绑定原 RPC 行为。
- **fixture**：`web/tests/e2e/fixtures/app.ts` 支持 `/?e2e_many=1` 追加 14 条 run（分布于 3 个项目，共 17 条，含 running/awaiting_approval/awaiting_input/exited），用于 1440 首屏 ≥12 与内部滚动验证；不改变默认用例数据。
- **e2e**：新增 `refresh-overview.spec.ts`（3 例）；更新 `app.spec.ts` 状态断言为 `.run-state[data-state]`、`refresh-layout.spec.ts` 概览占位为 `.overview-pane`、`interaction.spec.ts` 待审批标签断言限定到行内胶囊（概览右栏同文案导致 strict 冲突）。

## DOM 探针（1440×960，headless Chromium）

默认 3 run：
- `doc = 1440×960`（无页面第二滚动），`.sessions-layout` at (16,61) 1408×887；`.sessions-sidebar` 400×887，`.sessions-main` 996×887，`.overview-pane` 996×887；
- `.stat-cards` 962×71（4 卡，单卡 232×71）；`.pending-panel` 962×86，`.pending-item` 962×60；
- 会话行 400×56；`.sl-groups` y=176、高=772。

`/?e2e_many=1`（17 run / 3 项目：tmp 6、relay 6、web 5）：
- 行高全部 56px；`.sl-groups` clientHeight 772、scrollHeight 1050（侧栏内部滚动生效）；
- 完整可见行数 **12**（第 12 行 bottom=912；下一行 top=946）；组高 366 / 366 / 310；
- `doc = 1440×960`。

## 门禁结果

- `cd web && bun run test:unit`：5 files / **113 passed**（statusLabel 新增/更新 5 例，含 state 字段与「等待输入」）。
- `cd web && node node_modules/vite/bin/vite.js build`：成功；CSS 98.90 kB（gzip 14.00 kB）、JS 454.49 kB（gzip 89.62 kB，map 883.46 kB），PWA precache 5 entries / 541.78 KiB；仅既有 `.chat-bubble pre` unused selector 告警。
- `cd web && ./node_modules/.bin/playwright test --project=desktop`：**56 passed**（含新增 3 例概览测试）。
- `cd web && ./node_modules/.bin/playwright test --project=tablet`：**49 passed / 7 skipped**（4 例布局 + 3 例概览固定 1440 视口测试按设计仅 desktop 执行）。
- mobile 回归子集（app/sessions/interaction/dead-session/model-switch/projects/refresh-approval/sidebar/session-switch，37 例）：**35 passed / 2 failed**（均为 4.1 已记录、留待 4.4 的既有 mobile 约束：dead-session 详情打开时列表隐藏；model-switch `.detail-meta` 在 ≤767 隐藏）。
- `python3 .aiws/tools/requirements_contract.py validate`：OK；`ws_change_check.py --strict --check-evidence --check-scope`：exit 0。
