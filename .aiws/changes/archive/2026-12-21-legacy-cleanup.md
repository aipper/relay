# Legacy Changes 清理记录（2026-12-21）

以下 15 个历史目录长期停留在 `.aiws/changes/` 顶层，早于 Core v0.3（无 `.aiws/core/changes` 记录），且大多已有 finish 提交或被后续 change 取代。本次仅按归档约定移动到 `.aiws/changes/archive/2026-12-21-<id>/`，不改其历史内容，避免与当前活跃工作区混淆。

| change | 处理说明 |
|---|---|
| golutra-analysis | 仅留 metrics.json，分析产物已并入 benchmarks 文档 |
| hapi-actionable-cards | 任务全完成，HST-020 审计翻 DONE |
| host-run-resilience | 已有 finish bookkeeping 提交（44b9faa），能力由后续 SERV/SSE 工作覆盖 |
| mobile-pwa-fix | 旧移动 PWA 修复，已被 pwa-refresh / pwa-visual-polish 覆盖 |
| mobile-structured-first | WEB-061 已落地，随本次审计翻 DONE |
| opencode-pwa-focus | OpenCode 聚焦/模型/session 能力后续由 opencode-serve-sdk / SRV-004 落地 |
| opencode-serve-sdk | HST-023 已落地（hostd/src/opencode_serve.rs），随本次审计翻 DONE |
| pwa-clean-terminal | 已有 finish bookkeeping 提交（6c3ff3e），PROB-001 随本次清理关闭 |
| pwa-interaction-v1 | 旧交互改版，已被 pwa-refresh / pwa-visual-polish 取代 |
| pwa-prompt-filter-v2 | 已有 finish bookkeeping 提交（fd3052b），结构化事件流已覆盖 |
| pwa-same-origin-default | 已有 finish bookkeeping 提交（a0badc0），WEB-065 已交付 |
| pwa-session-ops | 旧会话操作能力，已并入 thread-model / workbench 详情 |
| pwa-stitch-redesign | 旧视觉改版，已被 2026-12-21 视觉优化覆盖 |
| terminal-injection | 旧 PTY 注入研究，未进入当前产品范围（P5 以后） |
| web-unit-more | 单测能力已归档在 2026-09-17-web-unit-more，此为重复遗留目录 |

审计后需求合同：DONE 50 / SKIP 5 / TODO 3（WEB-032、WEB-060、WEB-074）。
