# Spec Review: pwa-visual-polish

- [x] 绑定 WEB-084；只做 light refresh（Tokens + States），未新增页面/路由/section/store/协议/依赖
- [x] `## Frontend plan` 记录 tokens、states、breakpoints、a11y、assets、non-goals 与冻结声明
- [x] 保留 1440/1024/768/390 骨架、侧栏宽度、会话行 56px、topbar/bottom nav 切换、composer 首屏
- [x] 保留既有 e2e 选择器与断言语义；仅 tab 文案改为中文（保留 data-testid）
- [x] 修复移动端空白侧栏按钮；审批卡硬编码浅橙改双主题 token 安全色
- [x] 五态 × 明暗对比度门禁通过（refresh-contrast）
- [x] 1440/768/390 五态截图（含 1440 暗色）+ login 截图落盘；人工对照 Frontend plan 通过
