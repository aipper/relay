# Design: pwa-piweb-batch2

> Title: PWA 对齐 pi-web（侧栏整套 + 模型切换）
>
> Created: 2026-10-15T09:54:12Z

## Context

- 参考：pi-web v0.12.1（`f83b1a502f8e434555a7153fe08e1c135dd65ca9`），只读对照笔记见 `analysis/piweb-mapping.md`。
- 现状：batch1（WEB-077）完成 token 与三组件换皮，但侧栏仍是「旧顶栏 + 单列双行卡」；模型只能在启动页选，详情头部只读。
- 时点：产品尚未上线（预上线期，2026-12-16 确认）：模型/协议/表一次设计到位，不做权宜妥协；允许断式修订（同一 change 同步 docs + 代码 + 测试），上线后冻结为 additive。
- 约束：web 端表现层为主；逻辑层只允许模型读取/切换所需的透传；协议只新增（`rpc.host.set_default_model`）；不落库密钥；不引入新依赖。

## Goals / Non-Goals

**Goals:**
- 侧栏双 tab：`Sessions | Files`（localStorage 记忆 `relay:sidebar-tab`，默认 Sessions）；Files tab 复用既有只读能力（文件读/搜索、`git status/diff`，限 `run.cwd`）。
- host 分组折叠：组头带总会话数、运行中数（`status=running`）与待审批/待输入数；折叠状态持久化（`relay.hostGroupCollapsed.v1`，复用 store 既有字段），Alt+点击全组联动。
- 会话行单行紧凑：状态圆点 + 标题 + 摘要（非 pending 时）+ 右列单一信息（待审批/待输入徽标或相对时间）；桌面悬停/右键菜单与手机底部弹层（跳转/刷新/停止，动作复用既有入口）。
- 详情头部 model 下拉：选项来自 host info 的 opencode 模型列表；切换调 `rpc.host.set_default_model` 写回本机 `opencode.json` 的 `model`（备份 + 只改该字段 + 失败恢复），回执旧/新值，失败 toast + 内联错误。
- 新增 WS-RPC `rpc.host.set_default_model`（server 只做不透明转发，hostd 执行写 + 重启 serve 使新默认生效）；`docs/protocol.md` 与 `docs/hostd-local-api.md` 同步落盘。

**Non-Goals:**
- 不做 pin/archive/rename/delete/fork/未读点（服务端无字段）；不做 Files 目录树/上传下载/终端入口/变更数徽标；不做 ChatMinimap。
- 不做服务端 project/workspace 模型（roadmap P1 卡 10 单独立项）。
- 不改既有事件类型/字段；不改详情正文结构与 token 色板；不落库密钥；不改 server 持久化逻辑。

## Decisions

- **D1 Files tab 复用 ToolsPanel**：把 `ToolsPanel` 从 SessionsPage 顶部「工具」面板移入 SessionList 的 Files tab（props 由 SessionsPage 传入，仍走既有 store 字段与回调），删除顶部 tools-bar 的「工具」按钮与重复搜索框（只保留侧栏搜索，type=search + aria-label 保持 e2e 语义）。
- **D2 折叠状态归 store**：复用既有 `relay.hostGroupCollapsed`（localStorage 持久化）与 `toggleHostGroup`，不在 SessionList 自建第二份状态；Alt+点击循环调用同一 toggle 达到全组联动，不新增 store 方法。
- **D3 菜单动作复用既有入口**：「跳转」= `selectSession`；「刷新」= 既有 `refreshAll`（主机 + 会话列表）；「停止」= 先 `selectSession` 再打开既有停止确认弹窗（不绕过二次确认，不新增 store 停止方法）。
- **D4 模型切换的 store 改动最小化**：仅新增 `setHostDefaultModel` 与 `selectedRunOpencodeStatus` 等派生字段；选中会话时用既有 `ensureStartHostTools(hostId)`（`rpc.host.info`）拉取模型列表，不新增协议或存储。
- **D5 hostd 响应形状对齐协议**：`rpc.host.set_default_model` 的成功字段（`previous_default_model`/`new_default_model`/`backup_file`/`serve_restarted`/`serve_restart_error`）放在 `data.result` 下（与 `docs/protocol.md` 及其它 RPC 一致）；失败放 `data.error`。
- **D6 serve 重拉**：`opencode serve` 不热读配置（spike 结论）；`ServeManager::restart()` 在无子进程时返回 `false`（不启动），有子进程时复用 `start_now()`（新端口 + generation 自增），活 run 保持快照模型。
- **D7 前端计划冻结**：`## Frontend plan` 追加在本 change plan 文件（`.aiws/plan/2026-10-15_17-45-00-pwa-piweb-batch2.md`），范围以 intake F1/F3 为准。

## Risks / Trade-offs

- **R1 小屏拥挤**：390 下侧栏全宽、行高 44px、菜单改底部弹层；实测无横向溢出（探针 `sw == cw`），菜单项 44px。
- **R2 旧 hostd 不认识新 RPC**：旧 hostd 会忽略未知 type → 前端 `#rpcCall` 无响应风险；当前通过 host 在线且模型列表（来自 `rpc.host.info`）存在才显示下拉缓解；协议 additive，新 client 对旧 hostd 不主动调用。遗留：通用 RPC 超时未做（记入 roadmap P2 传输硬化）。
- **R3 写坏 opencode.json**：备份 + 只替换 `model` 值 span + 写后校验 + 失败恢复（已有 12 个 hostd 单测）。
- **R4 serve 重拉影响在跑 run**：旧 run 继续持快照模型；新 run 用新默认；generation 自增让 run 感知重启。
- **R5 菜单/弹层键盘可达**：Esc 关闭、焦点入首项并还原触发器；底部弹层 `role=dialog aria-modal`。

## Migration / Rollback

- 无数据迁移（复用既有 `runs.cwd` 等字段；localStorage 新 key `relay:sidebar-tab` 缺省为 sessions）。
- 回滚：前端 `git checkout main -- web/src web/tests`；后端 `git checkout main -- hostd/src server/src docs`；`opencode.json` 从同目录 `opencode.json.bak-<ts>` 恢复；整 change 可 abandon。
