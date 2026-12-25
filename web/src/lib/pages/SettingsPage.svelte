<script lang="ts">
  import { onMount } from "svelte";
  import { relay } from "../stores/relay-store.svelte";
  import EventLog from "../components/EventLog.svelte";
  import {
    formatPairingCountdown,
    pairingRemainingSeconds,
    pushEnvironmentState,
  } from "../stores/utils";
  import type { PairStartResponse } from "../stores/types";

  let localPassword = $state(relay.password);
  let localCustomUrl = $state(relay.customBaseUrl);
  let localUseCustom = $state(relay.useCustomServer);

  let pairingResult = $state<PairStartResponse | null>(null);
  let pairingBusy = $state(false);
  let pairingError = $state("");
  let pairingCopied = $state(false);
  let nowMs = $state(Date.now());

  const pairingRemaining = $derived(
    pairingResult ? pairingRemainingSeconds(pairingResult.expires_at, nowMs) : 0,
  );
  const pairingExpired = $derived(Boolean(pairingResult) && pairingRemaining <= 0);
  const pushEnv = $derived(
    pushEnvironmentState({
      supported: relay.pushSupported,
      enabled: Boolean(relay.pushConfig?.enabled),
      iosTab: relay.pushIosTab,
    }),
  );

  onMount(() => {
    void relay.initPush().then(() => relay.bootstrapPushSubscription());
    const timer = setInterval(() => { nowMs = Date.now(); }, 1000);
    return () => clearInterval(timer);
  });

  async function generatePairing() {
    if (pairingBusy) return;
    pairingBusy = true;
    pairingError = "";
    pairingCopied = false;
    try {
      pairingResult = await relay.startPairing();
      nowMs = Date.now();
    } catch (e) {
      pairingError = e instanceof Error ? e.message : String(e);
    } finally {
      pairingBusy = false;
    }
  }

  async function copyPairingUrl() {
    if (!pairingResult) return;
    try {
      await navigator.clipboard.writeText(pairingResult.url);
      pairingCopied = true;
      setTimeout(() => { pairingCopied = false; }, 1500);
    } catch {
      pairingError = "复制失败，请手动复制配对链接";
    }
  }
</script>

<div class="page-section">
  <h2 class="page-title">设置</h2>

  <div class="settings-card">
    <div class="card-header">服务器</div>

    <div class="field-row">
      <div class="field">
        <span class="field-label">当前服务</span>
        <div class="field-value">
          <code class="code-inline">{relay.apiBaseUrl}</code>
          {#if relay.health}
            <span>{relay.health.name} {relay.health.version}</span>
          {/if}
        </div>
      </div>
      <button class="btn-secondary" onclick={() => relay.logout()} disabled={!relay.authenticated}>
        退出登录
      </button>
    </div>

    <div class="field">
      <div class="toggle-row">
        <span class="field-label">自定义 Server URL</span>
        <label class="toggle">
          <input type="checkbox" bind:checked={localUseCustom} onchange={() => { relay.useCustomServer = localUseCustom; relay.persistServerPrefs(); }} />
          <span class="toggle-track"></span>
        </label>
      </div>
      {#if localUseCustom}
        <input class="input" bind:value={localCustomUrl} placeholder="http(s)://host:8787" onchange={() => { relay.customBaseUrl = localCustomUrl; relay.persistServerPrefs(); }} />
      {/if}
    </div>

    {#if relay.isProbablyInsecureUrl}
      <div class="warning-banner">
        HTTP 连接：密码与会话 Cookie 在传输层不加密。要使用配对与推送请配置 HTTPS。
      </div>
    {/if}
  </div>

  <div class="settings-card" data-testid="pairing-card">
    <div class="card-header">配对移动设备</div>
    <p class="card-note">
      生成一次性配对码或二维码，在手机打开即可把 PWA 关联到当前 relay server；配对码 5 分钟内有效，仅可使用一次。
    </p>
    <div class="pair-actions">
      <button
        class="btn-primary"
        type="button"
        onclick={generatePairing}
        disabled={pairingBusy}
        aria-busy={pairingBusy}
      >
        {pairingBusy ? "生成中…" : pairingResult ? "重新生成" : "生成配对码"}
      </button>
    </div>

    {#if pairingError}
      <p class="error-banner" role="alert">{pairingError}</p>
    {/if}

    {#if pairingResult}
      <div class="pair-output">
        <div
          class="qr-box"
          class:expired={pairingExpired}
          role="img"
          aria-label="配对二维码"
          data-testid="pair-qr"
        >
          {@html pairingResult.qr_svg}
        </div>
        <div class="pair-meta" aria-live="polite">
          {#if pairingExpired}
            <span class="pair-expired">配对码已过期，请重新生成</span>
          {:else}
            <span>有效期剩余 <strong>{formatPairingCountdown(pairingRemaining)}</strong></span>
          {/if}
        </div>
        <div class="pair-url-row">
          <code class="pair-url">{pairingResult.url}</code>
          <button class="btn-secondary" type="button" onclick={copyPairingUrl}>
            {pairingCopied ? "已复制" : "复制链接"}
          </button>
        </div>
      </div>
    {/if}
  </div>

  <div class="settings-card" data-testid="push-card">
    <div class="card-header">通知推送</div>
    {#if relay.pushConfigLoading && !relay.pushConfig}
      <p class="push-status" role="status">正在读取推送配置…</p>
    {:else if relay.pushConfigError && !relay.pushConfig}
      <p class="push-status push-error" role="alert">读取推送配置失败：{relay.pushConfigError}</p>
    {:else if pushEnv === "unsupported"}
      <p class="push-status" data-testid="push-status">当前浏览器不支持 Web Push</p>
    {:else if pushEnv === "disabled"}
      <p class="push-status" data-testid="push-status">服务端未启用推送</p>
    {:else if pushEnv === "install"}
      <p class="push-status" data-testid="push-status">请先添加到主屏幕后开启通知</p>
    {:else if relay.pushPermission === "denied"}
      <p class="push-status push-error" role="alert">通知权限被拒绝，请在系统设置中开启</p>
    {:else if relay.pushSubscribed}
      <p class="push-status" data-testid="push-status">已开启推送通知</p>
      <div class="push-actions">
        <button
          class="btn-secondary"
          type="button"
          onclick={() => relay.unsubscribePush()}
          disabled={relay.pushBusy}
        >
          {relay.pushBusy ? "请求中…" : "关闭推送"}
        </button>
      </div>
    {:else}
      <p class="push-status" data-testid="push-status">
        {relay.pushBusy ? "请求中…" : "审批、等待输入或会话异常结束时会通知到本设备"}
      </p>
      <div class="push-actions">
        <button
          class="btn-primary push-subscribe"
          type="button"
          data-testid="push-subscribe"
          onclick={() => relay.subscribePush()}
          disabled={relay.pushBusy}
          aria-busy={relay.pushBusy}
        >
          {relay.pushBusy ? "请求中…" : "开启推送通知"}
        </button>
      </div>
    {/if}
    {#if relay.pushError}
      <p class="push-error" role="alert">{relay.pushError}</p>
    {/if}
  </div>

  <div class="settings-card">
    <div class="card-header">账号</div>
    <div class="field-value">
      当前用户：<code class="code-inline">{relay.username}</code>
    </div>
    <p class="card-note">浏览器会话使用 30 天 HttpOnly Cookie 维持，不保存 token 到 localStorage。</p>

    <div class="field">
      <div class="toggle-row">
        <span class="field-label">记住密码（本机）</span>
        <label class="toggle">
          <input type="checkbox" bind:checked={relay.rememberPassword} onchange={() => { if (!relay.rememberPassword) localPassword = ""; relay.persistAuthPrefs(); }} />
          <span class="toggle-track"></span>
        </label>
      </div>
      {#if relay.rememberPassword}
        <input class="input" type="password" bind:value={localPassword} onchange={() => { relay.password = localPassword; relay.persistAuthPrefs(); }} />
      {/if}
    </div>
  </div>

  <div class="settings-card">
    <div class="card-header">Server 日志</div>
    <div class="field-row">
      <div class="field">
        <label class="field-label" for="log-lines">行数</label>
        <input id="log-lines" class="input" bind:value={relay.serverLogsLines} placeholder="200" />
      </div>
      <div class="field">
        <label class="field-label" for="log-maxbytes">最大字节</label>
        <input id="log-maxbytes" class="input" bind:value={relay.serverLogsMaxBytes} placeholder="200000" />
      </div>
    </div>
    <button class="btn-secondary" onclick={() => relay.fetchServerLogs()} disabled={relay.status !== "connected"}>
      读取日志
    </button>
    {#if relay.serverLogsError}
      <div class="error-banner">{relay.serverLogsError}</div>
    {/if}
    {#if relay.serverLogsPath}
      <div class="log-meta">
        <code class="code-inline">{relay.serverLogsPath}</code>
        {#if relay.serverLogsTruncated}
          <span class="muted">truncated</span>
        {/if}
      </div>
      <pre class="log-output">{relay.serverLogs}</pre>
    {/if}
  </div>

  <div class="settings-card">
    <div class="card-header">事件日志</div>
    <EventLog events={relay.events} authenticated={relay.authenticated} view={relay.view} />
  </div>
</div>

<style>
  .page-section {
    max-width: 520px;
    margin: 0 auto;
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding-bottom: var(--s-5);
  }

  .page-title {
    font-family: "Hanken Grotesk", sans-serif;
    font-size: 22px;
    font-weight: 700;
    color: var(--text);
    margin: 0;
  }

  .settings-card {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-5);
    border-radius: 16px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
  }

  .card-header {
    font-weight: 600;
    font-size: 15px;
    color: var(--text);
    padding-bottom: var(--s-1);
    border-bottom: 1px solid var(--border);
  }

  .card-note {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-dim);
  }

  .field-row {
    display: flex;
    gap: var(--s-3);
    align-items: flex-end;
    flex-wrap: wrap;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    flex: 1;
  }

  .field-label {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .field-value {
    font-size: 14px;
    color: var(--text-secondary);
    display: flex;
    gap: var(--s-2);
    align-items: center;
    flex-wrap: wrap;
  }

  .toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .toggle {
    position: relative;
    display: inline-flex;
    width: 40px;
    height: 22px;
    flex-shrink: 0;
  }

  .toggle input {
    position: absolute;
    opacity: 0;
    width: 0;
    height: 0;
  }

  .toggle-track {
    width: 100%;
    height: 100%;
    border-radius: 999px;
    background: var(--border);
    cursor: pointer;
  }

  .toggle input:checked + .toggle-track {
    background: var(--accent);
  }

  .toggle-track::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--bg-surface);
    transition: transform var(--t-fast, 120ms) ease;
  }

  .toggle input:checked + .toggle-track::after {
    transform: translateX(18px);
  }

  .input {
    width: 100%;
    box-sizing: border-box;
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--bg-input);
    color: var(--text);
    font-size: 14px;
    font-family: inherit;
    outline: none;
  }

  .input:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 20%, transparent);
  }

  .code-inline {
    font-family: "Geist Mono", "Fira Code", monospace;
    font-size: 13px;
    color: var(--text-secondary);
    padding: 2px 6px;
    border-radius: 6px;
    background: var(--bg-canvas);
  }

  .btn-secondary {
    padding: 8px 16px;
    min-height: 36px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
  }

  .btn-secondary:hover {
    border-color: var(--accent);
  }

  .btn-secondary:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .pair-actions,
  .push-actions {
    display: flex;
    gap: var(--s-2);
    flex-wrap: wrap;
  }

  .pair-actions .btn-primary,
  .push-subscribe {
    min-height: 44px;
    padding: 10px 18px;
  }

  .pair-output {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s-2);
  }

  .qr-box {
    width: 220px;
    max-width: 100%;
    aspect-ratio: 1;
    padding: var(--s-2);
    box-sizing: border-box;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
  }

  .qr-box :global(svg) {
    width: 100%;
    height: 100%;
    display: block;
  }

  .qr-box.expired {
    opacity: 0.45;
  }

  .pair-meta {
    font-size: 12px;
    color: var(--text-dim);
  }

  .pair-expired {
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
  }

  .pair-url-row {
    width: 100%;
    display: flex;
    gap: var(--s-2);
    align-items: center;
    flex-wrap: wrap;
  }

  .pair-url {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    font-family: "Geist Mono", "Fira Code", monospace;
    font-size: 11px;
    line-height: 1.4;
    padding: 8px 10px;
    border-radius: 10px;
    background: var(--bg-canvas);
    color: var(--text-secondary);
  }

  .pair-url-row .btn-secondary {
    min-height: 44px;
  }

  .push-status {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-dim);
  }

  .push-error {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
  }

  .warning-banner {
    padding: 10px 12px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--warning) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 25%, transparent);
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    font-size: 13px;
    line-height: 1.4;
  }

  .error-banner {
    padding: 10px 12px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 25%, transparent);
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
    font-size: 13px;
    line-height: 1.4;
  }

  .log-meta {
    display: flex;
    gap: var(--s-2);
    align-items: center;
    flex-wrap: wrap;
  }

  .log-output {
    font-family: "Geist Mono", "Fira Code", monospace;
    font-size: 12px;
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 240px;
    overflow: auto;
    padding: 12px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--bg-canvas);
    color: var(--text-secondary);
    margin: 0;
  }

  .muted {
    color: var(--muted);
    font-size: 12px;
  }

  @media (max-width: 640px) {
    .settings-card {
      padding: var(--s-4);
    }

    .qr-box {
      width: 200px;
    }

    .pair-url-row .btn-secondary,
    .pair-actions .btn-primary,
    .push-subscribe {
      width: 100%;
    }
  }

  /* Paper & Ink refinements (WEB-087) */
  .page-section {
    max-width: 600px;
    gap: 0;
    padding: 8px 0 40px;
  }

  .page-title {
    font-family: var(--font-sans);
    font-size: 24px;
    font-weight: 640;
    letter-spacing: -0.035em;
    margin: 0 0 20px;
  }

  .settings-card {
    gap: 14px;
    padding: 22px 2px;
    border: 0;
    border-top: 1px solid var(--border);
    border-radius: 0;
    background: transparent;
  }

  .settings-card:last-child {
    border-bottom: 1px solid var(--border);
  }

  .card-header {
    padding-bottom: 0;
    border-bottom: 0;
    font-size: 14px;
    font-weight: 610;
    letter-spacing: -0.015em;
  }

  .card-note {
    font-size: 12.5px;
    line-height: 1.55;
    color: var(--text-dim);
  }

  .field-label {
    font-size: 12px;
    font-weight: 540;
    color: var(--text-dim);
  }

  .field-value {
    font-size: 13px;
  }

  .input {
    padding: 9px 11px;
    border-radius: 8px;
    font-size: 13.5px;
  }

  .code-inline {
    font-family: var(--font-mono);
    padding: 0;
    border-radius: 0;
    background: transparent;
    color: var(--text-dim);
    font-size: 12px;
  }

  .btn-secondary {
    padding: 7px 12px;
    min-height: 34px;
    border-radius: 8px;
    background: transparent;
    font-size: 12.5px;
  }

  .btn-secondary:hover {
    border-color: var(--border-strong);
    background: var(--surface-2);
  }

  .qr-box {
    border-radius: 8px;
    background: var(--surface);
  }

  .pair-url {
    border-radius: 8px;
    background: var(--surface-2);
    font-family: var(--font-mono);
  }

  .warning-banner,
  .error-banner {
    border-radius: 8px;
    border: 0;
    border-left: 2px solid currentColor;
  }

  .log-output {
    border-radius: 8px;
    background: var(--surface-2);
  }

  @media (max-width: 640px) {
    .settings-card {
      padding: 18px 0;
    }
  }

</style>
