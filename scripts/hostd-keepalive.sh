#!/usr/bin/env bash
#
# hostd-keepalive.sh — relay-hostd 自重启保活 wrapper（HST-024）
#
# 面向无 systemd 的机器（或配合 systemd ExecStart 使用 `run` 子命令）。
# 崩溃后自动拉起（指数退避），监督者自身日志落盘，支持 start/stop/status。
#
# 用法：
#   hostd-keepalive.sh run      # 前台监督循环（不会返回；收 SIGTERM/SIGINT 时停掉子进程并退出）
#   hostd-keepalive.sh start    # 后台启动监督者（写 pidfile）
#   hostd-keepalive.sh stop     # 停止监督者（含其拉起的 hostd 子进程）
#   hostd-keepalive.sh status   # 查看是否在跑
#
# 配置（全部经环境变量传入；脚本内不写任何 secret 明文）：
#   HOSTD_BIN            hostd 二进制路径（默认：PATH 中的 relay-hostd，否则仓库 target/debug/relay-hostd）
#   SERVER_BASE_URL      server 地址，如 ws://127.0.0.1:8787（默认同左）
#   HOST_ID              本机 host 标识（默认 host-dev；生产务必改）
#   HOST_TOKEN           host 鉴权 token（无默认值；未设置则透传空，由 hostd/服务端报错，切勿写死在此）
#   LOCAL_UNIX_SOCKET    hostd 本地 socket（默认 /tmp/relay-hostd.sock）
#   SPOOL_DB_PATH        spool DB 文件（默认 ./data/hostd-spool.db）
#     ⚠ 多 hostd 实例同机运行必须各自指定不同 SPOOL_DB_PATH，共用一个文件会
#       SQLITE_BUSY 静默丢行（2026-09 线上事故教训）。
#   HOSTD_LOG_PATH       hostd 子进程 stdout/stderr 落盘路径（默认与监督日志同目录 hostd.log）
#   RUST_LOG             日志级别（默认 warn）
#   KEEPALIVE_PID_FILE   pidfile（默认 ${XDG_RUNTIME_DIR:-/tmp}/relay-hostd-keepalive.pid）
#   KEEPALIVE_LOG        监督者日志（默认 <HOSTD_LOG_PATH 目录>/hostd-keepalive.log）
#   KEEPALIVE_BACKOFF_MAX  重启退避上限秒数（默认 30）
#
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

HOSTD_BIN="${HOSTD_BIN:-$(command -v relay-hostd 2>/dev/null || echo "$SCRIPT_DIR/../target/debug/relay-hostd")}"
export SERVER_BASE_URL="${SERVER_BASE_URL:-ws://127.0.0.1:8787}"
export HOST_ID="${HOST_ID:-host-dev}"
# HOST_TOKEN 故意不给默认值：避免 secret 落盘；未设置时 hostd 将按自身默认处理
# （dev-token）并由 server 端 TOFU/鉴权报错，运维可从日志发现。
export HOST_TOKEN="${HOST_TOKEN:-}"
export LOCAL_UNIX_SOCKET="${LOCAL_UNIX_SOCKET:-/tmp/relay-hostd.sock}"
export SPOOL_DB_PATH="${SPOOL_DB_PATH:-$SCRIPT_DIR/../data/hostd-spool.db}"
export RUST_LOG="${RUST_LOG:-warn}"

LOG_DIR="$(dirname -- "${HOSTD_LOG_PATH:-$SCRIPT_DIR/../data/hostd.log}")"
export HOSTD_LOG_PATH="${HOSTD_LOG_PATH:-$LOG_DIR/hostd.log}"
KEEPALIVE_LOG="${KEEPALIVE_LOG:-$LOG_DIR/hostd-keepalive.log}"
KEEPALIVE_PID_FILE="${KEEPALIVE_PID_FILE:-${XDG_RUNTIME_DIR:-/tmp}/relay-hostd-keepalive.pid}"
BACKOFF_MAX="${KEEPALIVE_BACKOFF_MAX:-30}"
# 子进程存活超过该秒数即视为稳定，退避计数清零。
STABLE_SECS=60

log() {
  local line="[$(date -u +%FT%TZ)] keepalive $*"
  echo "$line"
  # start 子命令已把本监督者的 stdout 接到 KEEPALIVE_LOG，此时不再重复 append。
  if [[ "${KEEPALIVE_STDOUT_IS_LOG:-0}" != "1" ]]; then
    # shellcheck disable=SC2094
    echo "$line" >>"$KEEPALIVE_LOG" 2>/dev/null || true
  fi
}

need_bin() {
  if [[ ! -x "$HOSTD_BIN" ]]; then
    echo "hostd binary not found/executable: $HOSTD_BIN" >&2
    echo "hint: set HOSTD_BIN=/path/to/relay-hostd or run 'cargo build -p relay-hostd'" >&2
    exit 1
  fi
}

pid_alive() {
  [[ -n "${1:-}" ]] && kill -0 "$1" >/dev/null 2>&1
}

cmd_status() {
  if [[ -f "$KEEPALIVE_PID_FILE" ]]; then
    local pid
    pid="$(cat "$KEEPALIVE_PID_FILE" 2>/dev/null || true)"
    if pid_alive "$pid"; then
      echo "running (pid $pid, pidfile $KEEPALIVE_PID_FILE)"
      return 0
    fi
    echo "stale pidfile $KEEPALIVE_PID_FILE (pid ${pid:-?} not alive)"
    return 1
  fi
  echo "not running (no pidfile $KEEPALIVE_PID_FILE)"
  return 1
}

cmd_start() {
  if [[ -f "$KEEPALIVE_PID_FILE" ]]; then
    local old_pid
    old_pid="$(cat "$KEEPALIVE_PID_FILE" 2>/dev/null || true)"
    if pid_alive "$old_pid"; then
      echo "already running (pid $old_pid)"
      return 0
    fi
    rm -f "$KEEPALIVE_PID_FILE"
  fi
  need_bin
  mkdir -p -- "$(dirname -- "$KEEPALIVE_PID_FILE")" "$(dirname -- "$KEEPALIVE_LOG")" "$(dirname -- "$HOSTD_LOG_PATH")" "$(dirname -- "$SPOOL_DB_PATH")"
  # 透传当前环境（含 SERVER_BASE_URL/HOST_ID/HOST_TOKEN 等）给后台监督者。
  # KEEPALIVE_STDOUT_IS_LOG=1 告诉 run：stdout 已接到 KEEPALIVE_LOG，log() 无需再 append（防重复行）。
  export KEEPALIVE_STDOUT_IS_LOG=1
  nohup "$0" run >>"$KEEPALIVE_LOG" 2>&1 &
  local pid=$!
  echo "$pid" >"$KEEPALIVE_PID_FILE"
  echo "started keepalive pid $pid (log $KEEPALIVE_LOG)"
}

cmd_stop() {
  if [[ ! -f "$KEEPALIVE_PID_FILE" ]]; then
    echo "not running (no pidfile $KEEPALIVE_PID_FILE)"
    return 0
  fi
  local pid
  pid="$(cat "$KEEPALIVE_PID_FILE" 2>/dev/null || true)"
  if ! pid_alive "$pid"; then
    echo "stale pidfile, removing $KEEPALIVE_PID_FILE"
    rm -f "$KEEPALIVE_PID_FILE"
    return 0
  fi
  kill -TERM "$pid" 2>/dev/null || true
  for _ in $(seq 1 100); do
    pid_alive "$pid" || break
    sleep 0.1
  done
  if pid_alive "$pid"; then
    echo "SIGTERM ignored, sending SIGKILL to $pid" >&2
    kill -KILL "$pid" 2>/dev/null || true
  fi
  rm -f "$KEEPALIVE_PID_FILE"
  echo "stopped keepalive pid $pid"
}

# 前台监督循环：永不主动退出（除非收到 TERM/INT，此时停子进程后退出 0）。
cmd_run() {
  need_bin
  mkdir -p -- "$(dirname -- "$KEEPALIVE_LOG")" "$(dirname -- "$HOSTD_LOG_PATH")" "$(dirname -- "$SPOOL_DB_PATH")"
  if [[ -z "${HOST_TOKEN:-}" ]]; then
    log "WARN HOST_TOKEN is empty; hostd will use its built-in default and may fail server auth (set HOST_TOKEN env)"
  fi
  log "start bin=$HOSTD_BIN server=$SERVER_BASE_URL host_id=$HOST_ID sock=$LOCAL_UNIX_SOCKET spool=$SPOOL_DB_PATH hostd_log=$HOSTD_LOG_PATH"

  CHILD_PID=""
  STOP_REQUESTED=0
  on_signal() {
    STOP_REQUESTED=1
    if [[ -n "$CHILD_PID" ]] && pid_alive "$CHILD_PID"; then
      log "signal received, stopping hostd child pid $CHILD_PID"
      kill -TERM "$CHILD_PID" 2>/dev/null || true
    fi
  }
  trap on_signal TERM INT

  local backoff=1
  while true; do
    if [[ "$STOP_REQUESTED" == "1" ]]; then
      log "stop requested, exiting supervisor"
      return 0
    fi
    local started_at now code
    started_at="$(date +%s)"
    log "launch hostd (backoff ‖ reset after ${STABLE_SECS}s stable)"
    set +e
    "$HOSTD_BIN" >>"$HOSTD_LOG_PATH" 2>&1 &
    CHILD_PID=$!
    wait "$CHILD_PID"
    code=$?
    set -e
    CHILD_PID=""
    if [[ "$STOP_REQUESTED" == "1" ]]; then
      log "hostd stopped by supervisor (exit=$code), exiting"
      return 0
    fi
    now="$(date +%s)"
    if (( now - started_at >= STABLE_SECS )); then
      backoff=1
    fi
    log "WARN hostd exited (exit=$code); restarting in ${backoff}s (log $HOSTD_LOG_PATH)"
    # 可中断的 sleep：收到 TERM/INT 立刻响应。
    local slept=0
    while (( slept < backoff )); do
      [[ "$STOP_REQUESTED" == "1" ]] && break
      sleep 1 || break
      slept=$((slept + 1))
    done
    if [[ "$STOP_REQUESTED" == "1" ]]; then
      log "stop requested during backoff, exiting supervisor"
      return 0
    fi
    backoff=$((backoff * 2))
    if (( backoff > BACKOFF_MAX )); then
      backoff=$BACKOFF_MAX
    fi
  done
}

usage() {
  sed -n '2,/^set -euo/p' "$0" | sed 's/^# \{0,1\}//'
}

case "${1:-}" in
  run) cmd_run ;;
  start) cmd_start ;;
  stop) cmd_stop ;;
  status) cmd_status ;;
  -h | --help | help | "") usage ;;
  *)
    echo "unknown command: $1" >&2
    echo "usage: $0 {run|start|stop|status}" >&2
    exit 2
    ;;
esac
