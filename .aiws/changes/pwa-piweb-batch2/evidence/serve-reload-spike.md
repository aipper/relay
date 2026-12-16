# Spike：改本机 opencode.json 的 model，常驻 opencode serve 是否热生效

- 日期：2026-10-15（UTC）
- 状态：**已实测，不热生效** → 推荐策略：**hostd 重拉 serve**
- 全程未发送任何 prompt（零 LLM 费用）；测试会话已删；配置已原样恢复并 diff 验证一致。

## 1. 实测环境

- 本机 opencode CLI：`v2.0.29`（`/home/ab/.opencode/bin/opencode`）
- 常驻 serve（relay hostd 拉起，各自 `--port <P> --hostname 127.0.0.1`）：
  - `127.0.0.1:33469`（hostd pid 1256831 起）+ `127.0.0.1:45237`（hostd pid 2657203 起）
  - `/global/health` 均报 `{"healthy":true,"version":"1.18.31"}`，无密码（匿名可读）
- 配置文件：`~/.config/opencode/opencode.json` → 符号链接到
  `/home/ab/code/dotfiles/opencode/opencode.json`；改前顶层 `model = aipper/deepseek-v4-flash`
- 备份：`/tmp/opencode.json.bak-20261015-180913`（改前完整备份，md5 与源一致）

## 2. 实测步骤与结果

1. 只读基线：`GET /config` 两端口均为 `model: aipper/deepseek-v4-flash`；
   新建无模型会话 `POST /session?directory=%2Ftmp` → `GET /session/:id` 显示 `model: null`
  （会话级不存默认模型，实际走 serve 内存默认）。
2. 仅改顶层 `model` → `aipper/gpt-5.5`（同 provider `aipper`，且该模型在文件内有定义；
   `small_model`/provider 等其他字段未动）。
3. 立刻 + 15 秒后复探：两端口 `GET /config` 仍为旧值 `aipper/deepseek-v4-flash`，
   磁盘文件已是新值。
4. 改后再建无模型会话 → `GET /session/:id` 仍 `model: null`（继续沿用 serve 内存旧默认）。
5. 清理：两个测试会话 `DELETE /session/:id` 均 HTTP 200；配置从备份字节恢复，
   `diff -q` 一致、md5 一致（`e351fe834d786b4f9c0c3e40449ddf0e`），文件中 `model` 回到
   `aipper/deepseek-v4-flash`。

**结论：常驻 `opencode serve` 启动后不再重读 `opencode.json`，改 `model` 不热生效，
必须重启 serve 进程新默认值才生效。**

## 3. serve 常驻进程管理代码摘录（hostd 源码）

- 拉起方：`hostd/src/opencode_serve.rs` — `ServeManager::global()`
  （`OnceLock<Arc<ServeManager>>` 单例，每 hostd 一个共享子进程）。
- 启动：`acquire()`（refcount+1、取消 linger）→ `ensure_running()` →
  `probe_healthy()`（`GET /global/health`）失败才 `start_now()`：
  `opencode serve --port <固定或随机> --hostname <serve_host()>`，
  成功后 `generation += 1`；`wait_healthy()` 等健康，超时报错并杀子进程。
- 探活/重启：后台 `probe_once()` 每 `health_interval()`（默认 5s）探测，
  仅 **crash/不健康时重启到新端口**；无任何配置文件监听或重载逻辑。
- 退出：`release()` 后 60s linger（`linger_delay()`）无 run 则 `shutdown()`（kill 子进程）。
- 会话建模：`create_session(ep, dir, title, model)`（`opencode_serve.rs:309`）—
  `model` 为 `Some` 时带 `{"providerID","modelID"}`，为 `None` 时不带，
  落到 serve 内存默认。hostd 侧 `run.opencode_model` 在起 run 时快照
  （`run_manager.rs:start_run_opencode_serve_with_id:1859`）。

## 4. 推荐策略：hostd 重拉（复用现有入口）

写默认模型 API 成功后，由 hostd 主动重启 serve，无需新拉起路径：

- 复用入口（`hostd/src/opencode_serve.rs`）：在 `ServeManager` 新增 `restart()`，
  内部复用现有 `start_now()` + `generation` 自增；或复用 `shutdown()` 后
  让下一次 `acquire()/ensure_running()` 自然重拉。
- 现有 run 已天然容忍重启，无需改会话逻辑：
  - `pump_serve_events`（`run_manager.rs:979`）检测 `generation` 变化 → 发
    `serve_restarted` 元数据 → `resume_serve_session`（`:957`）GET 不存活则
    `ensure_serve_session` 重建（沿用该 run 快照的 `opencode_model`，老 run 模型不变）。
  - `serve_send_prompt`（`:641`）遇 404 清 session 重建后重试。
- 语义：老 run 保持原模型（快照），**新 run（model=None）** 走新 serve 默认值——
  正好符合“切换默认模型”的预期。
- 注意事项：重启瞬间在途 prompt 可能失败一次（现有 404 重试覆盖）；写文件前仍需
  备份 `opencode.json`、只改 `model` 字段、失败恢复（Phase 3 后端实现要求）。
