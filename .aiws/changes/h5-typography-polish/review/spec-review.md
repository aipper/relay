# Spec Review: h5-typography-polish

- [x] 绑定 WEB-086；仅改 H5（≤767px）字号/排版与 scroll-btn 位置，未改协议/store/依赖/后端/桌面字号与布局
- [x] `## Frontend plan` 为 light plan（字段 4/5 + 声明 + 冻结/non-goals）；实现与 plan 一致（11/12/14/16/24 阶梯、统计卡 2×2、详情 16/13/12、工作台 15/14/13/12、输入 16）
- [x] 需求合同三处更新（REQUIREMENTS.md / CSV / CHANGELOG），`requirements_contract.py validate` 通过
- [x] 断点与骨架冻结：不改 768/1440 桌面样式，不改 `.sl-row` 56px、不改概览/详情 DOM 结构，既有 refresh-* 语义全部保留
- [x] scroll-btn 修复落在 `ChatFeed.svelte` 的 ≤767px 规则（`bottom: calc(168px + safe-area)`），不遮挡 composer
- [x] 触控与 a11y：H5 输入 16px 防缩放、头部按钮 ≥34px、抽屉按钮 ≥40px、终端工具条 ≥36px；对比度门禁五态×明暗通过
- [x] 新增 e2e 第 5 条覆盖 H5 概览/详情/scroll-btn/抽屉/终端字号与不溢出；截图覆盖 390×844 五图 + 1440 回归
