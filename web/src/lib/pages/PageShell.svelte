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
      <button class="sidebar-toggle" onclick={() => relay.toggleSidebarSide()} title={relay.sidebarSide === "left" ? "侧栏在左，点击移到右侧" : "侧栏在右，点击移到左侧"} aria-label="切换侧栏位置" type="button">
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          {#if relay.sidebarSide === "left"}
            <rect x="3" y="4" width="6" height="16" rx="1"/>
            <line x1="13" y1="8" x2="20" y2="8"/>
            <line x1="13" y1="12" x2="20" y2="12"/>
            <line x1="13" y1="16" x2="20" y2="16"/>
          {:else}
            <rect x="15" y="4" width="6" height="16" rx="1"/>
            <line x1="4" y1="8" x2="11" y2="8"/>
            <line x1="4" y1="12" x2="11" y2="12"/>
            <line x1="4" y1="16" x2="11" y2="16"/>
          {/if}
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

  <main class="page-content" class:page-sessions={relay.view === "sessions"}>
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
    min-height: 48px;
    box-sizing: border-box;
    padding: var(--s-2) var(--s-3);
    padding-top: calc(var(--s-2) + env(safe-area-inset-top));
    background: var(--bg);
    border-bottom: 1px solid var(--border);
  }

  .topbar-left {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
  }

  .logo-icon {
    width: 22px;
    height: 22px;
    color: var(--accent);
    flex: 0 0 auto;
  }

  .brand {
    font-family: "Hanken Grotesk", sans-serif;
    font-weight: 700;
    font-size: 18px;
    color: var(--text);
    letter-spacing: -0.02em;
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
    gap: var(--s-1);
  }

  .top-nav-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--r-md, 10px);
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-dim);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }

  .top-nav-btn .nav-icon {
    width: 16px;
    height: 16px;
  }

  .top-nav-btn:hover {
    color: var(--text);
    background: var(--surface-2);
  }

  .top-nav-btn.active {
    color: color-mix(in srgb, var(--accent) 55%, var(--text));
    background: var(--surface-2);
    border-color: color-mix(in srgb, var(--accent) 30%, transparent);
  }

  .top-nav-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .sidebar-toggle {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: var(--r-sm, 6px);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    cursor: pointer;
  }

  .sidebar-toggle:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  .sidebar-toggle:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .conn-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 600;
    color: var(--muted);
    padding: 3px 10px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--bg-surface);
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
    background: var(--bg);
    border-top: 1px solid var(--border);
    padding-bottom: env(safe-area-inset-bottom);
  }

  .nav-btn {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 8px 4px;
    border: none;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }

  .nav-btn.active {
    color: color-mix(in srgb, var(--accent) 55%, var(--text));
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
</style>
