<script lang="ts">
  import { createEventDispatcher, onMount } from "svelte";

  export let authenticated: boolean = false;
  export let currentSessionId: string = "";
  export let baseUrl: string = "";

  interface ThreadRow {
    id: string;
    host_id?: string | null;
    project_id?: string | null;
    title?: string;
    last_active_at?: string | null;
    created_at?: string;
    run_count?: number;
    active_run_id?: string | null;
    current_run?: {
      id: string;
      host_id: string;
      tool: string;
      cwd: string;
      status: string;
      started_at: string;
      last_active_at?: string | null;
    } | null;
  }

  const dispatch = createEventDispatcher<{ select: string }>();

  let sessions: ThreadRow[] = [];
  let loading = false;
  let error = "";

  onMount(() => {
    fetchSessions();
  });

  async function fetchSessions() {
    if (!authenticated || !baseUrl) {
      error = "Missing auth or base URL";
      return;
    }
    loading = true;
    error = "";
    try {
      const resp = await fetch(`${baseUrl}/threads/recent?limit=50`, {
        credentials: "same-origin",
      });
      if (!resp.ok) {
        throw new Error(`HTTP ${resp.status}`);
      }
      sessions = await resp.json();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  function selectSession(session: ThreadRow) {
    dispatch("select", session.id);
  }

  function formatTime(iso: string): string {
    const d = new Date(iso);
    const now = new Date();
    const diff = now.getTime() - d.getTime();
    if (diff < 60_000) return "刚刚";
    if (diff < 3600_000) return `${Math.floor(diff / 60_000)} 分钟前`;
    if (diff < 86400_000) return `${Math.floor(diff / 3600_000)} 小时前`;
    return d.toLocaleDateString("zh-CN");
  }

  function statusLabel(status: string): string {
    const labels: Record<string, string> = {
      running: "运行中",
      exited: "已退出",
      awaiting_approval: "待批准",
    };
    return labels[status] ?? status;
  }
</script>

<div class="session-selector">
  <div class="header">
    <h3>选择会话</h3>
    <button on:click={fetchSessions} disabled={loading} class="refresh-btn">
      {loading ? "加载中…" : "刷新"}
    </button>
  </div>

  {#if error}
    <div class="error">{error}</div>
  {/if}

  {#if sessions.length === 0 && !loading && !error}
    <div class="empty">暂无会话</div>
  {:else}
    <ul class="session-list">
      {#each sessions as session (session.id)}
        <li class:active={session.id === currentSessionId}>
          <button class="session-item" on:click={() => selectSession(session)} type="button">
            <span class="session-id">{session.title || session.current_run?.cwd || session.id}</span>
            <span class="session-tool">{session.current_run?.tool || ""}</span>
            <span class="session-status" data-status={session.current_run?.status || "exited"}>{statusLabel(session.current_run?.status || "exited")}</span>
            <span class="session-time">{formatTime(session.last_active_at ?? session.current_run?.started_at ?? session.created_at ?? "")}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .session-selector {
    margin-top: 12px;
    margin-bottom: 12px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--bg-surface);
    padding: 12px;
  }
  .header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 8px;
  }
  .header h3 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }
  .refresh-btn {
    background: none;
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 4px 8px;
    font-size: 12px;
    cursor: pointer;
    color: var(--text-dim);
  }
  .error {
    color: var(--danger);
    font-size: 12px;
    margin-bottom: 8px;
  }
  .empty {
    color: var(--muted);
    font-size: 12px;
  }
  .session-list {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .session-list li button {
    width: 100%;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    padding: 8px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    cursor: pointer;
    text-align: left;
    font-size: 12px;
    color: var(--text);
  }
  .session-list li button:hover {
    background: var(--surface-2);
  }
  .session-list li.active button {
    border-color: var(--accent);
    background: var(--surface-2);
  }
  .session-id {
    font-family: "Geist Mono", "Fira Code", monospace;
    font-weight: 600;
  }
  .session-tool {
    color: var(--text-dim);
  }
  .session-status {
    font-size: 11px;
    padding: 2px 6px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--text-dim);
  }
  .session-status[data-status="running"] {
    color: color-mix(in srgb, var(--success) 82%, var(--text));
  }
  .session-status[data-status="awaiting_approval"] {
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
  }
  .session-time {
    margin-left: auto;
    color: var(--muted);
    font-size: 11px;
  }
</style>
