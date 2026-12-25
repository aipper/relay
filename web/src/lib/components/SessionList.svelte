<script lang="ts">
  import { tick } from "svelte";
  import SessionSelector from "../SessionSelector.svelte";
  import ToolsPanel from "./ToolsPanel.svelte";

  export let authenticated: boolean = false;
  export let selectedRunId: string = "";
  export let sessionSearch: string = "";
  export let apiBaseUrl: string = "";

  export let projectGroups: any[] = [];
  export let projectsLoading: boolean = false;
  export let projectsError: string = "";
  export let selectedProjectId: string = "";
  export let selectedProjectName: string = "";
  export let projectCollapsed: Record<string, boolean> = {};
  export let projectBusyById: Record<string, boolean | undefined> = {};
  export let projectErrorById: Record<string, string | undefined> = {};

  export let statusLabel: (r: any) => any = () => ({ kind: "", label: "" });
  export let sessionTitle: (r: any) => string = () => "";
  export let formatRelativeTime: (ts: string | null) => string = () => "";
  export let isMobile: boolean = false;
  export let status: string = "";

  export let onSelectSession: (id: string) => void = () => {};
  export let onRefresh: () => Promise<void> = async () => {};
  export let onSessionSelect: (e: CustomEvent<string>) => void = () => {};
  export let deadSessionByRun: Record<string, { reason: string }> = {};
  export let deadReasonText: (reason: string) => string = () => "";
  export let onStopSession: (runId: string) => void = () => {};

  export let onSelectProjectFilter: (projectId: string) => void = () => {};
  export let onClearProjectFilter: () => void = () => {};
  export let onToggleProjectGroup: (projectId: string) => void = () => {};
  export let onRefreshProjects: () => void = () => {};
  export let onNewSessionInProject: (projectId: string) => void = () => {};
  export let onRenameProject: (projectId: string, name: string) => Promise<{ ok: boolean; error?: string }> = async () => ({ ok: true });
  export let onArchiveProject: (projectId: string, archived: boolean) => Promise<{ ok: boolean; error?: string }> = async () => ({ ok: true });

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

  function canStop(r: any): boolean {
    return r.status === "running" || r.status === "awaiting_approval" || r.status === "awaiting_input";
  }

  let rowMenu: { run: any; x: number; y: number; mobile: boolean } | null = null;
  let rowMenuTrigger: HTMLElement | null = null;
  let projectMenu: { group: any; x: number; y: number; mobile: boolean } | null = null;
  let projectMenuTrigger: HTMLElement | null = null;

  let renameProjectId = "";
  let renameProjectName = "";
  let renameProjectBusy = false;
  let renameProjectError = "";
  let renameInputEl: HTMLInputElement | null = null;

  function menuIsMobile(): boolean {
    return isMobile || (typeof window !== "undefined" && window.matchMedia("(max-width: 640px)").matches);
  }

  function openRowMenu(r: any, ev: MouseEvent) {
    ev.preventDefault();
    ev.stopPropagation();
    if (projectMenu) { projectMenu = null; projectMenuTrigger = null; }
    const el = ev.currentTarget as HTMLElement | null;
    const rect = el?.getBoundingClientRect();
    const mobile = menuIsMobile();
    const rawX = ev.clientX || (rect ? rect.right - 8 : 8);
    const rawY = ev.clientY || (rect ? rect.bottom + 6 : 8);
    const maxX = typeof window !== "undefined" ? window.innerWidth - 180 : rawX;
    const maxY = typeof window !== "undefined" ? window.innerHeight - 190 : rawY;
    rowMenuTrigger = el;
    rowMenu = {
      run: r,
      mobile,
      x: Math.max(8, Math.min(rawX, maxX)),
      y: Math.max(8, Math.min(rawY, maxY)),
    };
  }

  function closeMenu(restoreFocus = true) {
    rowMenu = null;
    const el = rowMenuTrigger;
    rowMenuTrigger = null;
    if (restoreFocus && el && typeof document !== "undefined" && document.contains(el)) el.focus();
  }

  function openProjectMenu(group: any, ev: MouseEvent) {
    ev.preventDefault();
    ev.stopPropagation();
    if (!group?.project) return;
    if (rowMenu) { rowMenu = null; rowMenuTrigger = null; }
    const el = ev.currentTarget as HTMLElement | null;
    const rect = el?.getBoundingClientRect();
    const mobile = menuIsMobile();
    const rawX = ev.clientX || (rect ? rect.right - 8 : 8);
    const rawY = ev.clientY || (rect ? rect.bottom + 6 : 8);
    const maxX = typeof window !== "undefined" ? window.innerWidth - 200 : rawX;
    const maxY = typeof window !== "undefined" ? window.innerHeight - 230 : rawY;
    projectMenuTrigger = el;
    projectMenu = {
      group,
      mobile,
      x: Math.max(8, Math.min(rawX, maxX)),
      y: Math.max(8, Math.min(rawY, maxY)),
    };
  }

  function closeProjectMenu(restoreFocus = true) {
    projectMenu = null;
    const el = projectMenuTrigger;
    projectMenuTrigger = null;
    if (restoreFocus && el && typeof document !== "undefined" && document.contains(el)) el.focus();
  }

  function handleMenuKeydown(ev: KeyboardEvent) {
    if (ev.key === "Escape") {
      ev.preventDefault();
      closeMenu();
    }
  }

  function handleProjectMenuKeydown(ev: KeyboardEvent) {
    if (ev.key === "Escape") {
      ev.preventDefault();
      ev.stopPropagation();
      closeProjectMenu();
    }
  }

  function focusFirst(node: HTMLElement) {
    void tick().then(() => {
      const mobileCancel = node.classList.contains("sheet")
        ? node.querySelector<HTMLElement>(".sl-menu-cancel")
        : null;
      const firstItem = node.querySelector<HTMLElement>(".sl-menu-item:not([disabled])");
      const target = mobileCancel ?? firstItem ?? node;
      target.focus();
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
    onStopSession(r.current_run_id || r.latest_run_id || r.id);
  }

  function handleSelectorSelect(e: CustomEvent<string>) {
    showSessionSelector = false;
    onSessionSelect(e);
  }

  function projectMenuBusy(): boolean {
    const project = projectMenu?.group?.project;
    return Boolean(project && projectBusyById[project.id]);
  }

  function projectMenuNewSession() {
    const project = projectMenu?.group?.project;
    if (!project || projectMenuBusy()) return;
    closeProjectMenu();
    onNewSessionInProject(project.id);
  }

  function projectMenuRename() {
    const project = projectMenu?.group?.project;
    if (!project || projectMenuBusy()) return;
    closeProjectMenu();
    void beginRenameProject(project);
  }

  async function projectMenuArchive() {
    const project = projectMenu?.group?.project;
    if (!project || projectMenuBusy()) return;
    const nextArchived = !project.archived_at;
    closeProjectMenu();
    await onArchiveProject(project.id, nextArchived);
  }

  async function beginRenameProject(project: any) {
    renameProjectId = project.id;
    renameProjectName = project.name || "";
    renameProjectError = "";
    await tick();
    if (renameInputEl) {
      renameInputEl.focus();
      renameInputEl.select();
    }
  }

  async function submitRenameProject() {
    const id = renameProjectId;
    if (!id || renameProjectBusy) return;
    const wanted = renameProjectName.trim();
    if (!wanted) {
      renameProjectError = "项目名称不能为空";
      return;
    }
    renameProjectBusy = true;
    renameProjectError = "";
    try {
      const result = await onRenameProject(id, wanted);
      if (result.ok) {
        renameProjectId = "";
        renameProjectName = "";
        renameProjectError = "";
        await tick();
      } else {
        renameProjectError = result.error || "重命名失败";
      }
    } catch (e) {
      renameProjectError = e instanceof Error ? e.message : String(e);
    } finally {
      renameProjectBusy = false;
    }
  }

  function cancelRenameProject() {
    if (renameProjectBusy) return;
    renameProjectId = "";
    renameProjectName = "";
    renameProjectError = "";
  }

  function handleRenameKeydown(ev: KeyboardEvent) {
    if (ev.key === "Escape") {
      ev.preventDefault();
      ev.stopPropagation();
      cancelRenameProject();
    }
  }
</script>

<div class="sl-root">

  <div class="sl-head-row">
    <div class="sl-tabs" role="tablist" aria-label="侧栏视图">
      <button
        class="sl-tab"
        class:active={activeTab === "sessions"}
        role="tab"
        aria-selected={activeTab === "sessions"}
        data-testid="sidebar-tab-sessions"
        on:click={() => setTab("sessions")}
        type="button"
      >会话</button>
      <button
        class="sl-tab"
        class:active={activeTab === "files"}
        role="tab"
        aria-selected={activeTab === "files"}
        data-testid="sidebar-tab-files"
        on:click={() => setTab("files")}
        type="button"
      >文件</button>
    </div>
    <button
      class="sl-new-compact"
      type="button"
      aria-label="+ New Session"
      aria-expanded={showSessionSelector}
      title={showSessionSelector ? "关闭会话选择" : "新建会话"}
      on:click={() => { showSessionSelector = !showSessionSelector; }}
      disabled={!authenticated}
    >{showSessionSelector ? "×" : "+"}</button>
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
      <span class="sl-search-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="11" cy="11" r="7"/>
          <path d="m20 20-3.5-3.5"/>
        </svg>
      </span>
      <input type="search" bind:value={sessionSearch} placeholder="搜索会话（标题 / 项目 / host）" aria-label="搜索会话" />
    </div>

    {#if showSessionSelector}
      <SessionSelector
        {authenticated}
        baseUrl={apiBaseUrl}
        currentSessionId={selectedRunId}
        on:select={handleSelectorSelect}
      />
    {/if}

    {#snippet sessionCard(r, hostLabel)}
      {@const deadReason = deadSessionByRun[r.id]?.reason}
      {@const st = deadReason ? { label: deadReasonText(deadReason), kind: "stale", state: "ended" } : statusLabel(r)}
      {@const title = sessionTitle(r)}
      {@const menuOpen = rowMenu?.run?.id === r.id}
      <div class="sl-row-wrap" class:selected={selectedRunId === r.id} class:menu-open={menuOpen}>
        <button
          class="sl-row"
          class:selected={selectedRunId === r.id}
          data-stale={r.status === "stale" || deadReason ? "1" : "0"}
          data-thread-id={r.thread_id ?? r.id}
          type="button"
          on:click={() => onSelectSession(r.id)}
          on:contextmenu={(e) => openRowMenu(r, e)}
        >
          <span class="sl-title">{title || r.tool || r.id}</span>
          <span class="run-state" data-state={st.state ?? st.kind ?? "ended"}><span class="run-state-label">{st.label}</span></span>
          <span class="sl-meta">
            <span class="sl-meta-host">{hostLabel}</span>
            <span class="sl-meta-sep" aria-hidden="true">·</span>
            <span class="sl-meta-tool">{r.tool || "tool"}</span>
            <span class="sl-meta-sep" aria-hidden="true">·</span>
            <span class="sl-meta-time">{formatRelativeTime(r.last_active_at ?? r.started_at)}</span>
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
      {#if projectsError}
        <div class="sl-projects-error" role="alert">
          <span>项目列表加载失败：{projectsError}</span>
          <button type="button" class="sl-retry" on:click={onRefreshProjects}>重试</button>
        </div>
      {/if}

      {#if selectedProjectId && selectedProjectName}
        <div class="sl-filter-note">
          <span>仅显示项目：<strong>{selectedProjectName}</strong></span>
          <button type="button" class="sl-clear-filter" on:click={onClearProjectFilter}>显示全部</button>
        </div>
      {/if}

      {#if projectGroups.length === 0}
        {#if projectsLoading}
          <div class="sl-projects-loading" aria-busy="true">正在加载项目…</div>
        {:else if !projectsError}
          <div class="sl-empty">
            <p>{sessionSearch.trim() || selectedProjectId ? "没有匹配的会话" : "暂无会话"}</p>
            {#if selectedProjectId}
              <button type="button" class="sl-clear-filter" on:click={onClearProjectFilter}>显示全部项目</button>
            {/if}
          </div>
        {/if}
      {/if}

      {#each projectGroups as g (g.project_id)}
        {@const collapsed = Boolean(projectCollapsed[g.project_id])}
        {@const project = g.project}
        {@const isRenaming = Boolean(project && renameProjectId === project.id)}
        <section
          class="sl-group sl-project-group"
          class:selected-project={project && selectedProjectId === project.id}
          class:archived-project={g.archived}
          data-project-id={g.project_id}
        >
          <div class="sl-project-head">
            <button
              class="sl-collapse-btn"
              type="button"
              aria-label={collapsed ? `展开项目 ${g.name}` : `折叠项目 ${g.name}`}
              aria-expanded={!collapsed}
              on:click={() => onToggleProjectGroup(g.project_id)}
            >
              <span class="sl-chevron" aria-hidden="true">{collapsed ? "▸" : "▾"}</span>
            </button>

            {#if isRenaming && project}
              <form class="sl-rename-form" on:submit|preventDefault={submitRenameProject}>
                <input
                  class="sl-rename-input"
                  bind:this={renameInputEl}
                  bind:value={renameProjectName}
                  aria-label="项目名称"
                  maxlength="200"
                  disabled={renameProjectBusy}
                  on:keydown={handleRenameKeydown}
                />
                <button class="sl-rename-save" type="submit" disabled={renameProjectBusy}>{renameProjectBusy ? "保存中" : "保存"}</button>
                <button class="sl-rename-cancel" type="button" on:click={cancelRenameProject} disabled={renameProjectBusy}>取消</button>
              </form>
            {:else if project}
              <button
                class="sl-project-select"
                class:active={selectedProjectId === project.id}
                type="button"
                aria-pressed={selectedProjectId === project.id}
                title={project.root_path}
                on:click={() => onSelectProjectFilter(project.id)}
              >
                <span class="sl-project-name">{project.name || project.root_path}</span>
                <span class="sl-host-badge">{g.host_label}</span>
                {#if g.archived}
                  <span class="sl-archived-badge">已归档</span>
                {/if}
              </button>
            {:else}
              <span class="sl-project-static">
                <span class="sl-project-name">{g.name}</span>
                <span class="sl-host-badge">{g.host_label}</span>
              </span>
            {/if}

            <span class="sl-count">{g.sessions.length}</span>
            {#if g.counts.running > 0}
              <span class="sl-badge-run" title="运行中">{g.counts.running}</span>
            {/if}
            {#if g.counts.pending > 0}
              <span class="sl-badge-wait" title="待审批/待输入">{g.counts.pending}</span>
            {/if}
            {#if project && !isRenaming}
              <button
                class="sl-project-more"
                type="button"
                aria-label={`项目操作 ${project.name}`}
                aria-haspopup="menu"
                aria-expanded={projectMenu?.group?.project_id === g.project_id}
                on:click={(e) => openProjectMenu(g, e)}
              >⋯</button>
            {/if}
          </div>

          {#if isRenaming && renameProjectError}
            <div class="sl-project-error" role="alert">{renameProjectError}</div>
          {:else if project && projectErrorById[project.id]}
            <div class="sl-project-error" role="alert">{projectErrorById[project.id]}</div>
          {/if}

          {#if !collapsed}
            <div class="sl-rows">
              {#each g.sessions as r (r.id)}
                {@render sessionCard(r, g.host_label)}
              {/each}
            </div>
          {/if}
        </section>
      {/each}
    </div>

  {/if}
</div>

{#if rowMenu}
  <div class="sl-menu-overlay" role="presentation" on:click={() => closeMenu()} on:contextmenu={(e) => { e.preventDefault(); closeMenu(); }}></div>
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
      <button class="sl-menu-item sl-menu-cancel" type="button" on:click={() => closeMenu()}>Cancel</button>
    {/if}
  </div>
{/if}

{#if projectMenu}
  <div class="sl-menu-overlay" role="presentation" on:click={() => closeProjectMenu()} on:contextmenu={(e) => { e.preventDefault(); closeProjectMenu(); }}></div>
  <div
    class="sl-menu sl-project-menu"
    class:sheet={projectMenu.mobile}
    role={projectMenu.mobile ? "dialog" : "menu"}
    aria-modal={projectMenu.mobile ? "true" : undefined}
    aria-label="项目操作"
    tabindex="-1"
    style={projectMenu.mobile ? "" : `left:${projectMenu.x}px; top:${projectMenu.y}px`}
    use:focusFirst
    on:keydown={handleProjectMenuKeydown}
  >
    <div class="sl-menu-title">{projectMenu.group.project ? projectMenu.group.project.name : projectMenu.group.name}</div>
    <button
      class="sl-menu-item"
      type="button"
      role="menuitem"
      disabled={projectMenu.group.archived || projectMenuBusy()}
      on:click={projectMenuNewSession}
    >在此项目新建会话</button>
    <button
      class="sl-menu-item"
      type="button"
      role="menuitem"
      disabled={projectMenuBusy()}
      on:click={projectMenuRename}
    >重命名</button>
    <button
      class="sl-menu-item"
      type="button"
      role="menuitem"
      disabled={projectMenuBusy()}
      on:click={() => void projectMenuArchive()}
    >{projectMenu.group.archived ? "取消归档" : "归档"}</button>
    {#if projectMenu.mobile}
      <button class="sl-menu-item sl-menu-cancel" type="button" on:click={() => closeProjectMenu()}>Cancel</button>
    {/if}
  </div>
{/if}
<style>
  .sl-root {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: transparent;
    color: var(--text);
    overflow: hidden;
    box-sizing: border-box;
  }


  .sl-head-row {
    flex: 0 0 auto;
    display: flex;
    align-items: stretch;
    gap: var(--s-1);
    min-width: 0;
  }

  .sl-tabs {
    flex: 1 1 auto;
    min-width: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 3px;
    padding: 3px;
    border-radius: 11px;
    border: 1px solid var(--border);
    background: var(--surface-2);
  }

  .sl-new-compact {
    flex: 0 0 auto;
    width: 44px;
    border: none;
    border-radius: 11px;
    background: var(--accent);
    color: #fff;
    font-size: 18px;
    font-weight: 600;
    line-height: 1;
    cursor: pointer;
    box-shadow: 0 1px 2px color-mix(in srgb, var(--text) 14%, transparent);
  }

  .sl-new-compact:hover:not(:disabled) {
    filter: brightness(1.08);
  }

  .sl-new-compact:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .sl-tab {
    height: 34px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text-dim);
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
  }

  .sl-tab:hover {
    color: var(--text);
  }

  .sl-tab.active {
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 1px 2px color-mix(in srgb, var(--text) 10%, transparent);
  }

  .sl-search {
    display: flex;
    align-items: center;
    gap: 8px;
    background: color-mix(in srgb, var(--surface-2) 55%, var(--surface));
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 8px 11px;
  }

  .sl-search:focus-within {
    background: var(--surface);
    border-color: color-mix(in srgb, var(--accent) 55%, var(--border));
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .sl-search-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-dim);
    flex: 0 0 auto;
  }

  .sl-search-icon svg {
    display: block;
  }

  .sl-search input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    color: var(--text);
    font-size: 14px;
  }

  .sl-search input::placeholder {
    color: var(--text-dim);
  }

  .sl-groups {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding-bottom: 0;
  }

  .sl-project-head {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    padding: 0;
  }

  .sl-project-select {
    flex: 1 1 auto;
    min-width: 0;
    min-height: 28px;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 6px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: var(--text);
    cursor: pointer;
    text-align: left;
  }

  .sl-project-select:hover {
    background: var(--surface-2);
  }

  .sl-project-select.active {
    border-color: color-mix(in srgb, var(--accent) 35%, transparent);
    background: var(--surface-2);
  }

  .sl-project-select.active .sl-project-name {
    color: color-mix(in srgb, var(--accent) 55%, var(--text));
  }

  .sl-project-static {
    flex: 1 1 auto;
    min-width: 0;
    min-height: 28px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 6px;
  }

  .sl-project-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
    font-size: 12px;
    font-weight: 650;
    letter-spacing: 0.01em;
  }

  .sl-host-badge {
    flex: 0 1 auto;
    min-width: 0;
    max-width: 110px;
    padding: 0;
    border-radius: 0;
    border: 0;
    background: transparent;
    color: var(--text-dim);
    font-size: 12px;
    font-weight: 500;
    line-height: 1.5;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sl-archived-badge {
    flex: 0 0 auto;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--warning) 30%, transparent);
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    font-size: 12px;
    font-weight: 600;
    line-height: 1.5;
    white-space: nowrap;
  }

  .sl-project-group.archived-project .sl-project-select {
    opacity: 0.8;
  }

  .sl-count {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 20px;
    font-size: 12px;
    font-weight: 700;
    color: var(--text-dim);
    background: var(--surface-2);
    border: 1px solid transparent;
    border-radius: 999px;
    padding: 0 6px;
    min-width: 22px;
    box-sizing: border-box;
    text-align: center;
  }

  .sl-badge-run,
  .sl-badge-wait {
    font-size: 12px;
    font-weight: 800;
    border-radius: 999px;
    padding: 1px 6px;
    min-width: 18px;
    text-align: center;
    line-height: 1.5;
  }

  .sl-badge-run {
    color: color-mix(in srgb, var(--success) 82%, var(--text));
    background: color-mix(in srgb, var(--success) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--success) 30%, transparent);
  }

  .sl-badge-wait {
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 30%, transparent);
  }

  .sl-collapse-btn {
    flex: 0 0 auto;
    width: 24px;
    height: 28px;
    padding: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
  }

  .sl-collapse-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .sl-chevron {
    font-size: 12px;
    line-height: 1;
  }

  .sl-project-more {
    flex: 0 0 auto;
    width: 28px;
    height: 28px;
    padding: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: var(--text-dim);
    font-size: 15px;
    line-height: 1;
    cursor: pointer;
    opacity: 0.7;
    transition: opacity var(--t-fast, 120ms) ease;
  }

  .sl-project-head:hover .sl-project-more,
  .sl-project-more:focus-visible {
    opacity: 1;
  }

  .sl-project-more:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--border);
    background: var(--surface-2);
  }

  .sl-project-more:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .sl-rename-form {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .sl-rename-input {
    flex: 1 1 auto;
    min-width: 0;
    height: 32px;
    box-sizing: border-box;
    padding: 0 8px;
    border-radius: 8px;
    border: 1px solid var(--accent);
    background: var(--bg-input);
    color: var(--text);
    font-size: 13px;
    outline: none;
  }

  .sl-rename-save,
  .sl-rename-cancel {
    flex: 0 0 auto;
    height: 32px;
    padding: 0 10px;
    box-sizing: border-box;
    border-radius: 8px;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }

  .sl-rename-save {
    border: none;
    background: var(--accent);
    color: #fff;
  }

  .sl-rename-save:hover:not(:disabled) {
    background: var(--accent-bright);
  }

  .sl-rename-cancel {
    border: 1px solid var(--border);
    background: transparent;
    color: var(--text-dim);
  }

  .sl-rename-cancel:hover:not(:disabled) {
    color: var(--text);
    background: var(--surface-2);
  }

  .sl-rename-save:disabled,
  .sl-rename-cancel:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .sl-projects-error {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
    font-size: 12px;
    line-height: 1.4;
  }

  .sl-project-error {
    margin: 2px 0 4px 28px;
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
    font-size: 12px;
    line-height: 1.4;
  }

  .sl-filter-note {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 2px 4px;
    color: var(--text-dim);
    font-size: 12px;
  }

  .sl-filter-note strong {
    color: var(--text);
    font-weight: 600;
  }

  .sl-retry,
  .sl-clear-filter {
    flex: 0 0 auto;
    min-height: 32px;
    padding: 0 10px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }

  .sl-retry:hover,
  .sl-clear-filter:hover {
    border-color: var(--accent);
    color: color-mix(in srgb, var(--accent) 55%, var(--text));
  }

  .sl-projects-loading {
    min-height: 48px;
    display: flex;
    align-items: center;
    color: var(--text-dim);
    font-size: 12px;
  }

  .sl-empty {
    min-height: 120px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 16px;
    border: 1px dashed var(--border);
    border-radius: 12px;
    color: var(--text-dim);
    text-align: center;
  }

  .sl-empty p {
    margin: 0;
    font-size: 14px;
  }

  .sl-rows {
    display: flex;
    flex-direction: column;
    gap: 0;
    margin-top: 2px;
  }


  .sl-row-wrap {
    position: relative;
    display: flex;
    align-items: center;
  }

  .sl-row {
    width: 100%;
    height: 56px;
    min-height: 56px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 8px;
    text-align: left;
    padding: 0 34px 0 12px;
    box-sizing: border-box;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--surface-2) 34%, var(--surface));
    cursor: pointer;
    min-width: 0;
  }

  .sl-row:hover {
    border-color: color-mix(in srgb, var(--accent) 42%, var(--border));
    background: color-mix(in srgb, var(--surface-2) 68%, var(--surface));
  }

  .sl-row.selected {
    border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
    background: var(--surface-2);
    box-shadow: inset 3px 0 0 var(--accent), 0 1px 2px color-mix(in srgb, var(--text) 5%, transparent);
  }

  .sl-row[data-stale="1"] {
    opacity: 0.55;
  }


  .sl-title {
    font-weight: 600;
    font-size: 14px;
    line-height: 1.3;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }

  .sl-meta {
    display: block;
    max-width: 170px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-dim);
    font-size: 12px;
    line-height: 1.45;
    font-variant-numeric: tabular-nums;
  }

  .sl-meta-sep {
    opacity: 0.7;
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
    opacity: 0.45;
    transition: opacity var(--t-fast, 120ms) ease;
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
    flex: 1 1 auto;
    min-height: 0;
    min-width: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding-bottom: var(--s-2);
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
    font-size: 12px;
    font-weight: 700;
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
    font-size: 14px;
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
    max-height: calc(100dvh - 24px);
    overflow-y: auto;
    overscroll-behavior: contain;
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
  .sl-collapse-btn:focus-visible,
  .sl-project-select:focus-visible,
  .sl-project-more:focus-visible,
  .sl-rename-input:focus-visible,
  .sl-rename-save:focus-visible,
  .sl-rename-cancel:focus-visible,
  .sl-retry:focus-visible,
  .sl-clear-filter:focus-visible,
  .sl-new-compact:focus-visible,
  .sl-search input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  @media (min-width: 641px) and (max-width: 1100px) {
    .sl-meta {
      max-width: 72px;
    }
    .sl-meta-host,
    .sl-meta-host + .sl-meta-sep,
    .sl-meta-tool + .sl-meta-sep,
    .sl-meta-time {
      display: none;
    }
  }

  @media (max-width: 640px) {
    .sl-search input {
      font-size: var(--fs-input);
    }

    .sl-tab {
      font-size: var(--fs-ui);
    }

    .sl-project-name {
      font-size: 12px;
    }

    .sl-title {
      font-size: var(--fs-ui);
    }

    .sl-meta {
      font-size: var(--fs-meta);
    }

    .sl-count {
      font-size: var(--fs-micro);
    }

    .sl-row {
      min-height: 44px;
    }

    .sl-more {
      opacity: 1;
    }

    .sl-collapse-btn {
      width: 36px;
      height: 44px;
    }

    .sl-project-select,
    .sl-project-static {
      min-height: 44px;
    }

    .sl-project-more {
      width: 44px;
      height: 44px;
      opacity: 1;
    }

    .sl-rename-input,
    .sl-rename-save,
    .sl-rename-cancel {
      height: 44px;
    }

    .sl-retry,
    .sl-clear-filter {
      min-height: 44px;
    }
  }

  /* Paper & Ink refinements (WEB-087) */
  .sl-root {
    gap: 12px;
  }

  .sl-head-row {
    align-items: center;
    gap: 8px;
  }

  .sl-tabs {
    gap: 14px;
    padding: 0;
    border: 0;
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    background: transparent;
  }

  .sl-tab {
    height: 36px;
    border-radius: 0;
    background: transparent;
    color: var(--text-dim);
    font-size: 14px;
    font-weight: 540;
    box-shadow: inset 0 -2px 0 transparent;
  }

  .sl-tab:hover {
    background: transparent;
    color: var(--text);
  }

  .sl-tab.active {
    background: transparent;
    color: var(--text);
    box-shadow: inset 0 -2px 0 var(--accent-bright);
  }

  .sl-new-compact {
    width: 36px;
    height: 36px;
    border: 0;
    border-radius: 8px;
    font-size: 18px;
    font-weight: 500;
    box-shadow: none;
  }

  .sl-new-compact:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 88%, #000);
    filter: none;
  }

  .sl-search {
    padding: 7px 10px;
    border-radius: 8px;
    background: transparent;
    border-color: var(--border);
  }

  .sl-search:focus-within {
    background: var(--surface);
    border-color: color-mix(in srgb, var(--accent) 55%, var(--border));
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .sl-search input {
    font-size: 14px;
  }

  .sl-groups {
    gap: 2px;
  }

  .sl-row-wrap {
    gap: 0;
  }

  .sl-row {
    height: 56px;
    min-height: 56px;
    grid-template-columns: minmax(0, max-content) auto minmax(0, 1fr);
    gap: 8px;
    padding: 0 30px 0 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    box-shadow: none;
  }

  .sl-row:hover {
    border: 0;
    background: color-mix(in srgb, var(--surface-2) 52%, transparent);
  }

  .sl-row.selected {
    border: 0;
    background: var(--surface);
    box-shadow: inset 2px 0 0 var(--accent-bright);
  }

  .sl-title {
    font-size: 14px;
    font-weight: 580;
    letter-spacing: -0.01em;
  }

  .sl-meta {
    max-width: none;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .sl-meta-host,
  .sl-meta-host + .sl-meta-sep {
    display: none;
  }

  .sl-more {
    right: 2px;
    width: 26px;
    height: 26px;
    border-radius: 6px;
    font-size: 14px;
    opacity: 0.4;
  }

  .sl-more:hover {
    border-color: transparent;
    background: var(--surface-2);
  }

  @media (min-width: 768px) and (max-width: 1023px) {
    .sl-project-head .sl-host-badge {
      display: none;
    }
  }

  @media (max-width: 767px) {
    .sl-row {
      padding-left: 10px;
    }

    .sl-tab {
      font-size: 14px;
    }

    .sl-title {
      font-size: 14px;
    }

    .sl-meta {
      font-size: 12px;
    }
  }

</style>
