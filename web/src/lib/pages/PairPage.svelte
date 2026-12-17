<script lang="ts">
  import { relay } from "../stores/relay-store.svelte";

  function backToLogin() {
    relay.clearPairingRoute();
    try {
      if (typeof window !== "undefined") {
        window.history.replaceState(null, "", window.location.pathname + window.location.search);
      }
    } catch {}
  }
</script>

<div class="pair-page">
  <div class="pair-card" data-testid="pair-route">
    <div class="pair-brand">
      <svg class="brand-icon" viewBox="0 0 40 40" fill="none" aria-hidden="true">
        <rect x="2" y="2" width="36" height="36" rx="10" stroke="currentColor" stroke-width="2"/>
        <path d="M14 20l4 4 8-8" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>
      </svg>
      <h1>Relay</h1>
    </div>
    <div class="pair-title">配对新设备</div>

    {#if relay.pairingRoute?.status === "loading"}
      <p class="pair-state" role="status" aria-live="polite">正在关联服务器…</p>
    {:else if relay.pairingRoute?.status === "success"}
      <p class="pair-state pair-success" role="status" aria-live="polite">配对成功，正在进入…</p>
    {:else}
      <p class="pair-state pair-error" role="alert">
        {relay.pairingRoute?.error || "配对码无效或已过期"}
      </p>
      <button class="btn-primary pair-back" type="button" onclick={backToLogin}>返回登录</button>
    {/if}
  </div>
</div>

<style>
  .pair-page {
    min-height: 100dvh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--s-5) var(--s-4);
    box-sizing: border-box;
    background: var(--bg);
    color: var(--text);
  }

  .pair-card {
    width: 100%;
    max-width: 360px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s-4);
    padding: var(--s-5);
    border-radius: 16px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    text-align: center;
  }

  .pair-brand {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s-2);
  }

  .brand-icon {
    width: 40px;
    height: 40px;
    color: var(--accent);
  }

  .pair-brand h1 {
    margin: 0;
    font-family: "Hanken Grotesk", sans-serif;
    font-size: 22px;
    font-weight: 700;
    color: var(--text);
  }

  .pair-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--text);
  }

  .pair-state {
    margin: 0;
    font-size: 14px;
    line-height: 1.5;
    color: var(--text-dim);
  }

  .pair-error {
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
  }

  .pair-success {
    color: color-mix(in srgb, var(--accent-bright) 82%, var(--text));
  }

  .pair-back {
    width: auto;
    min-height: 44px;
    padding: 10px 20px;
  }
</style>
