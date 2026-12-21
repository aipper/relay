# Design: pwa-prompt-filter-v2

> 本 change 无需独立设计：沿用 pwa-clean-terminal 的事件视图过滤架构（reduce 侧 strip + 终端侧不动）。
> 唯一决策：isPromptLike 新增 v2 中段规则——`relay-run-<uuid>` 行中出现时，须同时含提示符字形（位置不限）或日期时间才判 prompt；
> 裸子串引用永不命中（F-1 锁）。误伤残余风险由 reduce 内 isImportantRunOutput 整帧保护覆盖。
