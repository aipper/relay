<script lang="ts">
  import { relay } from "../stores/relay-store.svelte";
  import SessionList from "../components/SessionList.svelte";
  import TaskBoard from "../components/TaskBoard.svelte";
  import SessionDetail from "../components/SessionDetail.svelte";
  import TodoPanel from "../components/TodoPanel.svelte";
  import HostDiagnostics from "../components/HostDiagnostics.svelte";

  let showHostDiag = $state(false);
  let showTaskBoard = $state(false);

  const isDetailOpen = $derived(Boolean(relay.selectedRunId));
  const mobileDetailOpen = $derived(Boolean(relay.isMobile && relay.selectedRunId));

  const activeRunCount = $derived(relay.runs.filter((r) => r.status === "running").length);
  const totalRunCount = $derived(relay.runs.length);
  const onlineHostCount = $derived(relay.hosts.filter((h) => h.online).length);
  const totalHostCount = $derived(relay.hosts.length);

  function handleSessionSelect(e: CustomEvent<string>) {
    relay.selectSession(e.detail);
  }

  function handleBack() {
    relay.selectedRunId = "";
  }

  async function refreshAll() {
    await Promise.all([relay.refreshHosts(), relay.refreshRuns(), relay.refreshProjects()]);
  }

  function handleStopSession(runId: string) {
    void relay.selectSession(runId).then(() => { relay.stopConfirmOpen = true; });
  }
</script>

<div class="stats-strip" role="status" aria-label="会话统计">
  <span class="stat">
    <span class="stat-num" data-kind="active">{activeRunCount}</span>
    <span class="stat-label">活跃</span>
  </span>
  <span class="stat-sep" aria-hidden="true"></span>
  <span class="stat">
    <span class="stat-num">{totalRunCount}</span>
    <span class="stat-label">总会话</span>
  </span>
  <span class="stat-sep" aria-hidden="true"></span>
  <span class="stat">
    <span class="stat-num" data-kind={onlineHostCount > 0 ? "online" : "offline"}>{onlineHostCount}</span>
    <span class="stat-label">在线 / {totalHostCount} 主机</span>
  </span>
</div>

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


{#if showHostDiag}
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
    token={relay.token}
    onRefreshHosts={() => relay.refreshHosts()}
    onFetchHostInfo={() => relay.fetchHostInfo()}
    onFetchHostDoctor={() => relay.fetchHostDoctor()}
    onFetchHostCapabilities={() => relay.fetchHostCapabilities()}
    onFetchHostLogs={() => relay.fetchHostLogs()}
  />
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
        {token}
        apiBaseUrl={relay.apiBaseUrl}
        formatRelativeTime={relay.formatRelativeTime}
        statusLabel={relay.statusLabel}
        sessionTitle={relay.sessionTitle}
        onSelectSession={(id) => relay.selectSession(id)}
      />
    {:else}
      <SessionList
      token={relay.token}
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
      sessionSummary={relay.sessionSummary}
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

  <div class="sessions-main" class:hidden={!isDetailOpen && relay.isMobile}>
    {#if relay.selectedRunId}
      <SessionDetail
        selectedRun={relay.selectedRun}
        selectedRunId={relay.selectedRunId}
        isMobile={relay.isMobile}
        token={relay.token}
        status={relay.status}
        sessionDetailTab={relay.sessionDetailTab}
        statusLabel={relay.statusLabel}
        hostsById={relay.hostsById}
        hostOpencodeModels={relay.selectedHostOpencodeModels}
        hostOpencodeDefaultModel={relay.selectedHostOpencodeDefaultModel}
        hostOpencodeModelsError={relay.selectedHostOpencodeModelsError}
        modelSwitchBusy={relay.selectedHostModelSwitchBusy}
        modelSwitchError={relay.selectedHostModelSwitchError}
        onSelectHostModel={(model: string) => { const hostId = relay.selectedRun?.host_id ?? ""; if (hostId) void relay.setHostDefaultModel(hostId, model); }}
        sessionTitle={relay.sessionTitle}
        formatRelativeTime={relay.formatRelativeTime}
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
        onOutputScroll={() => relay.handleOutputScroll()}
        onSearchKeydown={(e: KeyboardEvent) => relay.handleOutputSearchKeydown(e)}
        onResumeFromStoredToken={() => relay.resumeFromStoredToken()}
        onRefreshSelectedSession={() => relay.refreshSelectedSession()}
        deadInfo={relay.selectedDeadInfo}
        deadText={relay.selectedDeadInfo ? relay.deadReasonText(relay.selectedDeadInfo.reason) : ""}
        isStale={relay.isSelectedRunStale}
        staleConfirmOpen={relay.staleConfirmOpen}
        deadRecreating={relay.deadRecreating}
        onRecreateDeadSession={() => relay.recreateDeadSession()}
        onCloseStaleConfirm={() => (relay.staleConfirmOpen = false)}
        onConfirmStaleSend={() => relay.confirmSendDespiteStale()}
        onContinueSession={(run) => {
          relay.startHostId = run.host_id;
          relay.startTool = run.tool;
          relay.startOpencodeSessionId = run.opencode_session_id || "";
          relay.navigate("start");
        }}
      />
      <TodoPanel
        todos={relay.todos}
        bind:todoText={relay.todoText}
        todoSuggestions={relay.todoSuggestions}
        selectedRunId={relay.selectedRunId}
        onAddTodo={(text: string) => { relay.addTodo(text); relay.todoText = ""; }}
        onToggleTodo={(id: string) => relay.toggleTodo(id)}
        onRemoveTodo={(id: string) => relay.removeTodo(id)}
      />
    {:else if !relay.isMobile}
      <div class="empty-state">
        <svg viewBox="0 0 24 24" width="48" height="48" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="3" width="7" height="7" rx="1"/>
          <rect x="14" y="3" width="7" height="7" rx="1"/>
          <rect x="3" y="14" width="7" height="7" rx="1"/>
          <rect x="14" y="14" width="7" height="7" rx="1"/>
        </svg>
        <p>选择一个会话来查看详情</p>
      </div>
    {/if}
  </div>
</div>

<style>
  .stats-strip {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    font-size: 12px;
    margin-bottom: 8px;
  }

  .stat {
    display: inline-flex;
    align-items: baseline;
    gap: 5px;
  }

  .stat-num {
    font-family: "Hanken Grotesk", sans-serif;
    font-weight: 800;
    font-size: 15px;
    color: var(--text-strong);
    line-height: 1;
  }

  .stat-num[data-kind="active"] { color: var(--accent); }
  .stat-num[data-kind="online"] { color: var(--success); }
  .stat-num[data-kind="offline"] { color: var(--muted); }

  .stat-label {
    color: var(--muted);
    font-weight: 500;
  }

  .stat-sep {
    width: 1px;
    height: 14px;
    background: var(--border);
    flex: 0 0 auto;
  }

  .tools-bar {
    display: flex;
    gap: 8px;
    padding: 8px 0;
    flex-wrap: wrap;
    align-items: center;
  }

  .search-box {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: 1 1 200px;
    min-width: 160px;
    padding: 0 10px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--bg-surface);
  }

  .search-box:focus-within {
    border-color: var(--accent);
  }

  .search-icon {
    color: var(--muted);
    flex: 0 0 auto;
  }

  .search-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--text);
    font-size: 13px;
    padding: 8px 0;
    outline: none;
  }

  .search-input::placeholder { color: var(--muted); }
  .search-input::-webkit-search-cancel-button { display: none; }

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
    transition: border-color 150ms ease, color 150ms ease;
  }

  .icon-btn:hover, .icon-btn.active {
    border-color: var(--accent);
    color: var(--accent);
  }

  .sessions-layout {
    flex: 1;
    display: grid;
    grid-template-columns: 1fr;
    gap: 12px;
    align-items: start;
  }

  @media (min-width: 768px) {
    .sessions-layout.detail-open {
      grid-template-columns: clamp(280px, 34vw, 340px) 1fr;
    }
    .sessions-layout.detail-open.sidebar-right {
      grid-template-columns: 1fr clamp(280px, 34vw, 340px);
    }
    .sessions-layout.detail-open.sidebar-right .sessions-sidebar {
      order: 2;
    }
    .sessions-layout.detail-open.sidebar-right .sessions-main {
      order: 1;
    }
  }

  .sessions-sidebar.hidden {
    display: none;
  }

  .sessions-main.hidden {
    display: none;
  }

  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    padding: 48px 16px;
    color: var(--muted);
  }

  .empty-state p {
    margin: 0;
    font-size: 14px;
  }
</style>
