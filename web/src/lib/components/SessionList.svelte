<script lang="ts">
  import SessionSelector from "../SessionSelector.svelte";

  export let token: string = "";
  export let selectedRunId: string = "";
  export let sessionSearch: string = "";
  export let apiBaseUrl: string = "";

  export let runGroups: any[] = [];
  export let statusLabel: (r: any) => any = () => ({ kind: "", label: "" });
  export let sessionTitle: (r: any) => string = () => "";
  export let sessionSummary: (r: any) => string = () => "";
  export let formatRelativeTime: (ts: string | null) => string = () => "";

  export let onSelectSession: (id: string) => void = () => {};
  export let onRefresh: () => Promise<void> = async () => {};
  export let onSessionSelect: (e: CustomEvent<string>) => void = () => {};
  export let deadSessionByRun: Record<string, { reason: string }> = {};
  export let deadReasonText: (reason: string) => string = () => "";

  let showSessionSelector = false;
  let hostGroupCollapsed: Record<string, boolean> = {};

  function toggleHostGroup(hostId: string) {
    hostGroupCollapsed[hostId] = !hostGroupCollapsed[hostId];
    hostGroupCollapsed = hostGroupCollapsed;
  }

  let projectCollapsed: Record<string, boolean> = {};

  function toggleProject(id: string) {
    projectCollapsed[id] = !projectCollapsed[id];
    projectCollapsed = projectCollapsed;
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

  $: hostGroups = runGroups;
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

  <div class="sl-search">
    <span class="sl-search-icon" aria-hidden="true">⌕</span>
    <input bind:value={sessionSearch} placeholder="Search sessions, repos, tools…" aria-label="搜索会话" />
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
    <button class="sl-row" class:selected={selectedRunId === r.id} data-stale={r.status === "stale" || deadReason ? "1" : "0"} on:click={() => onSelectSession(r.id)}>
      <span class="sl-dot" data-kind={st.kind} title={st.label} aria-hidden="true"></span>
      <span class="sl-main">
        {#if title}
          <span class="sl-title">{title}</span>
        {/if}
        <span class="sl-sub">
          <span class="sl-tool">{r.tool ?? ""}</span>
          {#if r.pending_op_tool}<span class="sl-op">{r.pending_op_tool}</span>{/if}
          {#if r.pending_op_args_summary}<span class="sl-op-args">{r.pending_op_args_summary}</span>{/if}
          {#if r.status === "awaiting_approval"}
            <span class="sl-await">· {st.label}</span>
          {:else if summary}
            <span class="sl-summary">· {summary}</span>
          {/if}
          <span class="sl-time">· {formatRelativeTime(r.last_active_at ?? r.started_at)}</span>
        </span>
      </span>
      <span class="sl-go" aria-hidden="true">›</span>
    </button>
  {/snippet}

  <div class="sl-groups">
    {#each runGroups as g (g.host_id)}
      {@const projects = groupByProject(g.sessions)}
      {@const useProjectLayer = projects.length >= 2}
      <section class="sl-group">
        <button class="sl-group-header" on:click={() => toggleHostGroup(g.host_id)} aria-expanded={!hostGroupCollapsed[g.host_id]}>
          <span class="sl-group-name">{g.display_name}</span>
          <span class="sl-count">{g.sessions.length}</span>
          <span class="sl-collapse">{hostGroupCollapsed[g.host_id] ? "▸" : "▾"}</span>
        </button>
        {#if !hostGroupCollapsed[g.host_id]}
          <div class="sl-rows">
            {#if useProjectLayer}
              {#each projects as p (p.key)}
                {@const pid = `${g.host_id}|${p.key}`}
                <div class="sl-project">
                  <button class="sl-project-header" on:click={() => toggleProject(pid)} aria-expanded={!projectCollapsed[pid]} title={p.cwd || "未指定项目"}>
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
      on:click={() => { showSessionSelector = !showSessionSelector; }}
      disabled={!token}
    >
      + {showSessionSelector ? "Close" : "New Session"}
    </button>
  </div>
</div>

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

  .sl-collapse {
    margin-left: auto;
    font-size: 11px;
    color: var(--text-dim);
  }

  .sl-rows {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 8px;
  }

  .sl-project {
    display: flex;
    flex-direction: column;
  }

  .sl-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    text-align: left;
    padding: 11px 12px;
    border-radius: 14px;
    border: 1px solid var(--border);
    background: var(--surface);
    cursor: pointer;
    transition: border-color 140ms ease, background-color 140ms ease;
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

  .sl-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .sl-title {
    font-weight: 700;
    font-size: 13px;
    line-height: 1.3;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sl-sub {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-size: 11px;
    color: var(--text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sl-tool {
    font-weight: 700;
    flex: 0 0 auto;
  }

  .sl-op,
  .sl-op-args,
  .sl-summary,
  .sl-await,
  .sl-time {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sl-await {
    color: var(--warning);
    font-weight: 700;
  }

  .sl-go {
    color: var(--text-dim);
    font-size: 18px;
    line-height: 1;
    flex: 0 0 auto;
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
</style>
