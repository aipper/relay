# Tasks: web-060-autoscroll-resume

> Title: 输出暂停后 10s 自动恢复（WEB-060）
>
> Created: 2026-12-21T07:45:18Z

## 0. Preflight

- [x] 0.1 阅读 ws-goal/ws-plan/ws-frontend-design，核对 WEB-060 需求与 store/OutputView 现状
- [x] 0.2 创建 change `web-060-autoscroll-resume`、关联 goal `relay-backlog`、candidate queued→open、冻结 light plan
- [x] 0.3 基线：`bun run test:unit` 146 passed

## 1. 实现

- [x] 1.1 RelayStore 恢复 outputDisplayText/outputSearchMatches/outputHtml 派生并接入 10s 自动恢复状态机
- [x] 1.2 OutputView 自动滚底、滚动位置上报与暂停 badge 固定右上角
- [x] 1.3 SessionsPage/SessionDetail/WorkbenchPanel 透传 `onOutputScroll(atBottom)`
- [x] 1.4 e2e mock 长输出 + workbench 10s 自动恢复/手动滚动重置计时/无 toast 断言

## 2. 验证

- [x] 2.1 `cd web && bun run test:unit && bun run build`
- [x] 2.2 聚焦 Playwright：workbench 6 条 + refresh-transcript/layout/mobile/contrast（16 passed）
- [x] 2.3 全量 Playwright（desktop/tablet/mobile）
- [x] 2.4 ui-gate + 1440/768/390 截图（暂停/恢复）
- [x] 2.5 需求合同 WEB-060 → DONE 与 strict change check

## 3. 交付与归档

- [x] 3.1 evidence + spec/quality review + handoff-evidence，提交、归档、goal candidate completed
