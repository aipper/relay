# 后端项目轴（卡 10 / WEB-080）验证记录 — 2026-12-17

## 交付内容

- 协议先行：`docs/protocol.md` 新增 `## Projects (M7 / WEB-080)`（数据模型、`GET /projects`、`rpc.projects.ensure/rename/archive`、`rpc.run.start project_id`、`run.started.project/project_id`、迁移/合并语义）；`docs/hostd-local-api.md` 新增 `## Projects (ensure resolver)` 解析规则与本地 `POST /projects/ensure` 示例。
- server：
  - `server/src/db.rs` 新增 `projects` 表（`UNIQUE(host_id, root_path)`）、`runs.project_id TEXT NOT NULL`、旧库幂等迁移（按 `(host_id, cwd)` 生成 folder 项目并回填、补 `projects.last_active_at`）、`runs_project_id_immutable` 更新触发器（仅迁移/合并事务内临时移除并重建）。
  - `GET /projects`（Bearer；`host_id` / `include_archived` / `q` / `limit`；按最近活跃降序；返回 `counts.total_runs/active_runs/awaiting_runs`）。
  - `rpc.projects.rename` / `rpc.projects.archive` 由 server 直接处理（离线可用、重命名幂等、归档幂等保留首次时间戳、`archived:false` 取消归档、不删 run 历史）。
  - `rpc.projects.ensure`：server 将 hostd 成功结果按 `(host_id, root_path)` 幂等 upsert，注入 `project_id` + `project`；git 根升级/合并同一 host 下位于该根内（含根本身）的 folder 项目并重绑 run 关联（保留自定义名称）；未知/离线 host 返回 `rpc.response ok=false` 错误而非静默丢弃。
  - `rpc.run.start`：接受 `project_id`（校验存在、host 归属、未归档；`cwd` 缺省补 `root_path`，显式 `cwd` 必须为绝对路径且位于 `root_path` 内）；未给 `project_id` 时由 hostd 在 run 启动时解析并在 `run.started.project` 上报，server 在持久化 run 时 upsert/绑定；`run.started` 缺有效项目绑定时不落库并记录 error（不猜 cwd 字符串）。
- hostd：
  - `fs_git::resolve_project`：canonicalize → `git rev-parse --show-toplevel` 求根（kind=git；`origin` remote 脱敏 userinfo/query；`default_branch` 先 origin/HEAD 再当前分支）→ 非 git/无 git 回退 folder。
  - WS `rpc.projects.ensure` + capabilities 列表加入 `rpc.projects.ensure`；本地 API `POST /projects/ensure` 复用同一解析器。
  - 所有 `run.started` 携带 `project` 描述符；`rpc.run.start` 收到 server 校验过的 `project_id` 时在 `run.started` 回显 `project_id`；本地 `/runs` 启动的 run 同样通过 `run.started.project` 绑定项目。

## 门禁结果

- `cargo test -p relay-server -p relay-hostd`：
  - `relay-hostd`: **41 passed**（原 37 + 4：folder 回退、git 子目录求根、远程 URL 脱敏、空/缺失/文件路径拒绝）
  - `relay-server`: **20 passed**（原 13 + 7：迁移幂等/回填/唯一键/不可改 trigger、merge/promote + 重绑、重命名/归档/计数筛选、run 冲突不改 project_id、run.start 项目绑定与 cwd 校验、未知 host 报错、描述符字段校验）
- `cargo clippy --all-targets --all-features`：退出码 0（仅既有风格告警，无新增失败）
- `cargo fmt --check`：退出码 0
- `python3 .aiws/tools/requirements_contract.py validate`：OK

## 已知设计边界

- 旧库通过 `ALTER TABLE runs ADD COLUMN project_id TEXT NOT NULL DEFAULT ''` 加列后立即事务回填；`PRAGMA table_info` 验证 `notnull=1`，运行时写入路径全部显式提供 `project_id`，DB 触发器拒绝任何修改 `runs.project_id` 的 UPDATE（迁移/合并事务内临时移除并重建）。
- `run.started` 由旧 hostd（无 `project` 描述符）上报时，server 不落库 run 行并记录 error（预上线期 server/hostd 同步升级；不做 cwd 推测兼容）。
- 归档项目不可用于新 run；历史 run/事件保留且 `GET /projects?include_archived=true` 可查。
