# Quality Review: transport-hardening（SRV-002）

- 评审范围：`protocol/src/*`、`server/src/{main,db,transport}.rs`、`hostd/src/main.rs`、`web/src/lib/stores/*`、`web/src/lib/pages/PageShell.svelte`、`web/tests/e2e/{refresh-connection.spec.ts,fixtures/app.ts}`、docs
- 结论：**QUALITY PASS**（无 HIGH/CRITICAL；列出的已知非阻断项不需要在本次修复）

## 发现与加固（已修）

- **hostd 首帧时序**：`host.hello` 在 flush_spool、heartbeat、事件发送之前发送，且本地 `HostHello::validate` 先校验；若未来能力超过 16 项会在启动连接时立即失败而不是发坏帧。
- **host 连接上限与 hello 落库顺序**：先通过 `HostRegistry.register`（8 槽上限，id 精确移除），超限返回 4429 `connection_limit` 且不更新 hello 元数据；只有占用槽位的合法 hello 才写 `protocol_version/capabilities_json`。
- **host 断开事件**：按连接 id 移除，短暂多连接不会误报离线；仅当最后一槽移除才向 app 广播 `run.host_offline`（每条 active run 一条），旧连接断开不影响新连接。
- **慢客户端**：bounded mpsc + 专用 writer + CloseSignal；队列满时 `try_send` 不等待 socket，直接计数并请求 4408 close；writer 对 close 优先并带 500ms 发送上限，避免阻塞读循环；测试覆盖 220×60KB 慢读。
- **payload 预算**：为防止 server 的 output coalescer 合并多个 64 KiB 块后突破预算，在 coalescer emit/flush 后再次执行幂等预算；structured 预算用路径追踪保护原始 ≤1 KiB 字符串，单测覆盖 UTF-8 多字节边界、多长串截断、尾部数组裁剪和二次执行幂等。
- **秘密与日志**：`rpc.host.rotate_token` 不返回 token/hash、不打印 token；慢客户端/限速/无效标识只记聚合计数；移除了 hostd 旧 `run.send_input` debug 内容日志；无效 host_id 不在 DB/日志出现原值。
- **迁移**：legacy hosts 表 additive 列补齐；`hosts_token_grace_pair_insert/update` 触发器保证两槽成对；迁移和 init 幂等。
- **web 状态**：close 三态由 code+reason 联合判定（兼容 `auth_*`/`slow_client`/`idle_timeout` 等独立 reason）；`run.host_offline` 同时更新 hosts.online 与 run.host_offline 胶囊；`refreshHosts` 在主机恢复在线后清理离线标记；新 badge 颜色全部用冻结 token 的 color-mix 派生，浏览器实测对比度 ≥4.5。

## 已知限制 / 非阻断

- `cargo clippy --all-targets --all-features` exit 0，但仓库既有风格类 warning 仍存在（含 collapsible_if 等；基线本就存在此类 warning，本次未引入任何 error 或功能性警告）。
- 失败域：`run.host_offline` 仅 live 广播（不写 events）；host 重连/`/hosts` 刷新才清离线态，符合文档约定。close code 4404 作为事件 metadata 与协议常量存在，不作为 app 套接字关闭码（app 保持连接等待重连）。
- 依赖：仅 `server` dev-dependencies 增加 `tokio-tungstenite = "0.26"`（workspace 已在 hostd 使用同版本）用于 WebSocket 行为测试；无新运行时依赖。
- 部署提醒：hostd/server 必须配套重建（`host.hello` 首帧为预上线断式协议修订）。

## 结论

质量通过：实现覆盖 P2 全部八项，含行为/故障注入测试与真实浏览器渲染验证，无未清理调试代码、无秘密泄露与越权路径；可以归档。
