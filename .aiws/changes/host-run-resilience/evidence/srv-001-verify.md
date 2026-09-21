# SRV-001 Verify Evidence

Change: host-run-resilience | Req: SRV-001 | Date: 2026-09-21

## Seam 清单（所读文件）

- `server/src/main.rs`
  - `http_send_input` (L166+): auth → `resolve_host_id_for_run` → WS forward → 204; seam: run→host 路由、204 成功路径（不入库，保持不变）
  - `resolve_host_id_for_run` (L~216): `run_to_host` 内存映射 → `runs.host_id` DB → 单 host fallback；seam: 未知 run 判定点（本次改为 410 入口）
  - `handle_host_socket` (L~990+): `run.started`→`upsert_run_started`、`run.exited`→`finish_run`、`run.input`→`mark_run_running`、last_seen 更新（5s 节流）；seam: heartbeat 更新点、心跳恢复点（本次加 `unstale_runs_for_host`）
  - `handle_app_socket` WS `run.send_input` 路径：仅转发、无 410（本次不动，保持 WS 语义）
- `server/src/db.rs`: `upsert_run_started`/`mark_run_running`/`finish_run`/`get_run`/`list_runs`；seam: runs 写入点（本次新增 `mark_stale_runs_for_host`/`unstale_runs_for_host`/`host_last_seen_at`）
- `server/src/config.rs`: `Config::from_env`；seam: env 配置点（本次新增 `host_offline_stale_secs` / `RELAY_HOST_OFFLINE_STALE_SECS` 默认 60）

## 实现

- `InputTarget::{Unknown,Stale,Live}` + `classify_input_target(run, host_offline)`：未知→410 unknown_run；stale 或 host 离线→410 stale_run（并触发 `mark_stale_runs_for_host`）；正常→204 转发（语义不变）。
- `is_host_offline`: hosts_tx 在线连接优先判在线；否则 `hosts.last_seen_at` 与 `host_offline_stale_secs` 比较。
- 心跳恢复后自动取消 stale：`handle_host_socket` 连接建立后调 `unstale_runs_for_host`（stale→running）。
- 不改 spool/ack/事件协议；成功 204 路径保持现有语义。

## 验证

```
$ cargo fmt --check -p relay-server
fmt-exit=0

$ cargo test -p relay-server
test result: ok. 13 passed; 0 failed (含新增 5: classify_unknown/stale/live/offline_stale + stale_mark_and_unstale_roundtrip)

$ cargo build -p relay-server
Finished dev profile (1 pre-existing warning only)

$ cargo clippy -p relay-server --all-targets
新增代码零警告（12 warnings 均为 pre-existing，如 if_same_then_else L1307）
```
