# Plan: h5-typography-polish

- Change: h5-typography-polish
- Req: WEB-086
- Created: 2026-12-21T05:38:43Z
- Scope: H5（≤767px）字号层级统一与可读性微调；不改协议、store、依赖与桌面布局

## 步骤

1. 建立 H5 字号阶梯：micro 11 / meta 12 / UI + body 14 / title 16 / input 16 / metric 24；底栏与徽章不再出现 10px。
2. 概览（390）：统计卡从四列 11/18px 改为 2×2 网格 + 12/24px；会话行标题 14、meta 12、项目名 13、tab 14。
3. 详情（390）：标题 16、头部按钮 13/34px、上下文条 12、快捷按钮 13、事件徽章与时间 12、消息正文保持 14、composer 输入 16 且占位文案一行可容纳。
4. 工作台抽屉（390）：标题 15、tab 14、表单标签 12、按钮/正文 13、输入 16；终端工具条按钮 36px/13px。
5. H5 可读性补丁：`.scroll-btn` 在 ≤767 上移至 composer 上方，避免遮挡输入框文字；补对应 e2e 断言（H5 字号与不遮挡）。

## Frontend plan

light plan（仅 H5 排版/字号层级 restyle，无新 section、无新路由、无新组件家族）。

4. **Tokens**：沿用 app.css 现有双主题颜色与间距 tokens；新增字号阶梯 tokens `--fs-micro: 11px`、`--fs-meta: 12px`、`--fs-ui: 14px`、`--fs-title: 16px`、`--fs-input: 16px`、`--fs-metric: 24px`。字对：界面 `Inter / Noto Sans SC`，等宽元信息 `Geist / Noto Sans Mono`；圆角与按钮形状沿用现有 `--radius-*` 与胶囊/圆角矩形。理由：H5 当前同时存在 10/11/12/13/15/16/18 七档，输入 16/18 与列表 11/13 对比跳变；收敛为 6 档，输入保持 16 防 iOS 自动放大。
5. **States**：继承既有 hover/focus/disabled/empty/error/success 状态，不新增状态；可测量不变量：概览统计标签 12px/值 24px；详情标题 16px；H5 头部按钮字号 13px、最小高度 34px；事件徽章/时间 12px；工作台 tab 14px、按钮字号 13px（≤640 高度 ≥40px）；composer/抽屉输入 16px；`scroll-btn` 底边位于 composer 顶边之上（不重叠）。

7. **Accessibility**：双主题文字对比度保持 ≥4.5（沿用 tokens）；所有移动输入 ≥16px 防缩放；按钮最小高度满足触控；不改变键盘路径与 aria 语义。
9. **Non-goals and freeze**：不改桌面（≥768px）字号与布局、不改概览/详情结构骨架、不改会话行 56px 与断点、不改 store/协议/依赖、不复制外部 AGPL 代码；由用户「文字大小有点不协调」直接触发并确认执行。

## Evidence

- 计划证据目录：`.aiws/changes/h5-typography-polish/evidence/`
- 计划截图：H5 390×844（浅色 overview / detail / workbench files / terminal / todos）+ 对比修复前后。
- 门禁：`bun run test:unit`、`bun run build`、聚焦 Playwright（refresh-mobile / refresh-overview / refresh-layout / refresh-contrast / workbench / sidebar）、全量 Playwright。
