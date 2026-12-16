<script lang="ts">
  import { tick } from "svelte";
  import SessionSelector from "../SessionSelector.svelte";
  import ToolsPanel from "./ToolsPanel.svelte";

  export let token: string = "";
  export let selectedRunId: string = "";
  export let sessionSearch: string = "";
  export let apiBaseUrl: string = "";

  export let runGroups: any[] = [];
  export let statusLabel: (r: any) => any = () => ({ kind: "", label: "" });
  export let sessionTitle: (r: any) => string = () => "";
  export let sessionSummary: (r: any) => string = () => "";
  export let formatRelativeTime: (ts: string | null) => string = () => "";
  export let isMobile: boolean = false;
  export let status: string = "";
  export let hostGroupCollapsed: Record<string, boolean> = {};

  export let onSelectSession: (id: string) => void = () => {};
  export let onRefresh: () => Promise<void> = async () => {};
  export let onSessionSelect: (e: CustomEvent<string>) => void = () => {};
  export let deadSessionByRun: Record<string, { reason: string }> = {};
  export let deadReasonText: (reason: string) => string = () => "";
  export let onToggleHostGroup: (hostId: string) => void = () => {};
  export let onStopSession: (runId: string) => void = () => {};

  // Files tab (reuses the existing read-only ToolsPanel capabilities).
  export let filePath: string = "";
  export let fileContent: string = "";
  export let fileError: string = "";
  export let searchQuery: string = "";
  export let searchMatches: any[] = [];
  export let searchTruncated: boolean = false;
  export let searchError: string = "";
  export let gitDiffPath: string = "";
  export let gitStatus: string = "";
  export let gitDiff: string = "";
  export let gitError: string = "";
  export let onFetchFile: () => void = () => {};
  export let onSearchFiles: () => void = () => {};
  export let onFetchGitStatus: () => void = () => {};
  export let onFetchGitDiff: () => void = () => {};

  const SIDEBAR_TAB_KEY = "relay:sidebar-tab";
  let activeTab: "sessions" | "files" = "sessions";
  try {
    const saved = localStorage.getItem(SIDEBAR_TAB_KEY);
    if (saved === "sessions" || saved === "files") activeTab = saved;
  } catch { /* private mode */ }

  function setTab(tab: "sessions" | "files") {
    activeTab = tab;
    try { localStorage.setItem(SIDEBAR_TAB_KEY, tab); } catch { /* ignore */ }
  }

  let showSessionSelector = false;

  function toggleHost(hostId: string, altKey: boolean) {
    if (!altKey) {
      onToggleHostGroup(hostId);
      return;
    }
    const anyExpanded = runGroups.some((g: any) => !hostGroupCollapsed[g.host_id]);
    for (const g of runGroups) {
      const collapsed = Boolean(hostGroupCollapsed[g.host_id]);
      if (anyExpanded ? !collapsed : collapsed) onToggleHostGroup(g.host_id);
    }
  }

  function groupCounts(sessions: any[]) {
    let running = 0;
    let pending = 0;
    for (const r of sessions) {
      if (r.status === "running") running += 1;
      if (r.status === "awaiting_approval" || r.status === "awaiting_input") pending += 1;
    }
    return { running, pending };
  }

  function canStop(r: any): boolean {
    return r.status === "running" || r.status === "awaiting_approval" || r.status === "awaiting_input";
  }

  let projectCollapsed: Record<string, boolean> = {};
  let menuTrigger: HTMLElement | null = null;
  let rowMenu: { run: any; x: number; y: number; mobile: boolean } | null = null;

  function openRowMenu(r: any, ev: MouseEvent) {
    ev.preventDefault();
    ev.stopPropagation();
    const el = ev.currentTarget as HTMLElement | null;
    const rect = el?.getBoundingClientRect();
    const mobile = isMobile || (typeof window !== "undefined" && window.matchMedia("(max-width: 640px)").matches);
    const rawX = ev.clientX || (rect ? rect.right - 8 : 8);
    const rawY = ev.clientY || (rect ? rect.bottom + 6 : 8);
    const maxX = typeof window !== "undefined" ? window.innerWidth - 180 : rawX;
    const maxY = typeof window !== "undefined" ? window.innerHeight - 190 : rawY;
    menuTrigger = el;
    rowMenu = {
      run: r,
      mobile,
      x: Math.max(8, Math.min(rawX, maxX)),
      y: Math.max(8, Math.min(rawY, maxY)),
    };
  }

  function closeMenu() {
    rowMenu = null;
    const el = menuTrigger;
    menuTrigger = null;
    if (el && typeof document !== "undefined" && document.contains(el)) el.focus();
  }

  function handleMenuKeydown(ev: KeyboardEvent) {
    if (ev.key === "Escape") {
      ev.preventDefault();
      closeMenu();
    }
  }

  function focusFirst(node: HTMLElement) {
    void tick().then(() => {
      const first = node.querySelector<HTMLElement>(".sl-menu-item:not([disabled])");
      (first ?? node).focus();
    });
  }

  function menuJump(r: any) {
    closeMenu();
    onSelectSession(r.id);
  }

  function menuRefresh() {
    closeMenu();
    void onRefresh();
  }

  function menuStop(r: any) {
    if (!canStop(r)) return;
    closeMenu();
    onStopSession(r.id);
  }

  function toggleProject(id: string) {
    projectCollapsed = { ...projectCollapsed, [id]: !projectCollapsed[id] };
  }

  function projectLabel(cwd: string): string {
    if (!cwd) return "未指定项目";
    const parts = cwd.replace(/\/+$/, "").split("/").filter(Boolean);
    return parts[parts.length - 1] || cwd;
  }

  function tsDesc(a: any, b: any): number {
    const ta = (a.last_active_at ?? a.started_at ?? "") + "";
    const tb = (b.last_active_at ?? b.started_at ?? "") + "";
    return tb.localeCompare(ta);
  }

  function groupByProject(sessions: any[]) {
    const map = new Map<
      string,
      { key: string; label: string; cwd: string; sessions: any[]; latest: string }
    >();
    for (const r of sessions) {
      const cwd = (r.cwd ?? "") + "";
      const key = cwd || "__none__";
      let grp = map.get(key);
      if (!grp) {
        grp = { key, label: projectLabel(cwd), cwd, sessions: [], latest: "" };
        map.set(key, grp);
      }
      grp.sessions.push(r);
      const ts = (r.last_active_at ?? r.started_at ?? "") + "";
      if (ts > grp.latest) grp.latest = ts;
    }
    const arr = Array.from(map.values());
    arr.sort((a, b) => (b.latest > a.latest ? 1 : b.latest < a.latest ? -1 : 0));
    for (const g of arr) g.sessions.sort(tsDesc);
    return arr;
  }
</script>

<div class="sl-root">
  <header class="sl-appbar">
    <span class="sl-brand">CodeRemote</span>
    <span class="sl-live">
      <span class="sl-online-dot" data-on={token ? "1" : "0"} aria-hidden="true"></span>
      Agent Live
    </span>
    <button class="sl-refresh" on:click={onRefresh} disabled={!token} title="刷新" aria-label="刷新">
      ↻
    </button>
  </header>

  <div class="sl-tabs" role="tablist" aria-label="侧栏视图">
    <button
      class="sl-tab"
      class:active={activeTab === "sessions"}
      role="tab"
      aria-selected={activeTab === "sessions"}
      data-testid="sidebar-tab-sessions"
      on:click={() => setTab("sessions")}
      type="button"
    >Sessions</button>
    <button
      class="sl-tab"
      class:active={activeTab === "files"}
      role="tab"
      aria-selected={activeTab === "files"}
      data-testid="sidebar-tab-files"
      on:click={() => setTab("files")}
      type="button"
    >Files</button>
  </div>

  {#if activeTab === "files"}
    <div class="sl-files" role="tabpanel" aria-label="Files">
      <ToolsPanel
        bind:filePath
        {fileContent}
        {fileError}
        bind:searchQuery
        {searchMatches}
        {searchTruncated}
        {searchError}
        bind:gitDiffPath
        {gitStatus}
        {gitDiff}
        {gitError}
        {selectedRunId}
        {status}
        {onFetchFile}
        {onSearchFiles}
        {onFetchGitStatus}
        {onFetchGitDiff}
      />
    </div>
  {:else}
    <div class="sl-search">
      <span class="sl-search-icon" aria-hidden="true">⌕</span>
      <input type="search" bind:value={sessionSearch} placeholder="Search sessions, repos, tools…" aria-label="搜索会话" />
    </div>

    {#if showSessionSelector}
      <SessionSelector
        {token}
        baseUrl={apiBaseUrl}
        currentSessionId={selectedRunId}
        on:select={onSessionSelect}
      />
    {/if}

    {#snippet sessionCard(r)}
      {@const deadReason = deadSessionByRun[r.id]?.reason}
      {@const st = deadReason ? { label: deadReasonText(deadReason), kind: "stale" } : statusLabel(r)}
      {@const title = sessionTitle(r)}
      {@const summary = sessionSummary(r)}
      {@const pending = r.status === "awaiting_approval" || r.status === "awaiting_input" || Boolean(deadReason)}
      {@const menuOpen = rowMenu?.run?.id === r.id}
      <div class="sl-row-wrap" class:selected={selectedRunId === r.id} class:menu-open={menuOpen}>
        <button
          class="sl-row"
          class:selected={selectedRunId === r.id}
          data-stale={r.status === "stale" || deadReason ? "1" : "0"}
          type="button"
          on:click={() => onSelectSession(r.id)}
          on:contextmenu={(e) => openRowMenu(r, e)}
        >
          <span class="sl-dot" data-kind={st.kind} aria-hidden="true"></span>
          <span class="sl-title">{title || r.tool || r.id}</span>
          {#if !pending && summary}
            <span class="sl-summary">{summary}</span>
          {/if}
          <span class="sl-right">
            {#if pending}
              <span class="sl-badge">{st.label}</span>
            {:else}
              <span class="sl-time">{formatRelativeTime(r.last_active_at ?? r.started_at)}</span>
            {/if}
          </span>
        </button>
        <button
          class="sl-more"
          type="button"
          aria-label="更多动作"
          aria-haspopup="menu"
          on:click={(e) => openRowMenu(r, e)}
        >⋯</button>
      </div>
    {/snippet}

    <div class="sl-groups">
      {#each runGroups as g (g.host_id)}
        {@const projects = groupByProject(g.sessions)}
        {@const counts = groupCounts(g.sessions)}
        {@const useProjectLayer = projects.length >= 2}
        <section class="sl-group">
          <button
            class="sl-group-header"
            type="button"
            on:click={(e) => toggleHost(g.host_id, e.altKey)}
            aria-expanded={!hostGroupCollapsed[g.host_id]}
          >
            <span class="sl-group-name">{g.display_name}</span>
            <span class="sl-count">{g.sessions.length}</span>
            {#if counts.running > 0}
              <span class="sl-badge-run" title="运行中">{counts.running}</span>
            {/if}
            {#if counts.pending > 0}
              <span class="sl-badge-wait" title="待审批/待输入">{counts.pending}</span>
            {/if}
            <span class="sl-collapse">{hostGroupCollapsed[g.host_id] ? "▸" : "▾"}</span>
          </button>
          {#if !hostGroupCollapsed[g.host_id]}
            <div class="sl-rows">
              {#if useProjectLayer}
                {#each projects as p (p.key)}
                  {@const pid = `${g.host_id}|${p.key}`}
                  <div class="sl-project">
                    <button
                      class="sl-project-header"
                      type="button"
                      on:click={() => toggleProject(pid)}
                      aria-expanded={!projectCollapsed[pid]}
                      title={p.cwd || "未指定项目"}
                    >
                      <span class="sl-project-name">{p.label}</span>
                      <span class="sl-count">{p.sessions.length}</span>
                      <span class="sl-collapse">{projectCollapsed[pid] ? "▸" : "▾"}</span>
                    </button>
                    {#if !projectCollapsed[pid]}
                      <div class="sl-rows">
                        {#each p.sessions as r (r.id)}
                          {@render sessionCard(r)}
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/each}
              {:else}
                {#each projects[0]?.sessions ?? [] as r (r.id)}
                  {@render sessionCard(r)}
                {/each}
              {/if}
            </div>
          {/if}
        </section>
      {/each}
    </div>

    <div class="sl-new-wrap">
      <button
        class="sl-new"
        type="button"
        on:click={() => { showSessionSelector = !showSessionSelector; }}
        disabled={!token}
      >
        + {showSessionSelector ? "Close" : "New Session"}
      </button>
    </div>
  {/if}
</div>

{#if rowMenu}
  <div class="sl-menu-overlay" role="presentation" on:click={closeMenu} on:contextmenu={(e) => { e.preventDefault(); closeMenu(); }}></div>
  <div
    class="sl-menu"
    class:sheet={rowMenu.mobile}
    role={rowMenu.mobile ? "dialog" : "menu"}
    aria-modal={rowMenu.mobile ? "true" : undefined}
    aria-label="会话操作"
    tabindex="-1"
    style={rowMenu.mobile ? "" : `left:${rowMenu.x}px; top:${rowMenu.y}px`}
    use:focusFirst
    on:keydown={handleMenuKeydown}
  >
    <div class="sl-menu-title">{sessionTitle(rowMenu.run) || rowMenu.run.id}</div>
    <button class="sl-menu-item" type="button" role="menuitem" on:click={() => menuJump(rowMenu!.run)}>跳转</button>
    <button class="sl-menu-item" type="button" role="menuitem" on:click={menuRefresh}>刷新</button>
    <button
      class="sl-menu-item"
      type="button"
      role="menuitem"
      disabled={!canStop(rowMenu.run)}
      on:click={() => menuStop(rowMenu!.run)}
    >停止</button>
    {#if rowMenu.mobile}
      <button class="sl-menu-item sl-menu-cancel" type="button" on:click={closeMenu}>Cancel</button>
    {/if}
  </div>
{/if}

<style>
  .sl-root {
    display: flex;
    flex-direction: column;
    gap: 12px;
    background: var(--bg);
    color: var(--text);
    min-height: 100%;
  }

  .sl-appbar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 4px 0 4px;
  }

  .sl-brand {
    font-weight: 800;
    font-size: 15px;
    letter-spacing: -0.01em;
  }

  .sl-live {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    color: var(--text-dim);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 3px 10px;
  }

  .sl-online-dot {
    width: 7px;
    height: 7px;
    border-radius: 999px;
    background: var(--text-dim);
    flex: 0 0 auto;
  }

  .sl-online-dot[data-on="1"] {
    background: #22c55e;
    box-shadow: 0 0 0 3px rgba(34, 197, 94, 0.18);
  }

  .sl-refresh {
    margin-left: auto;
    width: 30px;
    height: 30px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-dim);
    font-size: 15px;
    line-height: 1;
    cursor: pointer;
  }

  .sl-refresh:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--accent);
  }

  .sl-refresh:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .sl-tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    padding: 4px;
    border-radius: 12px;
    border: 1px solid var(--border);
    background: var(--surface);
  }

  .sl-tab {
    height: 34px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: var(--text-dim);
    font-size: 13px;
    font-weight: 800;
    cursor: pointer;
  }

  .sl-tab:hover {
    color: var(--text);
  }

  .sl-tab.active {
    background: var(--surface-2);
    color: var(--text);
    box-shadow: var(--shadow-sm);
  }

  .sl-search {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 9px 12px;
  }

  .sl-search-icon {
    color: var(--text-dim);
    font-size: 14px;
    flex: 0 0 auto;
  }

  .sl-search input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    color: var(--text);
    font-size: 13px;
  }

  .sl-search input::placeholder {
    color: var(--text-dim);
  }

  .sl-groups {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding-bottom: 76px;
  }

  .sl-group-header,
  .sl-project-header {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    background: transparent;
    border: none;
    padding: 2px 4px;
    cursor: pointer;
    text-align: left;
  }

  .sl-group-name,
  .sl-project-name {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-dim);
  }

  .sl-count {
    font-size: 10px;
    font-weight: 800;
    color: var(--text-dim);
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 1px 7px;
    min-width: 20px;
    text-align: center;
  }

  .sl-badge-run,
  .sl-badge-wait {
    font-size: 10px;
    font-weight: 800;
    border-radius: 999px;
    padding: 1px 6px;
    min-width: 18px;
    text-align: center;
    line-height: 1.5;
  }

  .sl-badge-run {
    color: var(--success);
    background: color-mix(in srgb, var(--success) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--success) 30%, transparent);
  }

  .sl-badge-wait {
    color: var(--warning);
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 30%, transparent);
  }

  .sl-collapse {
    margin-left: auto;
    font-size: 11px;
    color: var(--text-dim);
  }

  .sl-rows {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 6px;
  }

  .sl-project {
    display: flex;
    flex-direction: column;
  }

  .sl-row-wrap {
    position: relative;
    display: flex;
    align-items: center;
  }

  .sl-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    text-align: left;
    padding: 10px 34px 10px 10px;
    min-height: 40px;
    box-sizing: border-box;
    border-radius: 12px;
    border: 1px solid var(--border);
    background: var(--surface);
    cursor: pointer;
    transition: border-color 140ms ease, background-color 140ms ease;
    min-width: 0;
  }

  .sl-row:hover {
    border-color: var(--accent);
  }

  .sl-row.selected {
    border-color: var(--accent);
    background: var(--surface-2);
  }

  .sl-row[data-stale="1"] {
    opacity: 0.55;
  }

  .sl-dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: #6b7280;
    flex: 0 0 auto;
  }

  .sl-dot[data-kind="running"] {
    background: #22c55e;
  }

  .sl-dot[data-kind="warning"] {
    background: var(--warning);
  }

  .sl-dot[data-kind="error"] {
    background: var(--danger);
  }

  .sl-dot[data-kind="done"],
  .sl-dot[data-kind="stale"] {
    background: #6b7280;
  }

  .sl-title {
    font-weight: 700;
    font-size: 13px;
    line-height: 1.3;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 0 1 auto;
    min-width: 0;
  }

  .sl-summary {
    font-size: 11px;
    color: var(--text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1 1 auto;
    min-width: 0;
  }

  .sl-right {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    margin-left: auto;
  }

  .sl-time {
    font-size: 11px;
    color: var(--text-dim);
    white-space: nowrap;
  }

  .sl-badge {
    font-size: 10px;
    font-weight: 800;
    color: var(--warning);
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 30%, transparent);
    border-radius: 999px;
    padding: 1px 7px;
    white-space: nowrap;
  }

  .sl-more {
    position: absolute;
    right: 4px;
    top: 50%;
    transform: translateY(-50%);
    width: 28px;
    height: 28px;
    border-radius: 8px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-dim);
    font-size: 15px;
    line-height: 1;
    cursor: pointer;
    opacity: 0;
    transition: opacity 120ms ease, border-color 120ms ease;
  }

  .sl-row-wrap:hover .sl-more,
  .sl-row-wrap:focus-within .sl-more,
  .sl-row-wrap.menu-open .sl-more {
    opacity: 1;
  }

  .sl-more:hover {
    color: var(--text);
    border-color: var(--border);
    background: var(--surface-2);
  }

  .sl-files {
    min-width: 0;
    padding-bottom: 76px;
  }

  .sl-new-wrap {
    position: sticky;
    bottom: 12px;
    padding-top: 8px;
    background: linear-gradient(to top, var(--bg) 70%, transparent);
  }

  .sl-new {
    width: 100%;
    border: none;
    border-radius: 14px;
    background: var(--accent);
    color: #fff;
    font-size: 14px;
    font-weight: 800;
    padding: 13px 16px;
    cursor: pointer;
  }

  .sl-new:hover:not(:disabled) {
    background: var(--accent-bright);
  }

  .sl-new:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .sl-menu-overlay {
    position: fixed;
    inset: 0;
    z-index: 190;
    background: transparent;
  }

  .sl-menu {
    position: fixed;
    z-index: 191;
    min-width: 164px;
    max-width: 220px;
    padding: 6px;
    border-radius: 14px;
    border: 1px solid var(--border);
    background: var(--surface);
    box-shadow: var(--shadow-md);
    display: flex;
    flex-direction: column;
    gap: 2px;
    outline: none;
  }

  .sl-menu:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .sl-menu-title {
    padding: 6px 10px;
    font-size: 11px;
    font-weight: 800;
    color: var(--text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sl-menu-item {
    width: 100%;
    height: 36px;
    padding: 0 12px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: var(--text);
    font-size: 13px;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }

  .sl-menu-item:hover:not(:disabled),
  .sl-menu-item:focus-visible {
    background: var(--surface-2);
    outline: none;
  }

  .sl-menu-item:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .sl-menu.sheet {
    left: 0;
    right: 0;
    bottom: 0;
    max-width: 100%;
    min-width: 0;
    border-radius: 16px 16px 0 0;
    padding: 10px 12px calc(12px + env(safe-area-inset-bottom, 0px));
  }

  .sl-menu.sheet .sl-menu-item {
    height: 44px;
    font-size: 14px;
  }

  .sl-menu-cancel {
    margin-top: 4px;
    text-align: center;
    color: var(--text-dim);
  }

  .sl-menu-overlay:has(+ .sl-menu.sheet) {
    background: rgba(17, 24, 39, 0.45);
  }

  .sl-tab:focus-visible,
  .sl-row:focus-visible,
  .sl-more:focus-visible,
  .sl-group-header:focus-visible,
  .sl-project-header:focus-visible,
  .sl-new:focus-visible,
  .sl-refresh:focus-visible,
  .sl-search input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  @media (max-width: 640px) {
    .sl-row {
      min-height: 44px;
    }

    .sl-more {
      opacity: 1;
    }
  }
</style>
