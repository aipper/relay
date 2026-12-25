# Spec Review: pwa-paper-redesign

- [x] 绑定 WEB-087 与用户确认：保留 Svelte 5 + Vite，按「纸面编辑器」方向重构 PWA；目标“好看且好用”，覆盖 1440 / 768 / 390 与明暗双主题。
- [x] 方向与 Frontend plan 冻结：D1–D5 与九字段 Frontend plan 写入 `.aiws/plan/2026-12-25-pwa-paper-redesign.md`；拒绝浅绿全屏底、深色霓虹与玻璃拟态。
- [x] Tokens/字体：`app.css` 明暗 tokens（暖纸面/墨字/单一深墨绿强调/三语义状态色）；自托管 Geist + Geist Mono（仅新增 2 个 fontsource 依赖）；字体阶梯 12/13/14/15/16/18/24（第二轮去除 11px 并统一桌面/390 同角色字号）；`--font-sans` 为 CJK 一体字体优先（第三轮移除 Geist sans，中英文同字体）；按钮 32/36/44 与 8px 圆角。
- [x] Shell/概览/侧栏：`PageShell` 顶栏去胶囊；`SessionsPage` 共享纸面画布 + 发丝线分栏；`SessionList` 宽度 320/288/280、行高 56px、选中 2px 墨绿左线；`LoginPage`/`SettingsPage`/`LaunchPage` 纸面表单统一。
- [x] 详情/聊天/工作台/审批：`SessionDetail`、`ChatFeed`、`BlocksRenderer`、`ChatInput`、`WorkbenchPanel`、`ApprovalModal`、`ContextMeter`、`TodoPanel`、`InputModal`、`StopConfirmModal` 全部按纸面方向收敛；工作台 360px + 下划线标签；用户气泡紧凑且移动端复制按钮不遮字。
- [x] 排版精修（第二轮）：全站单一 12/13/14/15/16/18/24 阶梯；所有 font-family 走 `--font-sans`/`--font-mono`；`code` 1em；桌面与 390 同角色（stat/tab/title/meta/wb-title/wb-tab/wb-label/wb-btn/input）字号一致；移动输入 16px；768–1023 项目头隐藏 host badge 避免截断。
- [x] 中英文字体一致性（第三轮）：`--font-sans` CJK 一体字体优先并移除 `@fontsource-variable/geist`，仅保留 `geist-mono` 用于代码/ID/路径；时间/混合 meta/待办来源改 sans + `tabular-nums`；侧栏行标题 max-content 不截断。
- [x] 390 H5：单列、概览统计 2×2（12/24px）、`.sl-tab` 14px、`.wb-label` 12px、`.wb-tab`/`.wb-close` 40px、输入 16px、scroll-to-latest 底部 172px 不遮挡 composer、工作台满屏抽屉、无横向溢出。
- [x] 768 断点：概览统计 2×2 发丝线卡片（641–1023px），无竖线错位；详情单列可返回；侧栏保持 280。
- [x] 非目标遵守：未改 Svelte 5/Vite、store、协议、Rust 后端、manifest、既有 testid 与功能行为；仅更新侧栏宽度导致的 2 条 e2e 断言（`refresh-layout`、`workbench`）；无 UI 组件库/CSS 框架。
- [x] 自动化与门禁：unit 155 passed、build 成功、聚焦 19 passed、第三轮回归 8 passed、全量 238 passed/80 skipped/0 failed、ui-gate 26 pass / 1 known fail（W8 SPA 壳 h1=0）、P1/P2/P3 探针通过；对比度 ≥4.5 与移动门槛由 `refresh-contrast`/`refresh-mobile` 覆盖。
- [x] 合同/证据：WEB-087 CSV 翻 DONE，CHANGELOG 记录；proposal/tasks/plan/evidence/review/handoff/.ws-change.json 完整；截图 18 张保存在 `evidence/shots/` 并人工查看。
