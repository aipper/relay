# Spec Review: web-060-autoscroll-resume

- [x] 绑定 WEB-060；实现覆盖 `REQUIREMENTS.md` L342-L347：默认自动滚动、暂停/继续按钮、跳到最新恢复、已暂停右上角可点恢复、暂停后从最后一次手动滚动 10s 无操作自动恢复（含按钮暂停）、恢复不 toast。
- [x] 非目标遵守：未改 ChatFeed 滚动逻辑、未改协议/API/server/hostd、未新增依赖、未改输出搜索语义与缓冲策略。
- [x] `OutputView` 未定义/空实现的 `outputDisplayText`/`outputHtml` 派生已恢复，`outputByRun` 文本与搜索高亮真正进入输出页；不恢复则自动滚动无观察对象。
- [x] 10s 计时器在 `RelayStore` 内集中管理，`selectThread`/`disconnect`/`#resetWsState` 清理，避免切会话或断线后残留。
- [x] e2e mock `?e2e_output=long` 提供 240 行输出；workbench 新用例覆盖暂停→3s 后手动滚动→8s 后仍暂停→随后自动恢复→贴底差值 ≤8px→无 `.toast`。
- [x] 既有 workbench 6 条、focused 16 条与 H5 390 回归通过；截图 1440/768/390 暂停/恢复成对；ui-gate 仅既有 W8 SPA 壳失败。
- [x] 需求合同 WEB-060 翻 DONE，CHANGELOG 记录，`requirements_contract.py validate` 通过。
