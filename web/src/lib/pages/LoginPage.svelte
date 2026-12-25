<script lang="ts">
  import { relay } from "../stores/relay-store.svelte";

  let customUrl = $state("");
  let showCustomUrl = $state(false);
  let loginUsername = $state(relay.username);
  let loginPassword = $state("");

  function handleConnect() {
    if (showCustomUrl && customUrl.trim()) {
      relay.setCustomBaseUrl(customUrl.trim());
    } else {
      relay.clearCustomBaseUrl();
    }
    relay.setCredentials(loginUsername, loginPassword);
    relay.connect();
  }
</script>

<div class="login-page">
  <div class="login-brand">
    <svg class="brand-icon" viewBox="0 0 40 40" fill="none" aria-hidden="true">
      <rect x="2" y="2" width="36" height="36" rx="10" stroke="currentColor" stroke-width="2"/>
      <path d="M14 20l4 4 8-8" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>
    </svg>
    <h1 class="brand-name">Relay</h1>
    <p class="brand-desc">远程 AI 编码工作台</p>
  </div>

  <div class="login-card">
    <div class="card-header">
      <span class="card-title">连接到服务器</span>
    </div>

    <div class="field">
      <div class="field-row">
        <span class="field-label">Server URL</span>
        <button class="link-btn" onclick={() => showCustomUrl = !showCustomUrl}>
          {showCustomUrl ? "使用默认" : "自定义"}
        </button>
      </div>
      {#if showCustomUrl}
        <input
          class="input"
          bind:value={customUrl}
          placeholder="http(s)://host:8787"
          type="url"
        />
      {:else}
        <div class="field-hint">
          <code class="code-inline">{relay.defaultApiBaseUrl}</code>
        </div>
      {/if}
    </div>

    <div class="field">
      <label class="field-label" for="username-input">用户名</label>
      <input
        id="username-input"
        class="input"
        bind:value={loginUsername}
        placeholder="admin"
        autocomplete="username"
      />
    </div>

    <div class="field">
      <label class="field-label" for="password-input">密码</label>
      <input
        id="password-input"
        class="input"
        type="password"
        bind:value={loginPassword}
        placeholder="••••••••"
        autocomplete="current-password"
        onkeydown={(e) => { if (e.key === "Enter") handleConnect(); }}
      />
    </div>

    <button
      class="btn-primary"
      onclick={handleConnect}
      disabled={relay.loginBusy || !loginUsername.trim() || !loginPassword}
    >
      {relay.loginBusy ? "连接中…" : "登录"}
    </button>

    {#if relay.lastError}
      <div class="error-banner">{relay.lastError}</div>
    {/if}

    {#if relay.isProbablyInsecureUrl}
      <div class="warning-banner">
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <path d="M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z"/>
          <line x1="12" y1="9" x2="12" y2="13"/>
          <line x1="12" y1="17" x2="12.01" y2="17"/>
        </svg>
        <span>连接使用 HTTP，密码会明文传输。建议通过 HTTPS 访问。</span>
      </div>
    {/if}
  </div>
</div>

<style>
  .login-page {
    flex: 1;
    min-height: 100dvh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 28px;
    padding: 32px 16px;
    box-sizing: border-box;
    background:
      radial-gradient(680px 360px at 50% -8%, color-mix(in srgb, var(--accent) 14%, transparent), transparent 68%),
      radial-gradient(520px 300px at 50% 108%, color-mix(in srgb, var(--accent) 8%, transparent), transparent 72%);
  }

  .login-brand {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    text-align: center;
  }

  .brand-icon {
    width: 58px;
    height: 58px;
    padding: 10px;
    box-sizing: border-box;
    border-radius: 17px;
    color: var(--accent);
    background: color-mix(in srgb, var(--surface) 82%, var(--accent));
    border: 1px solid color-mix(in srgb, var(--accent) 20%, transparent);
    box-shadow: var(--shadow-sm);
    margin-bottom: 4px;
  }

  .brand-name {
    font-family: "Hanken Grotesk", "SF Pro Display", Inter, "Noto Sans SC", sans-serif;
    font-size: 30px;
    font-weight: 700;
    color: var(--text);
    margin: 0;
    letter-spacing: -0.035em;
  }

  .brand-desc {
    font-size: 13px;
    color: var(--text-dim);
    margin: 0;
  }

  .login-card {
    width: 100%;
    max-width: 380px;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 26px;
    border-radius: 18px;
    background: color-mix(in srgb, var(--surface) 94%, transparent);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-md);
    backdrop-filter: blur(10px);
  }

  .card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .card-title {
    font-weight: 700;
    font-size: 16px;
    color: var(--text);
    letter-spacing: -0.01em;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .field-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-dim);
  }

  .field-hint {
    font-size: 13px;
    color: var(--muted);
  }

  .input {
    width: 100%;
    box-sizing: border-box;
    padding: 11px 12px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 14px;
    font-family: inherit;
    outline: none;
  }

  .input:focus {
    border-color: color-mix(in srgb, var(--accent) 65%, var(--border));
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 16%, transparent);
  }

  .input::placeholder {
    color: var(--muted);
  }

  .code-inline {
    font-family: "Geist Mono", "Fira Code", monospace;
    font-size: 13px;
    color: var(--text-secondary);
    padding: 2px 6px;
    border-radius: 6px;
    background: var(--bg-canvas);
  }

  .link-btn {
    border: none;
    background: transparent;
    color: var(--accent);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 6px;
  }

  .link-btn:hover {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }

  .btn-primary {
    width: 100%;
    padding: 12px;
    border: none;
    border-radius: 10px;
    background: var(--accent);
    color: white;
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
    box-shadow: 0 1px 2px color-mix(in srgb, var(--text) 16%, transparent);
  }

  .btn-primary:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .btn-primary:not(:disabled):hover {
    filter: brightness(1.06);
  }

  .error-banner {
    padding: 10px 12px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 25%, transparent);
    color: var(--danger);
    font-size: 13px;
    line-height: 1.4;
  }

  .warning-banner {
    display: flex;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--warning) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 25%, transparent);
    color: var(--warning);
    font-size: 13px;
    line-height: 1.4;
    align-items: flex-start;
  }

  .warning-banner svg {
    flex-shrink: 0;
    margin-top: 1px;
  }

  @media (max-width: 640px) {
    .input {
      font-size: 16px;
    }
  }

  /* Paper & Ink refinements (WEB-087) */
  .login-page {
    gap: 24px;
    padding: 32px 18px;
    background: var(--bg);
  }

  .login-brand {
    gap: 7px;
  }

  .brand-icon {
    width: 44px;
    height: 44px;
    padding: 10px;
    margin-bottom: 6px;
    border-radius: 11px;
    color: #fff;
    background: var(--accent);
    border: 0;
    box-shadow: none;
  }

  .brand-name {
    font-family: var(--font-sans);
    font-size: 26px;
    font-weight: 650;
    letter-spacing: -0.04em;
  }

  .brand-desc {
    font-size: 12.5px;
    color: var(--text-dim);
  }

  .login-card {
    max-width: 368px;
    gap: 15px;
    padding: 26px 26px 24px;
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
    backdrop-filter: none;
  }

  .card-header {
    padding-bottom: 12px;
    border-bottom: 1px solid var(--border);
  }

  .card-title {
    font-weight: 610;
    font-size: 15px;
    letter-spacing: -0.015em;
  }

  .field {
    gap: 6px;
  }

  .field-label {
    font-size: 12px;
    font-weight: 540;
    color: var(--text-dim);
  }

  .field-hint {
    font-size: 12px;
    color: var(--text-dim);
  }

  .input {
    padding: 10px 12px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--surface-2) 30%, var(--surface));
    font-size: 14px;
  }

  .input:focus {
    background: var(--surface);
  }

  .code-inline {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-dim);
    padding: 0;
    border-radius: 0;
    background: transparent;
  }

  .link-btn {
    color: var(--accent-bright);
    font-size: 12px;
    font-weight: 520;
  }

  .link-btn:hover {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }

  .btn-primary {
    min-height: 42px;
    padding: 10px 14px;
    border: 1px solid color-mix(in srgb, var(--accent) 86%, #000);
    border-radius: 8px;
    background: var(--accent);
    font-size: 14px;
    font-weight: 600;
    box-shadow: none;
  }

  .btn-primary:not(:disabled):hover {
    background: color-mix(in srgb, var(--accent) 88%, #000);
    filter: none;
  }

  .error-banner {
    padding: 10px 12px;
    border-radius: 8px;
    border: 0;
    border-left: 2px solid var(--danger);
    background: color-mix(in srgb, var(--danger) 8%, transparent);
  }

  .warning-banner {
    padding: 10px 12px;
    border-radius: 8px;
    border: 0;
    border-left: 2px solid var(--warning);
    background: color-mix(in srgb, var(--warning) 8%, transparent);
    color: color-mix(in srgb, var(--warning) 82%, var(--text));
  }

</style>
