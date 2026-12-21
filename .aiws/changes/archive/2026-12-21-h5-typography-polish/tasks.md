# Tasks: h5-typography-polish

> Title: H5 字号层级统一与可读性优化
>
> Created: 2026-12-21T05:38:43Z

## 0. Preflight

- [x] 0.1 阅读 ws-frontend-design、检查现有 H5 组件字号与 e2e 约束，创建 change/分支与 light plan
- [x] 0.2 基线验证：unit/build 与 refresh-mobile 聚焦测试

## 1. 实现

- [x] 1.1 `app.css` 新增字号阶梯 tokens
- [x] 1.2 概览/侧栏 H5 字号与统计卡 2×2 布局
- [x] 1.3 详情头部/上下文条/事件元信息/composer 字号统一与 scroll-btn 不遮挡
- [x] 1.4 工作台抽屉与终端工具条 H5 字号/触控高度
- [x] 1.5 补充 H5 字号/不遮挡 e2e 断言

## 2. 验证

- [x] 2.1 `cd web && bun run test:unit && bun run build`
- [x] 2.2 聚焦 Playwright（workbench/refresh-* / sidebar）
- [x] 2.3 全量 Playwright + H5 390×844 截图 + 1440 回归
- [x] 2.4 需求合同与严格 change check

## 3. 交付与归档

- [x] 3.1 evidence + spec/quality review，提交、归档并 ff 合并 main
