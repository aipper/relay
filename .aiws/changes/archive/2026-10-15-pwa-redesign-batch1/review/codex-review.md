# 通用审查收敛：pwa-redesign-batch1（2026-10-02）

分支 `change/pwa-redesign-batch1`，HEAD 44b9faa（与 main 同点，零新提交）。

Triage: dual-review: required
Rationale: 准备 finish 且跨 10+ 文件
Spec review scope: 真值归因（WEB-077）、proposal/plan/tasks 一致性、scope 越界、产物完整性
Quality review scope: 组件 diff 行为回归、e2e 是否弱化、证据可信度、边界条件、生成物问题

## 双轴结论

- SPEC：**SPEC PASS WITH NOTES**（详见 `spec-review.md`）——工件齐全、真值 sha 在 sync、无 Critical；8 条 Warning 全是 finish 前可修的流程/记账缺口。
- QUALITY：**QUALITY PASS WITH NOTES**（详见 `quality-review.md`）——逻辑层零改动经独立复核成立、e2e 总体是适配非弱化、证据命令与 scripts 吻合；无 Critical。

## 主要风险（Top risks）

1. [Warning/SPEC+QUALITY] 移动端验证缺口：证据只覆盖 desktop project，改动主体却是 ≤767px 样式；mobile/tablet 未跑，真机走查无证据。——最大缺口。
2. [Warning/QUALITY] `.sl-dot` 状态 kind 死规则：CSS 用 `awaiting/awaiting_approval/exited/dead`，但 `statusLabel` 只返回 `running/warning/error/done/stale`；warning/error 落灰，amber 意图未生效。
3. [Warning/REGRESSION] 列表状态文本丢失：非 awaiting 行状态只剩 `aria-hidden` 圆点 + title；屏幕阅读器不可感知，`awaiting_input` 完全不可辨，WEB-076 死因降级为 hover tooltip。
4. [Warning/REGRESSION] host 分组头在线点 + `host-last-seen` 被移除，未在 proposal 声明，属未声明的功能性显示回退。
5. [Warning/SPEC] scope 漂移：`SessionDetail.svelte`（+187/-14）、`PageShell.svelte`、3 个 e2e spec 不在 proposal/plan 声明 scope 内，需补录或豁免。
6. [Warning/SPEC+QUALITY] `web/playwright-report/index.html` 被跟踪、每次运行改写（~567KB base64 噪音）；finish 前至少 `git checkout HEAD --` 恢复，长久应 untrack + ignore。
7. [Warning/SPEC] tasks.md 20 个 checkbox 全未勾、合同行 `Impl_Status/Evidence=TODO`、无 `aiws validate .` 落盘证据——记账滞后，finish 门禁会卡。
8. [Warning/QUALITY] 样式双写（BlocksRenderer vs ChatFeed `:global`）、SessionDetail 跨组件 `:global`+`!important` 镇压、硬编码色（dark hover 对比度 ~1.9:1）——第二批收敛。

## 下一步（Next）

最小修复清单：
- [ ] proposal Scope 补录 SessionDetail/PageShell/3 specs（或出豁免）；显式确认状态文本移除与 host 在线点/last-seen 移除是产品决策
- [ ] 修复 `.sl-dot` kind 词表（`warning`→amber 等），或确认全灰是设计意图
- [ ] `git checkout HEAD -- web/playwright-report/index.html`（本 change 内）； untrack+ignore 另起小变更
- [ ] 勾选 tasks.md 已完成项；合同行 `Evidence` 挂 verify 报告路径
- [ ] 补 mobile project 全量 + 真机走查证据（或在合同行声明降级）
- [ ] 运行并落盘 `aiws validate .`

最小验证命令：
- `git diff --stat HEAD -- web/src/lib/stores web/src/lib/blocks`（须空）
- `cd web && bun run test:unit && bun run build`
- `cd web && bunx playwright test --project=desktop --project=mobile`
- 精确 stage 提交，禁止 `git add -A`（工作树有前序 change 未跟踪产物与 `.omo/` 状态）
