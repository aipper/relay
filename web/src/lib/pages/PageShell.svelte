<script lang="ts">
  import { relay } from "../stores/relay-store.svelte";
  import Toast from "../components/Toast.svelte";
  import { connectionIssueLabel } from "../stores/utils";

  let { children }: { children: import("svelte").Snippet } = $props();

  const navItems = [
    { id: "sessions", icon: "layout-list", label: "会话" },
    { id: "start", icon: "play", label: "启动" },
    { id: "settings", icon: "settings", label: "设置" },
  ] as const;
</script>

{#snippet navIcon(id: string)}
  <svg class="nav-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    {#if id === "sessions"}
      <rect x="3" y="3" width="7" height="7" rx="1"/>
      <rect x="14" y="3" width="7" height="7" rx="1"/>
      <rect x="3" y="14" width="7" height="7" rx="1"/>
      <rect x="14" y="14" width="7" height="7" rx="1"/>
    {:else if id === "start"}
      <polygon points="5 3 19 12 5 21 5 3"/>
    {:else if id === "settings"}
      <circle cx="12" cy="12" r="3"/>
      <path d="M19.4 15a1.65 1.65 0 00.33 1.82l.06.06a2 2 0 010 2.83 2 2 0 01-2.83 0l-.06-.06a1.65 1.65 0 00-1.82-.33 1.65 1.65 0 00-1 1.51V21a2 2 0 01-2 2 2 2 0 01-2-2v-.09A1.65 1.65 0 009 19.4a1.65 1.65 0 00-1.82.33l-.06.06a2 2 0 01-2.83 0 2 2 0 010-2.83l.06-.06A1.65 1.65 0 004.68 15a1.65 1.65 0 00-1.51-1H3a2 2 0 01-2-2 2 2 0 012-2h.09A1.65 1.65 0 004.6 9a1.65 1.65 0 00-.33-1.82l-.06-.06a2 2 0 010-2.83 2 2 0 012.83 0l.06.06A1.65 1.65 0 009 4.68a1.65 1.65 0 001-1.51V3a2 2 0 012-2 2 2 0 012 2v.09a1.65 1.65 0 001 1.51 1.65 1.65 0 001.82-.33l.06-.06a2 2 0 012.83 0 2 2 0 010 2.83l-.06.06A1.65 1.65 0 0019.32 9a1.65 1.65 0 001.51 1H21a2 2 0 012 2 2 2 0 01-2 2h-.09a1.65 1.65 0 00-1.51 1z"/>
    {/if}
  </svg>
{/snippet}

<div class="app-shell">
  <a class="skip-link" href="#main-content">跳到主内容</a>
  <header class="topbar">
    <div class="topbar-left">
      <svg class="logo-icon" viewBox="0 0 24 24" fill="none" aria-hidden="true">
        <path d="M3 9l9-7 9 7v11a2 2 0 01-2 2H5a2 2 0 01-2-2V9z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/>
        <path d="M9 22V12h6v10" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      </svg>
      <span class="brand">Relay</span>
    </div>
    <div class="topbar-right">
      <nav class="topbar-nav" aria-label="主导航">
        {#each navItems as item (item.id)}
          <button
            class="top-nav-btn"
            class:active={relay.view === item.id}
            onclick={() => relay.navigate(item.id)}
            type="button"
            aria-current={relay.view === item.id ? "page" : undefined}
          >
            {@render navIcon(item.id)}
            <span class="nav-label">{item.label}</span>
          </button>
        {/each}
      </nav>
      <button
        class="sidebar-toggle"
        data-side={relay.sidebarSide}
        onclick={() => relay.toggleSidebarSide()}
        title={relay.sidebarSide === "left" ? "侧栏在左，点击移到右侧" : "侧栏在右，点击移到左侧"}
        aria-label="切换侧栏位置"
        type="button"
      >
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="4" width="18" height="16" rx="3"/>
          <path d="M9 4v16"/>
          <path d="M13 9h4M13 13h4M13 17h2"/>
        </svg>
      </button>
      <span
        class="conn-badge"
        data-status={relay.status === "connected" ? "connected" : "disconnected"}
        data-issue={relay.connectionIssue ?? undefined}
        role="status"
        aria-live="polite"
      >
        <span class="conn-dot" aria-hidden="true"></span>
        {relay.status === "connected"
          ? "已连接"
          : relay.status === "connecting"
            ? "连接中…"
            : relay.connectionIssue
              ? connectionIssueLabel(relay.connectionIssue)
              : "未连接"}
      </span>
    </div>
  </header>

  <main id="main-content" tabindex="-1" class="page-content" class:page-sessions={relay.view === "sessions"}>
    {@render children()}
  </main>

  <nav class="bottom-nav" aria-label="底部导航">
    {#each navItems as item (item.id)}
      <button
        class="nav-btn"
        class:active={relay.view === item.id}
        onclick={() => relay.navigate(item.id)}
        type="button"
        aria-current={relay.view === item.id ? "page" : undefined}
      >
        {@render navIcon(item.id)}
        <span class="nav-label">{item.label}</span>
      </button>
    {/each}
  </nav>

  <Toast text={relay.toastText} />
</div>

<style>
  .app-shell {
    height: 100dvh;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg);
    color: var(--text);
  }

  .topbar {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    min-height: 52px;
    box-sizing: border-box;
    padding: var(--s-2) var(--s-4);
    padding-top: calc(var(--s-2) + env(safe-area-inset-top));
    background: color-mix(in srgb, var(--bg) 88%, transparent);
    border-bottom: 1px solid var(--border);
    backdrop-filter: blur(14px);
    position: relative;
    z-index: 10;
  }

  .topbar-left {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
  }

  .logo-icon {
    width: 28px;
    height: 28px;
    padding: 5px;
    box-sizing: border-box;
    border-radius: 8px;
    background: color-mix(in srgb, var(--accent) 12%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent);
    flex: 0 0 auto;
  }

  .brand {
    font-family: "Hanken Grotesk", "SF Pro Display", Inter, "Noto Sans SC", sans-serif;
    font-weight: 700;
    font-size: 17px;
    color: var(--text);
    letter-spacing: -0.03em;
  }

  .topbar-right {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
  }

  .topbar-nav {
    display: none;
    align-items: center;
    gap: 2px;
    padding: 3px;
    border-radius: 12px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--surface) 82%, transparent);
    box-shadow: var(--shadow-sm);
  }

  .top-nav-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 12px;
    border-radius: 9px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-dim);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }

  .top-nav-btn .nav-icon {
    width: 15px;
    height: 15px;
    flex: 0 0 auto;
  }

  .top-nav-btn:hover {
    color: var(--text);
    background: var(--surface-2);
  }

  .top-nav-btn.active {
    color: color-mix(in srgb, var(--accent) 58%, var(--text));
    background: color-mix(in srgb, var(--accent) 12%, var(--surface));
    border-color: color-mix(in srgb, var(--accent) 26%, transparent);
    box-shadow: 0 1px 2px color-mix(in srgb, var(--text) 8%, transparent);
  }

  .top-nav-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .sidebar-toggle {
    display: none;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    padding: 0;
    flex: 0 0 auto;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-dim);
    cursor: pointer;
  }

  .sidebar-toggle svg {
    display: block;
    flex: 0 0 auto;
  }

  .sidebar-toggle[data-side="right"] svg {
    transform: scaleX(-1);
  }

  .sidebar-toggle:hover {
    border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
    background: var(--surface-2);
    color: var(--accent);
  }

  .sidebar-toggle:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .conn-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-dim);
    padding: 4px 10px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface);
    white-space: nowrap;
  }

  .conn-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--muted);
  }

  .conn-badge[data-status="connected"] .conn-dot {
    background: var(--success);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--success) 16%, transparent);
  }

  .conn-badge[data-issue="auth"] {
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
  }

  .conn-badge[data-issue="auth"] .conn-dot {
    background: var(--danger);
  }

  .conn-badge[data-issue="host_offline"] {
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
  }

  .conn-badge[data-issue="host_offline"] .conn-dot {
    background: var(--warning);
  }

  .conn-badge[data-issue="limited"] {
    color: color-mix(in srgb, var(--accent) 55%, var(--text));
  }

  .conn-badge[data-issue="limited"] .conn-dot {
    background: var(--accent);
  }

  .page-content {
    flex: 1 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    padding: var(--s-4);
    overflow-y: auto;
  }

  .page-content.page-sessions {
    padding: var(--s-2) var(--s-3);
    overflow: hidden;
  }

  .bottom-nav {
    flex: 0 0 auto;
    display: flex;
    background: color-mix(in srgb, var(--surface) 92%, transparent);
    border-top: 1px solid var(--border);
    padding-bottom: env(safe-area-inset-bottom);
    backdrop-filter: blur(14px);
    box-shadow: 0 -6px 18px color-mix(in srgb, var(--text) 5%, transparent);
  }

  .nav-btn {
    flex: 1;
    min-height: 54px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 3px;
    padding: 6px 4px;
    border: none;
    border-radius: 0;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
  }

  .nav-btn.active {
    color: color-mix(in srgb, var(--accent) 62%, var(--text));
  }

  .nav-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .nav-icon {
    width: 22px;
    height: 22px;
  }

  .nav-label {
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.02em;
  }

  /* Desktop / wide tablet: navigation lives in the topbar; no bottom nav. */
  @media (min-width: 769px) {
    .topbar-nav {
      display: flex;
    }

    .bottom-nav {
      display: none;
    }

    .page-content {
      padding: var(--s-4) var(--s-6);
    }

    .page-content.page-sessions {
      padding: var(--s-3) var(--s-4);
    }
  }

  @media (min-width: 1025px) {
    .sidebar-toggle {
      display: inline-flex;
    }
  }

  /* Tablet portrait / phone: bottom nav only (<=768). */
  @media (max-width: 768px) {
    .page-content {
      padding: var(--s-3);
    }

    .page-content.page-sessions {
      padding: var(--s-2) var(--s-3);
    }

    .nav-btn {
      padding: 6px 4px;
    }

    .nav-btn .nav-icon {
      width: 20px;
      height: 20px;
    }
  }

  @media (max-width: 767px) {
    .conn-badge {
      font-size: var(--fs-meta);
    }

    .nav-label {
      font-size: var(--fs-micro);
    }
  }

  /* Paper & Ink refinements (WEB-087) */
  .topbar {
    min-height: 48px;
    padding: 6px var(--s-4);
    padding-top: calc(6px + env(safe-area-inset-top));
    background: var(--surface);
    backdrop-filter: none;
  }

  .topbar-left {
    gap: 9px;
  }

  .logo-icon {
    width: 24px;
    height: 24px;
    padding: 1px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--accent-bright);
  }

  .brand {
    font-family: var(--font-sans);
    font-weight: 650;
    font-size: 16px;
    letter-spacing: -0.03em;
  }

  .topbar-right {
    gap: var(--s-3);
  }

  .topbar-nav {
    gap: 2px;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    box-shadow: none;
  }

  .top-nav-btn {
    height: 32px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-dim);
    font-size: 13px;
    font-weight: 540;
    box-shadow: inset 0 -2px 0 transparent;
  }

  .top-nav-btn:hover {
    background: transparent;
    color: var(--text);
  }

  .top-nav-btn.active {
    color: var(--text);
    background: transparent;
    border-color: transparent;
    box-shadow: inset 0 -2px 0 var(--accent-bright);
  }

  .sidebar-toggle {
    width: 30px;
    height: 30px;
    border: 0;
    border-radius: 6px;
    background: transparent;
  }

  .sidebar-toggle:hover {
    border: 0;
    background: var(--surface-2);
    color: var(--text);
  }

  .conn-badge {
    gap: 6px;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-dim);
  }

  .conn-badge[data-status="connected"] .conn-dot {
    box-shadow: none;
  }

  .page-content {
    padding: var(--s-4) var(--s-5);
    background: var(--bg);
  }

  .page-content.page-sessions {
    padding: 10px 12px;
    background: var(--bg);
  }

  .bottom-nav {
    background: var(--surface);
    box-shadow: none;
    backdrop-filter: none;
  }

  .nav-btn {
    min-height: 52px;
    background: transparent;
    color: var(--text-dim);
    box-shadow: inset 0 2px 0 transparent;
  }

  .nav-btn.active {
    color: var(--accent-bright);
    box-shadow: inset 0 2px 0 var(--accent-bright);
  }

  .nav-label {
    font-size: 10px;
    letter-spacing: 0.01em;
  }

  @media (min-width: 769px) {
    .page-content {
      padding: var(--s-5) var(--s-6);
    }

    .page-content.page-sessions {
      padding: 12px 14px;
    }
  }

  @media (max-width: 768px) {
    .page-content {
      padding: var(--s-3);
    }

    .page-content.page-sessions {
      padding: 8px 10px;
    }
  }

</style>
