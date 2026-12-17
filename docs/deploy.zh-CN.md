# 部署（VPS + 客户端）

本系统包含两个角色：

- **VPS**：运行 `relay-server`（HTTP API + WebSocket + 提供 PWA 静态资源）
- **客户端机器**：运行 `relay-hostd`（在本机启动 OpenCode，并以出站 WebSocket 连接到 VPS）

## VPS（Docker，包含 PWA）

### 1) 配置 env

快速初始化（自动生成 `JWT_SECRET` + `ADMIN_PASSWORD_HASH`）：

```sh
bash scripts/docker-init.sh
```

如果你使用 Caddy（或其他反代）并希望和它在同一个 Docker 网络，可以在初始化时指定外部网络和固定的容器名：

```sh
bash scripts/docker-init.sh --network caddy --container-name relay-server --no-ports
```

```sh
cp docker/server.env.example docker/server.env
```

编辑 `docker/server.env`：
- `JWT_SECRET`：设置为长随机字符串（推荐用脚本生成）
- `ADMIN_USERNAME`：例如 `admin`
- 二选一：
  - `ADMIN_PASSWORD`（启动时自动生成 `ADMIN_PASSWORD_HASH`）
  - `ADMIN_PASSWORD_HASH`（生产推荐）
    - 注意：如果你手动填写 hash，请用单引号包起来（避免 `$...` 被某些 dotenv/compose 解析器误处理）：
      - `ADMIN_PASSWORD_HASH='$argon2id$v=19$...'`

随机生成 `JWT_SECRET`：

```sh
bash scripts/gen-jwt-secret.sh
```

可选：不装 Rust 也能生成 hash：

```sh
docker compose run --rm --entrypoint /app/relay-server relay-server --hash-password '你的密码'
```

### 2) 启动

```sh
docker compose up -d --build
```

### 3) 验证

```sh
curl -s http://127.0.0.1:8787/health
```

打开 PWA：
- `http://<你的VPS>:8787/`
- 如果你通过 Caddy/反代提供 HTTPS，请使用 `https://<你的域名>/`（推荐）。

PWA 登录说明：
- 默认连接“当前页面所在的服务”（同源），不需要填写 Server URL。
- 只有在 PWA 与 `relay-server` 不同源（例如本地开发）时，才需要启用“自定义 Server URL”并填写地址。
- 移动 PWA 配对与 Web Push 的硬前提是 HTTPS：`http://`（非本机）会明文传密码，浏览器也会禁用 service worker/推送。请用 Caddy 或 `tailscale serve` 提供 HTTPS 并设置 `PUBLIC_BASE_URL=https://<你的域名>`（见下方 P4 小节）。
## HTTPS、配对与 Web Push（P4 / SRV-003）

移动 PWA 配对与 Web Push 的硬前提是 HTTPS（iOS/iPadOS 16.4+ 需先“添加到主屏幕”才支持 Web Push；iOS 18.4+ 支持 Declarative Web Push）。`relay-server` 自身仍只监听 HTTP，由 Caddy 或 Tailscale 终止 TLS。

### Caddy 反向代理

```caddyfile
relay.example.com {
  reverse_proxy 127.0.0.1:8787
}
```

若容器加入同一个 Caddy Docker 网络，把上游改成 `relay-server:8787`。

### Tailscale HTTPS

```sh
sudo tailscale serve --bg https / http://127.0.0.1:8787
tailscale serve status
```

使用输出的 `https://<machine>.<tailnet>.ts.net` 作为 PWA 源站。

### 配置 VAPID 与公开基址

1) 生成 VAPID 私钥（32 字节 P-256 标量 base64url），写入 `docker/server.env`（不要把真实密钥提交到 git）：

```sh
VAPID_PRIVATE_KEY="$(bash scripts/gen-vapid.sh)"
```

在 `docker/server.env` 增加：
- `PUBLIC_BASE_URL=https://relay.example.com`（不要尾部斜杠；推送与绝对配对链接必需）
- `VAPID_PRIVATE_KEY=<scripts/gen-vapid.sh 的输出>`
- 可选 `VAPID_SUBJECT=mailto:you@example.com`（默认 `mailto:admin@localhost`）
- 生产请显式设置 `PUBLIC_BASE_URL`；未设置时仅在配对链接推导中读取 `Host`/`X-Forwarded-Proto`。缺少 `VAPID_PRIVATE_KEY` 或 `PUBLIC_BASE_URL` 时推送自动禁用（`GET /push/config` 返回 `enabled:false`）；公钥由 `sad-web-push` 从私钥推导，无需再配公钥 env。

修改后重启：

```sh
docker compose up -d --build
curl -s https://relay.example.com/push/config
```

期望：`{"enabled":true,"public_key":"...","subject":"mailto:..."}`（只返回公钥，私钥不返回不落日志）。

### 手机配对与推送验证

1. 桌面打开 `https://relay.example.com/` 登录 → **设置 → 配对移动设备** → 点击**生成配对码**，扫描二维码（或复制 `https://relay.example.com/#/pair?code=...` 链接）；配对码 5 分钟有效且仅可使用一次。
2. iPhone Safari 打开链接完成配对（建议先“添加到主屏幕”），再进入 **设置 → 通知推送** 开启通知；Android/Chrome 同按钮。
3. 触发一次审批（`run.permission_requested`），确认通知点开进入 `/#/r/<run_id>?focus=approval&req=<request_id>` 并预填审批；已处理/陈旧审批不应再推；失效订阅（404/410）由服务端自动删除。

### 可选零代码 ntfy 排障

若只想先验证通知链路，可自建 ntfy 主题并手动 POST 一条：

```sh
curl -d "relay: approval needed" https://ntfy.example.com/relay-test
```

这是可选诊断捷径，不集成到 relay-server、不作为验收项；不要在通知正文发送原始提示词或 token。

### 运维说明

- 配对码单次、仅存 hash、5 分钟过期，`/pair/complete` 受限流。
- 浏览器会话是 30 天 HttpOnly `relay_session` Cookie；退出即撤销会话并删除其推送订阅；浏览器不再把 JWT 放 localStorage 或 WS URL，CLI/API 保留 Bearer。
- 推送日志仅聚合计数；endpoint、密钥、通知标题/正文、配对码与 token 均不记录。
- 经 Caddy/Tailscale 时 TCP 对端地址是代理地址；当前 pre-auth per-source 限速按对端地址计，需要多公共客户端独立限速时另处理可信转发头。
- `GET /push/config` 公开只返回 VAPID 公钥；真实配对/订阅/推送均在 HTTPS 下完成。
- 真机 iPhone 验证属于人工 walkthrough（安装 PWA → 配对 → 开启推送 → 从通知进入审批）；自动化测试覆盖协议/SW/配对/深链契约。


## 客户端机器（hostd + relay CLI）

### 方式 A：使用打包的客户端目录

在有 Rust 工具链的构建机上：

```sh
bash scripts/package-client.sh
```

将生成的 `dist/relay-client-*/` 目录拷贝到客户端机器。

前台启动 hostd（连接 VPS）：

```sh
./hostd-up.sh --server http://<你的VPS>:8787
```

启动一次会话（示例）：

```sh
./bin/relay opencode --cwd /path/to/project
```

### 方式 B：Linux 常驻（systemd user）

如果客户端机器支持 `systemctl --user`，使用打包目录里的脚本安装：

```sh
./install-hostd-systemd-user.sh --server http://<你的VPS>:8787
systemctl --user status relay-hostd
```

### 方式 C：一键安装（Linux，推荐）

面向 Arch Linux / 其他基于 systemd 的发行版，使用交互式一键脚本：

```sh
./client-init.sh --server http://<你的VPS>:8787
```

该脚本会校验 `/health`，并默认安装为 user service；也可用 `--mode system` 安装为系统级服务。

Host 认证说明：
- 对同一个 `host_id`，server 第一次接入会记录 `sha256(host_token)`（TOFU）。
- host token 默认自动生成并存储在 hostd 配置文件里（打包目录默认：`~/.relay/hostd.json`）。

### 方式 D：npm 安装（macOS/Linux，需要 Bun）

如果你更希望“直接装一个 CLI”，可以使用 npm 包（而不是拷贝打包目录）。

安装：

```sh
npm i -g @aipper/relay-cli
```

说明：
- macOS/Linux 上 `postinstall` 会 best-effort 下载并安装 `relay-hostd` + `relay` 到 `~/.relay/bin/`。
- 若安装时禁用了 scripts 或网络/权限导致失败，可手动执行：`relay hostd install`。
- 默认下载地址会从 `cli/package.json#repository.url` 推导（可用 `RELAY_RELEASE_BASE_URL` 覆盖）；对应的文件命名规范见 `docs/release.md`。

一次性配置 server：

```sh
relay init --server http://<你的VPS>:8787
```

（可选）初始化后立刻常驻启动 hostd（方便 PWA 直接看到在线状态）：

```sh
relay init --server http://<你的VPS>:8787 --start-daemon
```

（可选，Linux）安装并启用 systemd user service（登录后自动常驻）：

```sh
relay daemon stop || true
relay init --server http://<你的VPS>:8787 --install-systemd-user
systemctl --user status relay-hostd
```

如果你希望“不开机登录也常驻”，可启用 linger（发行版/权限不同，可能需要 sudo）：

```sh
loginctl enable-linger "$USER"
```

启动会话（如本地 unix socket 不存在会自动拉起 hostd）：

```sh
relay opencode --cwd /path/to/project
```
