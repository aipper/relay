<script lang="ts">
  import { relay } from "../stores/relay-store.svelte";
  import SessionList from "../components/SessionList.svelte";
  import TaskBoard from "../components/TaskBoard.svelte";
  import SessionDetail from "../components/SessionDetail.svelte";
  import HostDiagnostics from "../components/HostDiagnostics.svelte";

  let showHostDiag = $state(false);
  let showTaskBoard = $state(false);

  const isDetailOpen = $derived(Boolean(relay.selectedRunId));
  const mobileDetailOpen = $derived(Boolean(relay.isMobile && relay.selectedRunId));

  const activeRunCount = $derived(relay.runs.filter((r) => r.status === "running").length);
  const totalRunCount = $derived(relay.runs.length);
  const onlineHostCount = $derived(relay.hosts.filter((h) => h.online).length);
  const totalHostCount = $derived(relay.hosts.length);
  const pendingCount = $derived(relay.runs.filter((r) => r.status === "awaiting_approval" || r.status === "awaiting_input").length);
  const pendingRuns = $derived(
    relay.filteredRuns
      .filter((r) => r.status === "awaiting_approval" || r.status === "awaiting_input")
      .slice()
      .sort((a, b) => (Date.parse(b.last_active_at ?? b.started_at ?? "") || 0) - (Date.parse(a.last_active_at ?? a.started_at ?? "") || 0)),
  );

  function handleSessionSelect(e: CustomEvent<string>) {
    relay.selectSession(e.detail);
  }

  function handleBack() {
    relay.selectedRunId = "";
    relay.selectedThreadId = "";
    relay.selectedThreadDetail = null;
  }

  async function refreshAll() {
    await Promise.all([relay.refreshHosts(), relay.refreshRuns(), relay.refreshProjects()]);
  }

  function handleStopSession(runId: string) {
    void relay.selectSession(runId).then(() => { relay.stopConfirmOpen = true; });
  }
</script>

{#snippet statsCards()}
  <div class="stat-cards" role="status" aria-label="会话统计">
    <div class="stat-card">
      <span class="stat-card-label">总会话</span>
      <span class="stat-card-value">{totalRunCount}</span>
    </div>
    <div class="stat-card" data-kind="active">
      <span class="stat-card-label">活跃</span>
      <span class="stat-card-value">{activeRunCount}</span>
    </div>
    <div class="stat-card" data-kind="online">
      <span class="stat-card-label">在线主机</span>
      <span class="stat-card-value">{onlineHostCount}<span class="stat-card-sub">/{totalHostCount}</span></span>
    </div>
    <div class="stat-card" data-kind="pending">
      <span class="stat-card-label">待处理</span>
      <span class="stat-card-value">{pendingCount}</span>
    </div>
  </div>
{/snippet}

{#snippet toolsBar()}
  <div class="tools-bar">
    <button class="icon-btn" class:active={showHostDiag} onclick={() => showHostDiag = !showHostDiag}>
      <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="2" y="3" width="20" height="14" rx="2" ry="2"/>
        <line x1="8" y1="21" x2="16" y2="21"/>
        <line x1="12" y1="17" x2="12" y2="21"/>
      </svg>
      主机诊断
    </button>
    <button class="icon-btn" class:active={showTaskBoard} onclick={() => showTaskBoard = !showTaskBoard} title="切换看板/列表视图">
      <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="3" y="3" width="7" height="7" rx="1"/>
        <rect x="14" y="3" width="7" height="7" rx="1"/>
        <rect x="3" y="14" width="7" height="7" rx="1"/>
        <rect x="14" y="14" width="7" height="7" rx="1"/>
      </svg>
      看板
    </button>
  </div>
{/snippet}

<div class="sessions-page">
  {#if !mobileDetailOpen && relay.isMobile}
    <div class="mobile-overview-chrome">
      {@render statsCards()}
      {@render toolsBar()}
    </div>
  {/if}

  {#if showHostDiag && !relay.selectedRunId && !mobileDetailOpen}
    <div class="diagnostics-panel">
      <HostDiagnostics
        hosts={relay.hosts}
        bind:hostDiagHostId={relay.hostDiagHostId}
        hostDiagError={relay.hostDiagError}
        hostInfo={relay.hostInfo}
        hostDoctor={relay.hostDoctor}
        hostCapabilities={relay.hostCapabilities}
        hostLogs={relay.hostLogs}
        bind:hostLogsLines={relay.hostLogsLines}
        bind:hostLogsMaxBytes={relay.hostLogsMaxBytes}
        status={relay.status}
        authenticated={relay.authenticated}
        onRefreshHosts={() => relay.refreshHosts()}
        onFetchHostInfo={() => relay.fetchHostInfo()}
        onFetchHostDoctor={() => relay.fetchHostDoctor()}
        onFetchHostCapabilities={() => relay.fetchHostCapabilities()}
        onFetchHostLogs={() => relay.fetchHostLogs()}
      />
    </div>
  {/if}

  <div
    class="sessions-layout"
    class:mobile-detail-open={mobileDetailOpen}
    class:detail-open={isDetailOpen}
    class:sidebar-right={relay.sidebarSide === "right"}
  >
    <div class="sessions-sidebar" class:hidden={mobileDetailOpen}>
      {#if showTaskBoard}
        <TaskBoard
          selectedRunId={relay.selectedRunId}
          runGroups={relay.runGroups}
          apiBaseUrl={relay.apiBaseUrl}
          formatRelativeTime={relay.formatRelativeTime}
          statusLabel={relay.statusLabel}
          sessionTitle={relay.sessionTitle}
          onSelectSession={(id) => relay.selectSession(id)}
        />
      {:else}
        <SessionList
          authenticated={relay.authenticated}
          selectedRunId={relay.selectedRunId}
          bind:sessionSearch={relay.sessionSearch}
          apiBaseUrl={relay.apiBaseUrl}
          projectGroups={relay.projectGroups}
          projectsLoading={relay.projectsLoading}
          projectsError={relay.projectsError}
          selectedProjectId={relay.selectedProjectId}
          selectedProjectName={relay.selectedProject?.name ?? ""}
          projectCollapsed={relay.projectCollapsed}
          projectBusyById={relay.projectBusyById}
          projectErrorById={relay.projectErrorById}
          statusLabel={relay.statusLabel}
          deadSessionByRun={relay.deadSessionByRun}
          deadReasonText={(reason: string) => relay.deadReasonText(reason as "unknown_run" | "stale_run")}
          sessionTitle={relay.sessionTitle}
          formatRelativeTime={relay.formatRelativeTime}
          isMobile={relay.isMobile}
          status={relay.status}
          onSelectSession={(id) => relay.selectSession(id)}
          onRefresh={refreshAll}
          onSessionSelect={handleSessionSelect}
          onStopSession={handleStopSession}
          onSelectProjectFilter={(projectId: string) => relay.selectProjectFilter(projectId)}
          onClearProjectFilter={() => relay.clearProjectFilter()}
          onToggleProjectGroup={(projectId: string) => relay.toggleProjectGroup(projectId)}
          onRefreshProjects={() => relay.refreshProjects()}
          onNewSessionInProject={(projectId: string) => relay.prepareNewSessionInProject(projectId)}
          onRenameProject={(projectId: string, name: string) => relay.renameProject(projectId, name)}
          onArchiveProject={(projectId: string, archived: boolean) => relay.archiveProject(projectId, archived)}
          bind:filePath={relay.filePath}
          fileContent={relay.fileContent}
          fileError={relay.fileError}
          bind:searchQuery={relay.searchQuery}
          searchMatches={relay.searchMatches}
          searchTruncated={relay.searchTruncated}
          searchError={relay.searchError}
          bind:gitDiffPath={relay.gitDiffPath}
          gitStatus={relay.gitStatus}
          gitDiff={relay.gitDiff}
          gitError={relay.gitError}
          onFetchFile={() => relay.fetchFile()}
          onSearchFiles={() => relay.searchFiles()}
          onFetchGitStatus={() => relay.fetchGitStatus()}
          onFetchGitDiff={() => relay.fetchGitDiff()}
        />
      {/if}
    </div>

    <div class="sessions-main" class:detail-active={Boolean(relay.selectedRunId)} class:hidden={!isDetailOpen && relay.isMobile}>
      {#if relay.selectedRunId}
        <div class="detail-view">
          <SessionDetail
            selectedRun={relay.selectedRun}
            selectedRunId={relay.selectedRunId}
            selectedThreadId={relay.selectedThreadId}
            selectedThreadTitle={relay.selectedThread?.title ?? ""}
            contextRunId={relay.selectedThreadContext.runId}
            contextSnapshot={relay.selectedThreadContext.snapshot}
            contextFallbackReason={relay.selectedThreadContext.fallbackReason}
            hasActiveRun={relay.selectedThreadHasActiveRun}
            resumeState={relay.selectedThreadResumeState}
            threadInputBusy={relay.threadInputBusy}
            threadInputError={relay.threadInputError}
            threadClearBusy={relay.threadClearBusy}
            threadForkBusy={relay.threadForkBusy}
            threadActionError={relay.threadActionError}
            errorSummary={relay.selectedErrorSummary}
            onClearThread={() => relay.clearThread()}
            onForkThread={() => relay.forkThread()}
            isMobile={relay.isMobile}
            authenticated={relay.authenticated}
            status={relay.status}
            sessionDetailTab={relay.sessionDetailTab}
            statusLabel={relay.statusLabel}
            hostsById={relay.hostsById}
            hostOpencodeModels={relay.selectedHostOpencodeModels}
            hostOpencodeDefaultModel={relay.selectedHostOpencodeDefaultModel}
            hostOpencodeModelsError={relay.selectedHostOpencodeModelsError}
            modelSwitchBusy={relay.selectedHostModelSwitchBusy}
            modelSwitchError={relay.selectedHostModelSwitchError}
            onSelectHostModel={(model: string) => { const hostId = relay.selectedRun?.host_id ?? ""; if (hostId) void relay.setHostDefaultModel(hostId, model, relay.selectedRun?.tool ?? "opencode"); }}
            sessionTitle={relay.sessionTitle}
            formatRelativeTime={relay.formatRelativeTime}
            bind:filePath={relay.filePath}
            fileContent={relay.fileContent}
            fileError={relay.fileError}
            bind:searchQuery={relay.searchQuery}
            searchMatches={relay.searchMatches}
            searchTruncated={relay.searchTruncated}
            searchError={relay.searchError}
            bind:gitDiffPath={relay.gitDiffPath}
            gitStatus={relay.gitStatus}
            gitDiff={relay.gitDiff}
            gitError={relay.gitError}
            onFetchFile={() => relay.fetchFile()}
            onSearchFiles={() => relay.searchFiles()}
            onFetchGitStatus={() => relay.fetchGitStatus()}
            onFetchGitDiff={() => relay.fetchGitDiff()}
            selectedAwaiting={relay.selectedAwaiting}
            approvalForSession={relay.approvalForSession}
            bind:approvalAnswersJson={relay.approvalAnswersJson}
            awaitingIsApproval={relay.awaitingIsApproval}
            awaitingIsPrompt={relay.awaitingIsPrompt}
            awaitingWantsYesNo={relay.awaitingWantsYesNo}
            uiBlocks={relay.uiBlocks}
            renderMarkdownBasic={relay.renderMarkdownBasic}
            formatAbsTime={relay.formatAbsTime}
            copyText={relay.copyText}
            selectedOutput={relay.selectedOutput}
            tailLines={relay.tailLines}
            hasOlderMessages={relay.selectedHasOlderMessages}
            loadingEarlierMessages={relay.selectedLoadingEarlierMessages}
            onLoadEarlierMessages={() => relay.selectedRunId && relay.loadEarlierMessages(relay.selectedRunId)}
            selectedRunReady={relay.selectedRunReady}
            outputAutoScroll={relay.outputAutoScroll}
            bind:outputSearchText={relay.outputSearchText}
            outputSearchMatches={relay.outputSearchMatches}
            outputSearchCursor={relay.outputSearchCursor}
            outputSearchActive={relay.outputSearchActive}
            outputHtml={relay.outputHtml}
            outputDisplayText={relay.outputDisplayText}
            outputIsAtBottom={relay.outputIsAtBottom}
            onBack={handleBack}
            onOpenApprovalModal={() => { relay.approvalModalShowArgs = false; relay.approvalModalOpen = true; }}
            onOpenStopConfirm={() => relay.stopConfirmOpen = true}
            onSendStop={(signal: string) => relay.sendStop(signal)}
            onSwitchToOutputTabAction={async () => {
              relay.sessionDetailTab = "output";
              if (relay.selectedRunId) {
                relay.subscribeToRun(relay.selectedRunId);
                await relay.loadMessages(relay.selectedRunId);
              }
            }}
            onSwitchToMessagesTab={() => {
              relay.sessionDetailTab = "messages";
              if (relay.selectedRunId) {
                relay.subscribeToRun(relay.selectedRunId);
                relay.loadMessages(relay.selectedRunId);
              }
            }}
            onRefreshMessages={() => relay.selectedRunId && relay.loadMessages(relay.selectedRunId)}
            onFocusOutputSearch={() => relay.focusOutputSearch()}
            onSendChatInput={(text: string) => relay.sendChatInput(text)}
            onOpenInputModal={(text: string) => relay.openInputModal(text)}
            onSendDecision={(d: string) => relay.sendDecision(d)}
            onSendAction={(a: string) => relay.sendActionDecision(a)}
            onToggleApprovalForSession={(v: boolean) => relay.approvalForSession = v}
            onToggleOutputAutoScroll={() => relay.toggleOutputAutoScroll()}
            onQueueStdin={(data: string) => relay.queueStdin(data)}
            onRunOutputSearch={() => relay.runOutputSearch()}
            onPrevOutputMatch={() => relay.prevOutputMatch()}
            onNextOutputMatch={() => relay.nextOutputMatch()}
            onClearOutputSearch={() => relay.clearOutputSearch()}
            onCopyOutput={() => relay.copyOutput()}
            onJumpToLatest={() => relay.jumpToLatest()}
            onResumeOutputAutoScroll={() => relay.resumeOutputAutoScroll()}
            onOutputScroll={(atBottom: boolean) => relay.handleOutputScroll(atBottom)}
            onSearchKeydown={(e: KeyboardEvent) => relay.handleOutputSearchKeydown(e)}
            onResumeSession={() => relay.bootstrap()}
            onRefreshSelectedSession={() => relay.refreshSelectedSession()}
            deadInfo={relay.selectedDeadInfo}
            deadText={relay.selectedDeadInfo ? relay.deadReasonText(relay.selectedDeadInfo.reason) : ""}
            isStale={relay.isSelectedRunStale}
            staleConfirmOpen={relay.staleConfirmOpen}
            deadRecreating={relay.deadRecreating}
            onRecreateDeadSession={() => relay.recreateDeadSession()}
            onCloseStaleConfirm={() => (relay.staleConfirmOpen = false)}
            onConfirmStaleSend={() => relay.confirmSendDespiteStale()}
            todos={relay.todos}
            todoText={relay.todoText}
            todoSuggestions={relay.selectedTodoSuggestions}
            structuredTodos={relay.selectedStructuredTodos}
            onAddTodo={(text: string) => { relay.addTodo(text); relay.todoText = ""; }}
            onToggleTodo={(id: string) => relay.toggleTodo(id)}
            onRemoveTodo={(id: string) => relay.removeTodo(id)}
          />
        </div>
      {:else if !relay.isMobile}
        <div class="overview-pane">
          {@render toolsBar()}
          {@render statsCards()}
          {#if pendingRuns.length > 0}
            <section class="pending-panel" aria-label="待你处理">
              <div class="overview-heading">
                <h2>待你处理</h2>
                <span class="overview-count">{pendingRuns.length}</span>
              </div>
              <div class="pending-list">
                {#each pendingRuns as r (r.id)}
                  {@const st = relay.statusLabel(r)}
                  {@const hostLabel = relay.hostDisplayName(relay.hostsById[r.host_id] ?? null, r.host_id)}
                  <button class="pending-item" type="button" onclick={() => relay.selectSession(r.id)}>
                    <span class="pending-main">
                      <span class="pending-title">{relay.sessionTitle(r) || r.tool || r.id}</span>
                      <span class="pending-meta">{hostLabel} · {r.tool} · {relay.formatRelativeTime(r.last_active_at ?? r.started_at)}</span>
                    </span>
                    <span class="run-state" data-state={st.state ?? "ended"}><span class="run-state-label">{st.label}</span></span>
                  </button>
                {/each}
              </div>
            </section>
          {/if}
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .sessions-page {
    flex: 1 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .mobile-overview-chrome {
    flex: 0 0 auto;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .stat-cards {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--s-3);
  }

  .stat-card {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    position: relative;
    overflow: hidden;
    padding: var(--s-3) var(--s-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--surface-2) 42%, var(--surface));
  }

  .stat-card::before {
    content: "";
    position: absolute;
    left: 0;
    top: 14px;
    bottom: 14px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: color-mix(in srgb, var(--text-dim) 34%, transparent);
  }

  .stat-card[data-kind="active"]::before { background: var(--accent); }
  .stat-card[data-kind="online"]::before { background: var(--success); }
  .stat-card[data-kind="pending"]::before { background: var(--warning); }

  .stat-card:hover {
    border-color: color-mix(in srgb, var(--accent) 28%, var(--border));
    background: color-mix(in srgb, var(--surface-2) 64%, var(--surface));
  }

  .stat-card-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-dim);
  }

  .stat-card-value {
    font-family: "Hanken Grotesk", "SF Pro Display", Inter, sans-serif;
    font-weight: 700;
    font-size: 26px;
    line-height: 1.1;
    letter-spacing: -0.02em;
    color: var(--text);
  }

  .stat-card-sub {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-dim);
  }

  .stat-card[data-kind="active"] .stat-card-value { color: color-mix(in srgb, var(--accent) 55%, var(--text)); }
  .stat-card[data-kind="online"] .stat-card-value { color: color-mix(in srgb, var(--success) 82%, var(--text)); }
  .stat-card[data-kind="pending"] .stat-card-value { color: color-mix(in srgb, var(--warning) 62%, var(--text)); }

  .mobile-overview-chrome .stat-cards {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-2);
  }

  .mobile-overview-chrome .stat-card {
    padding: var(--s-2) var(--s-3);
    gap: 2px;
  }

  .mobile-overview-chrome .stat-card-label {
    font-size: var(--fs-meta);
  }

  .mobile-overview-chrome .stat-card-value {
    font-size: var(--fs-metric);
    line-height: 1.15;
  }

  .mobile-overview-chrome .stat-card-sub {
    font-size: var(--fs-meta);
  }

  .mobile-overview-chrome .icon-btn {
    font-size: var(--fs-ui);
  }

  @media (max-width: 767px) {
    .overview-heading h2 {
      font-size: 15px;
    }

    .pending-title {
      font-size: 14px;
    }

    .pending-meta {
      font-size: var(--fs-meta);
    }
  }

  .tools-bar {
    flex: 0 0 auto;
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
  }

  .diagnostics-panel {
    flex: 0 1 auto;
    min-height: 0;
    max-height: 32vh;
    overflow-y: auto;
    padding: var(--s-3);
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    background: var(--bg-surface);
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
  }

  .icon-btn {
    background: color-mix(in srgb, var(--surface-2) 44%, var(--surface));
  }

  .icon-btn:hover, .icon-btn.active {
    border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
    background: color-mix(in srgb, var(--accent) 10%, var(--surface));
    color: color-mix(in srgb, var(--accent) 64%, var(--text));
  }

  .sessions-layout {
    flex: 1 1 auto;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    gap: var(--s-3);
    align-items: stretch;
    overflow: hidden;
  }

  .sessions-sidebar {
    min-width: 0;
    min-height: 0;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    overflow: hidden;
    overscroll-behavior: contain;
  }

  .sessions-sidebar > :global(.sl-root) {
    flex: 1 1 auto;
    min-height: 0;
    height: auto;
  }

  .sessions-main {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .sessions-main.detail-active {
    box-sizing: border-box;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
  }

  .detail-view {
    flex: 1 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .detail-view > :global(.chat-tab-layout) {
    flex: 1 1 auto;
    min-height: 0;
    height: 100%;
  }

  .overview-pane {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
    box-sizing: border-box;
    padding: var(--s-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
  }

  .overview-heading {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }

  .overview-heading h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
    letter-spacing: -0.01em;
    color: var(--text);
  }

  .overview-count {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 20px;
    padding: 1px 7px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--warning) 30%, transparent);
    background: color-mix(in srgb, var(--warning) 14%, transparent);
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    font-size: 11px;
    font-weight: 600;
  }

  .pending-panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .pending-list {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .pending-item {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    width: 100%;
    min-height: 56px;
    box-sizing: border-box;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--surface-2) 38%, var(--surface));
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }

  .pending-item:hover {
    border-color: color-mix(in srgb, var(--accent) 42%, var(--border));
    background: color-mix(in srgb, var(--surface-2) 76%, var(--surface));
    box-shadow: 0 2px 10px color-mix(in srgb, var(--text) 6%, transparent);
  }

  .pending-item:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .pending-main {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .pending-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pending-meta {
    font-family: "Geist", "JetBrains Mono", "Fira Code", ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 12px;
    color: var(--text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sessions-sidebar.hidden {
    display: none;
  }

  .sessions-main.hidden {
    display: none;
  }

  /* 768: compressed two-column layout with 280px rail. */
  @media (min-width: 641px) {
    .sessions-layout {
      --rail-width: 280px;
      grid-template-columns: var(--rail-width) minmax(0, 1fr);
    }

    .sessions-layout.sidebar-right {
      grid-template-columns: minmax(0, 1fr) var(--rail-width);
    }

    .sessions-layout.sidebar-right .sessions-sidebar {
      order: 2;
    }

    .sessions-layout.sidebar-right .sessions-main {
      order: 1;
    }
  }

  /* 1024: clamp(300px, 30vw, 360px). */
  @media (min-width: 769px) {
    .sessions-layout {
      --rail-width: clamp(300px, 30vw, 360px);
    }
  }

  /* 1440: fixed 400px rail. */
  @media (min-width: 1440px) {
    .sessions-layout {
      --rail-width: var(--rail-list);
    }
  }

  @media (min-width: 641px) and (max-width: 1023px) {
    .stat-cards {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  /* Paper & Ink refinements (WEB-087) */
  .sessions-page {
    gap: var(--s-2);
  }

  .sessions-layout {
    gap: 0;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
    box-shadow: none;
  }

  .sessions-sidebar {
    padding: 10px;
    border: 0;
    border-right: 1px solid var(--border);
    border-radius: 0;
    background: color-mix(in srgb, var(--surface-2) 34%, var(--surface));
    box-shadow: none;
  }

  .sessions-layout.sidebar-right .sessions-sidebar {
    border-right: 0;
    border-left: 1px solid var(--border);
  }

  .sessions-main.detail-active {
    padding: 0;
    border: 0;
    border-radius: 0;
    background: var(--surface);
    box-shadow: none;
  }

  .overview-pane {
    width: 100%;
    max-width: 1080px;
    margin: 0 auto;
    box-sizing: border-box;
    padding: clamp(24px, 3.2vw, 44px) clamp(22px, 3.4vw, 48px);
    gap: 28px;
    border: 0;
    border-radius: 0;
    background: transparent;
    box-shadow: none;
  }

  .tools-bar {
    gap: 4px;
  }

  .icon-btn {
    padding: 6px 9px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-dim);
    font-size: 12px;
    font-weight: 540;
  }

  .icon-btn:hover,
  .icon-btn.active {
    border: 0;
    background: var(--surface-2);
    color: var(--text);
  }

  .stat-cards {
    gap: 0;
    padding-bottom: 20px;
    border-bottom: 1px solid var(--border);
  }

  .stat-card {
    gap: 3px;
    padding: 2px 24px 0 0;
    border: 0;
    border-radius: 0;
    background: transparent;
  }

  .stat-card + .stat-card {
    padding-left: 24px;
    border-left: 1px solid var(--border);
  }

  .stat-card::before {
    display: none;
  }

  .stat-card:hover {
    border-color: transparent;
    background: transparent;
  }

  .stat-card-label {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-dim);
    letter-spacing: 0;
  }

  .stat-card-value {
    font-family: var(--font-sans);
    font-weight: 640;
    font-size: 28px;
    line-height: 1.1;
    letter-spacing: -0.04em;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }

  .stat-card[data-kind="active"] .stat-card-value { color: var(--accent-bright); }
  .stat-card[data-kind="online"] .stat-card-value { color: var(--accent-bright); }
  .stat-card[data-kind="pending"] .stat-card-value { color: color-mix(in srgb, var(--warning) 82%, var(--text)); }

  .stat-card-sub {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-dim);
    margin-left: 2px;
  }

  .pending-panel {
    gap: 14px;
  }

  .overview-heading {
    gap: 8px;
  }

  .overview-heading h2 {
    font-size: 14px;
    font-weight: 620;
    letter-spacing: -0.015em;
  }

  .overview-count {
    min-width: 0;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: var(--text-dim);
    font-size: 12px;
    font-weight: 520;
  }

  .pending-list {
    gap: 0;
    border-top: 1px solid var(--border);
  }

  .pending-item {
    min-height: 56px;
    padding: 11px 8px;
    border: 0;
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    background: transparent;
  }

  .pending-item:hover {
    border-color: var(--border);
    background: color-mix(in srgb, var(--surface-2) 58%, transparent);
    box-shadow: none;
  }

  .pending-title {
    font-size: 14px;
    font-weight: 590;
  }

  .pending-meta {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--text-dim);
  }

  .diagnostics-panel {
    border-radius: 10px;
    background: var(--surface);
  }

  .mobile-overview-chrome .stat-card + .stat-card {
    padding-left: 12px;
  }

  .mobile-overview-chrome .stat-cards {
    padding-bottom: 0;
    border-bottom: 0;
  }

  @media (min-width: 769px) {
    .sessions-layout {
      --rail-width: clamp(288px, 25vw, 320px);
    }
  }

  @media (max-width: 640px) {
    .sessions-layout {
      gap: 10px;
      border: 0;
      border-radius: 0;
      background: transparent;
      overflow: visible;
    }

    .sessions-sidebar {
      padding: 10px;
      border: 1px solid var(--border);
      border-radius: 12px;
      background: var(--surface);
    }

    .sessions-main.detail-active {
      border: 0;
      border-radius: 0;
      background: transparent;
    }

    .overview-pane {
      padding: 16px;
      border: 1px solid var(--border);
      border-radius: 12px;
      background: var(--surface);
    }

    .stat-cards {
      gap: 10px;
      padding-bottom: 0;
      border-bottom: 0;
    }

    .stat-card,
    .stat-card + .stat-card {
      padding: 10px 12px;
      border: 1px solid var(--border);
      border-radius: 9px;
      background: color-mix(in srgb, var(--surface-2) 24%, var(--surface));
    }

    .stat-card-value {
      font-size: var(--fs-metric);
    }

    .pending-item {
      padding: 10px 4px;
    }

    .pending-title {
      font-size: 14px;
    }
  }


  @media (min-width: 641px) and (max-width: 1023px) {
    .stat-cards {
      gap: 12px;
      padding-bottom: 16px;
    }

    .stat-card,
    .stat-card + .stat-card {
      padding: 10px 12px;
      border: 1px solid var(--border);
      border-left: 1px solid var(--border);
      border-radius: 9px;
      background: color-mix(in srgb, var(--surface-2) 24%, var(--surface));
    }

    .stat-card-value {
      font-size: 24px;
    }
  }

</style>
