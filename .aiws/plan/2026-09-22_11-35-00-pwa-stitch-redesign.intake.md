# Intake: PWA 全量视觉重构（Stitch 出设计 → Svelte 手工落地）

- Status: in_discussion
- Ready for ws-plan: no
- Date: 2026-09-22

## Deep Interview

1. **Why**: 用户原话"界面太丑"。对话链路已稳定（serve 常驻、流式 delta、死会话提示），UI 成为短板。参考对象 paseo（用户指定，布局交互也照搬）。
2. **非目标（Non-goals）**:
   - 逻辑层一律不动：`web/src/lib/stores/`（relay-store、utils、过滤器）、`web/src/lib/blocks/reduce.ts`、WS 事件管线、410/stale 处理、审批流语义。
   - 不换框架（仍是 Svelte PWA），不碰 server/hostd。
   - Stitch 生成代码不直接入库，只做视觉参考。
3. **影响面**: 仅 `web/src` 表现层（`.svelte` 组件、`app.css`）；现有 vitest 105 + Playwright E2E 必须全绿（换皮不破测试）。
4. **假设**: (a) paseo 是 MIT/Apache 类开源，布局借鉴无合规问题；(b) 用户能提供 paseo 截图或接受文字版设计语言描述；(c) 深色模式为默认（待确认 Q3）。
5. **替代方案**: Stitch 代码直接入库——已与用户讨论并淘汰（逻辑重接成本 = 重写 web/，测试全废）。
6. **约束挑战**: "全量一次性"可协商——建议按屏分批落地（先会话+聊天），每批独立可验证；若坚持一次性，测试回归风险自担。
7. **优先级**: Must-have 会话列表+聊天（含审批卡片）；Should-have 终端视图+设置+登录；Nice-have 动效/空状态插画。
8. **成功度量**: 用户肉眼验收通过 + `bun run test:unit` 105 过 + Playwright desktop 全过 + 真机（用户手机）走查。
9. **风险**: (1) Stitch 设计与 Svelte 还原漂移；(2) 全量范围大，单 change 过载——预案：按屏拆多个 change；(3) paseo 布局有移动端 Expo 包袱，照搬需做 PWA 适配。

## Context

- PWA: `web/` Svelte，移动优先，server 自托管（`WEB_DIST_DIR`）或 vite dev。
- paseo 参考：`getpaseo/paseo`，`packages/app` (Expo+Web)，语义色板 background/foreground/raised/control/border/accent/mutedForeground/ring，明暗双主题，自托管同源 Web UI。
- Stitch 工具链可用（project/list/screens/design-system MCP）。

## Codebase Knowns (屏幕清点已完成 bg_a344cc9c)

- 路由：无路由库，`App.svelte` 状态切换 `LoginPage | PageShell(SessionsPage|LaunchPage|SettingsPage)`；底部 3 tab：会话/启动/设置。
- Stitch 生成清单（9 屏）：1 登录 2 会话列表（含 stats/toolbar）3 看板变体 4 会话详情头+横幅 5 聊天feed/气泡/工具卡 6 输入框 7 三个全局弹窗（审批/输入/停止，一批）8 启动页 9 设置页。Todo/Tools/诊断面板并入会话屏。
- 逻辑禁区（只读不改）: `web/src/lib/stores/*`、`web/src/lib/blocks/*`。
- LEGACY 死代码（9 个文件无渲染：`OutputView`、`XtermTerminal`、`StartRun`、`SettingsPanel`、`LoginForm`、`NavBar`、`TopBar`、`SessionSelector` + 输出 tab）——重构顺手删除，减还原面。

## Open Questions

- Q1 [frozen]: 双参考（用户先后给出两仓库地址，无截图，均从源码提炼）。
  - paseo（`getpaseo/paseo`，`packages/app/src/styles/theme.ts`）：主视觉——深绿调暗色 surface0 `#181B1A`/sidebar `#141716`/强调绿 `#20744A`（亮 `#7ccba0`）/危险红 `#c64f43`；浅色 surface0 `#ffffff`；圆角 sm2/base4/md6/lg8/xl12/2xl16/full；语义分层 surface0-4。
  - pi-web（`agegr/pi-web`，`app/globals.css`+`lib/theme.ts`）：聊天的结构与主题机制——CSS 变量主题（bg/panel/border/text/accent/user-bg/assistant-bg/tool-bg 三层气泡区分）、5 套主题（light/dark/mist/rose/pine）+ auto 跟系统（首屏前注入防闪烁）、聊天内容宽 820px/14px；渲染模式 MessageView 按类型渲染、thinking 懒加载、ChatMinimap、滚动位置保持。分工：paseo 定"长什么样"，pi-web 定"聊天区怎么画"。
  - 深色默认 paseo 绿调：surface0 `#181B1A` / sidebar `#141716` / surface1 `#1E2120` / surface2 `#272A29` / 边框 `#252B2A` / 强调绿 `#20744A`（亮 `#7ccba0`）/ 危险红 `#c64f43` / 文字 `#fafafa` / 次级 `#A1A5A4`。
  - 浅色：surface0 `#ffffff` / sidebar `#f4f4f5` / 文字 `#1a1a1e` / 强调绿同 `#20744A`。
  - 圆角：sm2 / base4 / md6 / lg8 / xl12 / 2xl16 / full；语义色板 surface0-4 + foreground/muted/border/accent/ring。
- Q2 [frozen]: A 分批。第一批：会话列表 + 聊天区（含气泡/工具卡）+ 输入框；装机验证通过后再做弹窗/启动页/设置页。
- Q3 [frozen]: 跟系统（pi-web 式 auto 机制：localStorage 存偏好 + 首屏前注入防闪烁；Stitch design system 建深浅两套 token）。
- Status: ready
- Ready for ws-plan: yes
- Next: /ws-plan（第一批 change：pwa-redesign-batch1）
- Q2 [open]: 落地节奏——按屏分批（推荐，先会话+聊天）还是一次全量？
- Q3 [open]: 默认主题——深色 / 浅色 / 跟系统？

## Resolved Questions

- R1 [frozen]: 范围 = 整个 PWA 全量重构。
- R2 [frozen]: 参考程度 = 布局交互也向 paseo 看齐。
- R3 [frozen]: Stitch 只出设计（屏幕 + design system），Svelte 手工还原，逻辑层不动。

## Frozen Decisions

- F1: Stitch 生成代码不入库。
- F2: 现有测试（vitest + Playwright）是换皮门禁，全绿才能合。

## Draft Scope

- 改：`web/src/**/*.svelte`（表现层）、`web/src/app.css`（token）。
- 不改：`web/src/lib/stores/*`、`web/src/lib/blocks/reduce.ts`、`server/`、`hostd/`。
- Stitch 侧：1 个 project + design system（paseo 语义色板）+ N 个 screen（按清点结果，每屏一次生成）。

## Draft Verify

- `cd web && bun run test:unit` → 105 passed。
- `cd web && bun run build` → 成功。
- Playwright desktop 全量 → 零失败。
- 用户真机走查（PWA 装到手机）→ 肉眼验收。

## Error States / Rollback

- Stitch 生成偏离：回退到上一版 screen（Stitch 内版本），不污染 git。
- Svelte 还原翻车：按屏 revert，该屏恢复旧组件（git checkout 对应文件），逻辑层未动故零风险。
