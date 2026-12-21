# Spec Review: pwa-workbench-layout

- [x] 绑定 WEB-085；只做工作台式详情改版，未新增协议/后端/store/依赖，未改概览/侧栏/顶栏
- [x] `## Frontend plan` 含完整 9 字段并冻结；实现与 plan 一致（含 1440 三栏 360px、<1280 抽屉、四 tab）
- [x] 需求合同三处更新（REQUIREMENTS.md / CSV / CHANGELOG），`requirements_contract.py validate` 通过
- [x] 保留既有 e2e 语义：1440 三栏下 transcript 72ch 居中与左右留白仍满足；1024/768/390 骨架与 composer 首屏不变
- [x] 待办从 `<details>` 迁入工作台，功能不减（新增/完成/移除与 badge）
- [x] 文件/搜索/Diff/终端均复用既有 store props/actions，无重复实现；空态/错误/禁用态齐全
- [x] 键盘与 a11y：tablist 方向键、`aria-selected`、`aria-expanded/controls`、Esc 关闭并归还焦点、错误 `role=alert`
- [x] 截图 9 张覆盖 1440 明暗/收起/四 tab、1024/768/390 抽屉；不复制 Kettu AGPL 源码
