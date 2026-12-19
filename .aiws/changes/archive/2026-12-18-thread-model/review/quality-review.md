# Quality Review — thread-model

## 结论

**QUALITY PASS WITH NOTES**（无阻断）

## 架构与正确性

- **单一归属与不变量**：Thread 归属 Project、Run 归属 Thread、Provider Session 唯一绑定在 DB 约束/触发器与 server 校验双层保证；并发恢复用事务/唯一约束收口到同一 Thread（含并发重复测试）；同一 Thread 单活动 Run 防止输入/审批/停止目标歧义。
- **投影而非复制**：Thread 消息直接投影既有 `events` 全局 id，避免双写漂移；跨 Run 分页保留 run 归属，旧历史只读；Fork 不复制源事件而走有界 Handoff Snapshot 路径，符合 ADR。
- **失败语义**：恢复/clear/Fork 均硬失败并可识别错误码，不存在静默新建或内联降级；clear 停旧 Run 失败无半成品；Fork 写快照失败不建新 Thread；自动恢复失败 409 不返回空 Run。
- **安全**：Handoff Snapshot 限长 65536、固定只读安全模板由 server 生成、hostd 原子写 0700/0600 状态目录并拒绝 symlink/坏 id/超限；日志聚合不输出 transcript/locator/token；protocol identifier 校验错误不回显值。
- **断式清理**：用户可见 `/sessions*` 移除并对 404 断言；web/start 协议不带旧 `opencode_session_id`；`rpc.sessions.*` 更名 `rpc.provider_sessions.*` 并进入 supported_rpc/capabilities；client 同步。
- **前端状态机**：`relay-store` 将 Thread 详情、活动 Run 唯一选择、恢复/clear/Fork busy/error、Provider list/search/select/restore 集中管理；输入防重、异步乱序/刷新选择有防护；纯函数抽到 `threads.ts` 便于单测。
- **可访问性与对比度**：新 UI 具备中文可访问名、`role=alert`/`aria-live` 状态、label 关联、状态不只靠颜色；三视口探针发现并修复 4 处低于 4.5 的对比度（clear 分界 meta/time、Provider badge/reason、dark 刷新链接、selected ended 胶囊），修复使用既有 token/color-mix，未引入 hex/新依赖。
- **测试工程**：in-browser fixture 重写为 Thread 模型并保留旧 API 404 断言；故障注入钩子支持恢复/clear/Fork/Provider 失败路径；测试不依赖真实 provider/网络；新 UI 覆盖三视口与 dark 探针。

## 残余风险与备注

1. **真实 OpenCode provider 集成**：自动化用 hostd 单测与 in-browser fixture 覆盖 API 契约与失败语义；真实 provider 会话扫描/恢复的真机 smoke 仍需在部署环境按既有 hostd 流程抽检（单测已覆盖 locator 校验与不回落新建，风险低）。
2. **迁移只增不删旧列**：`opencode_session_id` 作为内部迁移/回填列保留，未在用户协议暴露；后续可在确认历史数据清理后单独收敛列。
3. **Clippy 基线 warning**：`cargo clippy --all-targets --all-features` exit 0，无 error；存在既有 style warning（如 `let_unit_value`），非本 change 阻断项。
4. **计划与真值漂移**：`REQUIREMENTS.md` 在规划阶段已按基线落盘；`.ws-change.json` 的 base truth hash 已同步到当前真值，`ws_change_check.py --strict --check-evidence --check-scope` 通过。

## 收口建议

合并前保持工作区仅含本 change 文件；归档移动 `.aiws/changes/thread-model` 后补 `handoff.md`；requirements 翻 DONE 的 Evidence 指向归档 `verify-2026-12-18.md`。
