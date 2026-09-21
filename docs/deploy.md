# Deploy (VPS + Clients)

This system has two roles:

- **VPS**: runs `relay-server` (HTTP API + WebSocket + serves the PWA).
- **Client machine(s)**: run `relay-hostd` (runs OpenCode locally and connects outbound to the VPS).

## VPS (Docker)

### 1) Configure env

Quick init (generates JWT_SECRET + ADMIN_PASSWORD_HASH):

```sh
bash scripts/docker-init.sh
```

If you use Caddy (or another reverse proxy) in the same Docker network, you can also configure an external network and a stable container name:

```sh
bash scripts/docker-init.sh --network caddy --container-name relay-server --no-ports
```

```sh
cp docker/server.env.example docker/server.env
```

Edit `docker/server.env`:
- `JWT_SECRET`: set to a long random string (recommended: generate)
- `ADMIN_USERNAME`: e.g. `admin`
- set **one** of:
  - `ADMIN_PASSWORD` (entrypoint will generate `ADMIN_PASSWORD_HASH` on boot)
  - `ADMIN_PASSWORD_HASH` (recommended for production)
    - If you set the hash manually, wrap it in single quotes to avoid `$...` parsing issues in some dotenv/compose tooling:
      - `ADMIN_PASSWORD_HASH='$argon2id$v=19$...'`

Generate a random JWT secret:

```sh
bash scripts/gen-jwt-secret.sh
```

Optional: generate the password hash without installing Rust:

```sh
docker compose run --rm --entrypoint /app/relay-server relay-server --hash-password 'your-password'
```

### 2) Start

```sh
docker compose up -d --build
```

### 3) Verify

```sh
curl -s http://127.0.0.1:8787/health
```

Open the PWA:
- `http://<your-vps>:8787/`
- If you serve it via a reverse proxy with HTTPS, prefer `https://<your-domain>/`.

PWA login notes:
- By default, the PWA connects to the same origin (the current page), so you don't need to enter a Server URL.
- Only use a custom Server URL when the PWA and `relay-server` are on different origins (e.g. local dev).
- If you access the PWA over plain HTTP (non-localhost), the password is sent without transport encryption; prefer HTTPS.

## Client machine (hostd + relay CLI)

### Option A: use a packaged client bundle

On a machine with Rust toolchain (build box):

```sh
bash scripts/package-client.sh
```

Copy the generated directory `dist/relay-client-*/` to the client machine.

Start hostd (foreground):

```sh
./hostd-up.sh --server http://<your-vps>:8787
```

Start a run (example):

```sh
./bin/relay opencode --cwd /path/to/project
```

### Option B: run hostd as a user service (Linux systemd)

If the client machine has `systemctl --user`, use the helper in the packaged bundle:

```sh
./install-hostd-systemd-user.sh --server http://<your-vps>:8787
```

Then check:

```sh
systemctl --user status relay-hostd
```

### Option C: one-shot client installer (Linux, recommended)

For Arch Linux / systemd-based distros, use the interactive installer:

```sh
./client-init.sh --server http://<your-vps>:8787
```

It validates `/health` and installs either a user service (default) or a system service (`--mode system`).

Host auth note:
- On first connection for a given `host_id`, the server stores `sha256(host_token)` (TOFU).
- The host token is generated automatically and stored in the hostd config (by default in the packaged bundle: `~/.relay/hostd.json`).

### Option D: npm install (macOS/Linux, requires Bun)

If you prefer a simple CLI install (instead of a packaged bundle), you can use the npm package.

Install:

```sh
npm i -g @aipper/relay-cli
```

Notes:
- On macOS/Linux, `postinstall` will best-effort download `relay-hostd` + `relay` into `~/.relay/bin/`.
- If the download is skipped/blocked, run: `relay hostd install`.
- The download base is derived from `cli/package.json#repository.url` by default (override with `RELAY_RELEASE_BASE_URL`). See `docs/release.md`.

Configure server (one-time):

```sh
relay init --server http://<your-vps>:8787
```

Optional: configure + start hostd daemon in one step:

```sh
relay init --server http://<your-vps>:8787 --start-daemon
```

Optional (Linux): install + enable a systemd user service:

```sh
relay daemon stop || true
relay init --server http://<your-vps>:8787 --install-systemd-user
systemctl --user status relay-hostd
```

If you want hostd to keep running without login, enable linger (may require sudo depending on distro/policy):

```sh
loginctl enable-linger "$USER"
```

Start a run (hostd auto-starts if needed):

```sh
relay opencode --cwd /path/to/project
```

## hostd 保活 + host 离线告警（HST-024）

背景：2026-09-20 曾出现 hostd（host-dev）进程死亡约 20 小时无人知晓
（server 侧 `hosts.last_seen` 停在 2026-09-20T07:27Z）；另有双 hostd 共用一个
spool DB 致 `SQLITE_BUSY` 静默丢行的事故。本节说明如何保活与避坑。

### 保活方式二选一

**方式 1：systemd（有 systemd 的机器，推荐）**

模板见 `scripts/relay-hostd.service`（含 `Restart=always`）。用户级安装示例：

```sh
mkdir -p ~/.config/systemd/user
sed -e "s#/usr/local/bin/relay-hostd#$HOME/.relay/bin/relay-hostd#" \
    -e "s#^Environment=HOST_ID=.*#Environment=HOST_ID=$(hostname)-01#" \
    scripts/relay-hostd.service > ~/.config/systemd/user/relay-hostd.service
# 真实 token 不要写进 unit 文件，写进 EnvironmentFile（chmod 600）：
printf 'SERVER_BASE_URL=wss://your-server:8787\nHOST_ID=%s\nHOST_TOKEN=%s\nSPOOL_DB_PATH=%s/.relay/hostd-spool.db\n' \
  "$(hostname)-01" "copy-from-your-vault" "$HOME" > ~/.config/relay/hostd.env
chmod 600 ~/.config/relay/hostd.env
# 并在 unit 中取消 EnvironmentFile=-.../hostd.env 一行的注释（按实际路径修改）。
systemctl --user daemon-reload
systemctl --user enable --now relay-hostd
systemctl --user status relay-hostd
```

**方式 2：自重启 wrapper（无 systemd 的机器）**

```sh
export SERVER_BASE_URL="ws://<server>:8787" HOST_ID="<unique-host-id>" HOST_TOKEN="<token>"
export SPOOL_DB_PATH="$HOME/.relay/hostd-spool.db"   # 多实例各自独立，见下
export HOSTD_LOG_PATH="$HOME/.relay/hostd.log"
scripts/hostd-keepalive.sh start    # 后台监督；崩溃按 1s→2s→4s…（上限 30s）退避拉起
scripts/hostd-keepalive.sh status
scripts/hostd-keepalive.sh stop
```

监督者日志（`hostd-keepalive.log`，与 `HOSTD_LOG_PATH` 同目录）记录每次拉起；
hostd 子进程 stdout/stderr 记入 `HOSTD_LOG_PATH`。

### 环境变量一览

| 变量 | 说明 | 默认 |
|---|---|---|
| `SERVER_BASE_URL` | server WS 地址（`ws(s)://host:port`） | `ws://127.0.0.1:8787` |
| `HOST_ID` | 本机标识（server 侧 TOFU 认领，生产务必唯一） | `host-dev` |
| `HOST_TOKEN` | 鉴权 token（切勿写死进脚本，用 env/secret 管理） | hostd 内置 dev 默认（生产必改） |
| `LOCAL_UNIX_SOCKET` | 本地 CLI socket | `/tmp/relay-hostd.sock` |
| `SPOOL_DB_PATH` | 离线 spool DB 文件 | `~/.relay/hostd-spool.db` |
| `HOSTD_LOG_PATH` | hostd 日志落盘 | `~/.relay/hostd.log` |
| `RUST_LOG` | 日志级别 | `warn` |
| `RELAY_HOST_OFFLINE_STALE_SECS` | server 侧心跳超时阈值（保活+离线告警共用） | `60` |

### 多实例 spool 隔离（必读）

**同一台机器跑多个 hostd，必须各自指定不同的 `SPOOL_DB_PATH`**（以及不同的
`LOCAL_UNIX_SOCKET` / `HOST_ID`）。共用一个 spool 文件会导致 `SQLITE_BUSY`，
事件静默丢失且难以排查。systemd 模板中的 `SPOOL_DB_PATH` 请按实例改名
（如 `hostd-spool-a.db` / `hostd-spool-b.db`）。

### kill hostd 后的预期现象

- systemd：`journalctl -u relay-hostd -f` 可见 5 秒内拉起（`RestartSec=5`）。
- wrapper：`hostd-keepalive.log` 出现 `WARN hostd exited (exit=…); restarting in Ns`，
  随后 hostd 进程恢复；server 侧该 host 的 heartbeat（`hosts.last_seen`）恢复更新，
  `/hosts` 接口重新显示在线。
- host 沉默超过 `RELAY_HOST_OFFLINE_STALE_SECS`（默认 60s）仍未恢复时，
  server 日志会打一条 WARN：`host offline: no heartbeat beyond threshold`
 （含 `host_id` 与 `last_seen`，每个离线周期只告警一次，恢复后自动复位）。
