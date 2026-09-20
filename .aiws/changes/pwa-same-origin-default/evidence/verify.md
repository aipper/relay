# verify.md — pwa-same-origin-default (Req WEB-065)

## 变更
- `web/src/lib/stores/utils.ts` `inferDefaultApiBaseUrl` 改为返回 `window.location.origin`（同源默认，不拼 `:8787`）；SSR/无 window 时回退 `http://127.0.0.1:8787`（沿用既有 guard 风格）。
- ws/wss 推导：`toWsBase` 不变，`connect()` 中 `${toWsBase(this.apiBaseUrl)}/ws/app` 自动跟随同源 origin（http→ws、https→wss）。
- 已自定义用户：`relay-store.svelte.ts` 构造器仍从 `localStorage relay.baseUrl / relay.useCustomServer` 恢复，`connect()` 仍优先 `customBaseUrl`；`inferDefaultApiBaseUrl` 本身不读写 localStorage（单测锁定）。
- LoginForm 文案：已是“当前页面（同源）”，与新行为一致，无需改动。

## 命令与输出
### `cd web && bun run test:unit`
```
$ vitest run
 RUN  v5.0.1 /home/ab/code/relay/web
 Test Files  5 passed (5)
      Tests  105 passed (105)
   Start at  13:50:23
   Duration  389ms
```
（基线 100 → 新增 5 个同源用例：:28080 任意端口、:8787 同源、https origin + wss 推导、http→ws 推导、localStorage 不被触碰。）

### `cd web && bun run build`
```
✓ built in 2.51s
dist/assets/index-D9dWnIAk.js  374.81 kB │ gzip: 74.60 kB
PWA v0.20.5 / precache 5 entries (423.75 KiB)
```
构建成功。

## 行为说明
- 未自定义用户打开登录页：API 地址预填 = 当前页面 origin（如 `http://<host>:28080`），fetch 与 ws 均同源。
- 已自定义用户：保持 `relay.baseUrl` 原值，不被覆盖。
