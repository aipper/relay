<script lang="ts">
  import { onMount, tick } from "svelte";
  import ApprovalCard from "./ApprovalCard.svelte";
  import AwaitingCard from "./AwaitingCard.svelte";
  import ChatFeed from "./ChatFeed.svelte";
  import ChatInput from "./ChatInput.svelte";
  import ContextMeter from "./ContextMeter.svelte";
  import WorkbenchPanel from "./WorkbenchPanel.svelte";

  export let selectedRun: any = null;
  export let selectedRunId: string = "";
  export let selectedThreadId: string = "";
  export let selectedThreadTitle: string = "";
  export let contextSnapshot: any = null;
  export let contextFallbackReason: string = "new_run";
  export let hasActiveRun: boolean = true;
  export let resumeState: string = "active";
  export let threadInputBusy: boolean = false;
  export let threadInputError: string = "";
  export let threadClearBusy: boolean = false;
  export let threadForkBusy: boolean = false;
  export let threadActionError: string = "";
  export let errorSummary: { exitCode: number | null; stderr: string; truncated: boolean; hasToolError: boolean } | null = null;
  export let onClearThread: () => void = () => {};
  export let onForkThread: () => void = () => {};
  export let isMobile: boolean = false;
  export let authenticated: boolean = false;
  export let status: string = "";
  export let sessionDetailTab: string = "output";

  // Data helpers
  export let statusLabel: (r: any) => any = () => ({ kind: "", label: "" });
  export let hostsById: Record<string, any> = () => ({});
  export let hostOpencodeModels: string[] = [];
  export let hostOpencodeDefaultModel: string = "";
  export let hostOpencodeModelsError: string = "";
  export let modelSwitchBusy: boolean = false;
  export let modelSwitchError: string = "";
  export let onSelectHostModel: (model: string) => void = () => {};
  export let sessionTitle: (r: any) => string = () => "";
  export let formatRelativeTime: (ts: string | null) => string = () => "";

  // Awaiting state
  export let selectedAwaiting: any = null;
  export let approvalForSession: boolean = false;
  export let approvalAnswersJson: string = "";
  export let awaitingIsApproval: (a: any) => boolean = () => false;
  export let awaitingIsPrompt: (a: any) => boolean = () => false;
  export let awaitingWantsYesNo: (a: any) => boolean = () => false;

  // Chat state
  export let uiBlocks: any[] = [];
  export let hasOlderMessages: boolean = false;
  export let loadingEarlierMessages: boolean = false;
  export let onLoadEarlierMessages: () => void | Promise<void> = () => {};
  export let renderMarkdownBasic: (src: string) => string = () => "";
  export let formatAbsTime: (ts: string) => string = () => "";
  export let copyText: (text: string) => void | Promise<void> = () => {};

  // Session todo (M4-TODO) docked inside the detail pane
  export let todos: any[] = [];
  export let todoText: string = "";
  export let todoSuggestions: string[] = [];
  export let structuredTodos: any[] | null = null;
  export let onAddTodo: (text: string) => void = () => {};
  export let onToggleTodo: (id: string) => void = () => {};
  export let onRemoveTodo: (id: string) => void = () => {};

  export let selectedOutput: string = "";
  export let tailLines: (text: string, n: number) => string = () => "";
  export let selectedRunReady: boolean = false;

  // Output state
  export let outputAutoScroll: boolean = false;
  export let outputSearchText: string = "";
  export let outputSearchMatches: any[] = [];
  export let outputSearchCursor: number = 0;
  export let outputSearchActive: boolean = false;
  export let outputHtml: string = "";
  export let outputDisplayText: string = "";
  export let outputIsAtBottom: boolean = false;

  export let onBack: () => void = () => {};
  export let onOpenApprovalModal: () => void = () => {};
  export let onOpenStopConfirm: () => void = () => {};
  export let onSendStop: (signal: string) => void = () => {};

  // Callbacks - Tabs
  export let onSwitchToOutputTabAction: () => void = () => {};
  export let onSwitchToMessagesTab: () => void = () => {};
  export let onRefreshMessages: () => void = () => {};
  export let onFocusOutputSearch: () => void = () => {};

  // Callbacks - Chat
  export let onSendChatInput: (text: string) => void = () => {};
  export let onOpenInputModal: (text: string) => void = () => {};

  // Callbacks - Decision
  export let onSendDecision: (decision: string) => void = () => {};
  export let onSendAction: (actionId: string) => void = () => {};
  export let onToggleApprovalForSession: (v: boolean) => void = () => {};

  // Callbacks - Output
  export let onToggleOutputAutoScroll: () => void = () => {};
  export let onQueueStdin: (data: string) => void = () => {};
  export let onRunOutputSearch: () => void = () => {};
  export let onPrevOutputMatch: () => void = () => {};
  export let onNextOutputMatch: () => void = () => {};
  export let onClearOutputSearch: () => void = () => {};
  export let onCopyOutput: () => void = () => {};
  export let onJumpToLatest: () => void = () => {};
  export let onResumeOutputAutoScroll: () => void = () => {};
  export let onOutputScroll: (atBottom: boolean) => void = () => {};
  export let onSearchKeydown: (e: KeyboardEvent) => void = () => {};

  export let onResumeSession: () => void = () => {};
  export let onRefreshSelectedSession: () => void = () => {};

  export let deadInfo: { reason: string } | null = null;
  export let deadText: string = "";
  export let isStale: boolean = false;
  export let staleConfirmOpen: boolean = false;
  export let deadRecreating: boolean = false;
  export let onRecreateDeadSession: () => void = () => {};
  export let onCloseStaleConfirm: () => void = () => {};
  export let onConfirmStaleSend: () => void = () => {};

  // Workbench (files / diff / terminal / todos) — reuses existing store state/actions.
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

  const WB_OPEN_KEY = "relay.workbench-open";
  let workbenchOpen = false;
  let isDesktopWide = false;
  let workbenchToggleEl: HTMLButtonElement | null = null;

  function setWorkbench(open: boolean, persist = true) {
    workbenchOpen = open;
    if (persist) {
      try { localStorage.setItem(WB_OPEN_KEY, open ? "1" : "0"); } catch { /* ignore */ }
    }
  }

  onMount(() => {
    const mq = window.matchMedia("(min-width: 1280px)");
    isDesktopWide = mq.matches;
    let saved: string | null = null;
    try { saved = localStorage.getItem(WB_OPEN_KEY); } catch { /* ignore */ }
    if (saved === "1") workbenchOpen = true;
    else if (saved === "0") workbenchOpen = false;
    else workbenchOpen = mq.matches;

    const onChange = (ev: MediaQueryListEvent) => {
      isDesktopWide = ev.matches;
      if (!ev.matches) {
        workbenchOpen = false;
      } else {
        let s: string | null = null;
        try { s = localStorage.getItem(WB_OPEN_KEY); } catch { /* ignore */ }
        workbenchOpen = s !== "0";
      }
    };
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  });

  async function toggleWorkbench() {
    const next = !workbenchOpen;
    setWorkbench(next);
    await tick();
    if (next && !isDesktopWide) {
      const closeBtn = document.querySelector('[data-testid="workbench-close"]') as HTMLElement | null;
      closeBtn?.focus();
    } else if (!next) {
      workbenchToggleEl?.focus();
    }
  }

  function closeWorkbench() {
    setWorkbench(false);
    workbenchToggleEl?.focus();
  }

  function handleWindowKeydown(ev: KeyboardEvent) {
    if (ev.key !== "Escape" || !workbenchOpen || isDesktopWide) return;
    if (document.querySelector('.modal-overlay, [role="dialog"][aria-modal="true"]')) return;
    ev.preventDefault();
    setWorkbench(false);
    workbenchToggleEl?.focus();
  }
</script>

<svelte:window on:keydown={handleWindowKeydown} />

{#if !selectedRun}
  <div class="subtle"></div>
{:else}
  {@const st = statusLabel(selectedRun)}
  {@const host = hostsById[selectedRun.host_id] ?? null}
  {@const title = selectedThreadTitle || sessionTitle(selectedRun)}
  <div class="chat-tab-layout">
  <div class="detail-workspace" class:workbench-open={workbenchOpen}>
  <div class="chat-pane">
  <div class="detail-head">
    <div class="detail-title">
      {#if title}
        <div class="detail-title-main">{title}</div>
      {/if}
    </div>
    <div class="detail-actions">
      {#if isMobile}
        <button class="secondary" on:click={onBack} type="button">返回</button>
      {/if}
      <button
        class="secondary workbench-toggle"
        class:active={workbenchOpen}
        type="button"
        data-testid="workbench-toggle"
        aria-expanded={workbenchOpen}
        aria-controls="session-workbench"
        aria-label={workbenchOpen ? "收起工作台" : "打开工作台"}
        title={workbenchOpen ? "收起工作台" : "打开工作台"}
        bind:this={workbenchToggleEl}
        on:click={toggleWorkbench}
      >
        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="4" width="18" height="16" rx="2"/>
          <path d="M14 4v16"/>
        </svg>
        <span class="workbench-toggle-label">工作台</span>
      </button>
      <span class="run-state" data-state={st.state ?? "ended"}><span class="run-state-label">{st.label}</span></span>
      <button class="secondary" on:click={() => onSendStop("int")} disabled={!selectedRunId || !hasActiveRun || status !== "connected"} type="button" title="Ctrl+C">中断</button>
      <button on:click={onOpenStopConfirm} disabled={!selectedRunId || !hasActiveRun || status !== "connected"}>停止</button>
    </div>
  </div>

  <div class="context-bar" data-testid="detail-context-bar" aria-label="会话上下文">
    <span class="ctx-item ctx-host">
      <span class="dot" data-online={host?.online ? "1" : "0"} aria-hidden="true"></span>
      <code>{selectedRun.host_id}</code>
      {#if host?.name && host.name !== selectedRun.host_id}
        <span class="ctx-sub">{host.name}</span>
      {/if}
    </span>
    <span class="ctx-item ctx-cwd">
      <span class="ctx-k">cwd</span>
      <code title={selectedRun.cwd}>{selectedRun.cwd}</code>
    </span>
    {#if selectedThreadId}
      <span class="ctx-item ctx-thread">
        <span class="ctx-k">thread</span>
        <code data-testid="thread-id">{selectedThreadId}</code>
      </span>
    {/if}
    <span class="ctx-item ctx-run">
      <span class="ctx-k">run</span>
      <code>{selectedRun.id}</code>
    </span>
    <span class="ctx-item ctx-tool">
      <span class="ctx-k">tool</span>
      <span>{selectedRun.tool}</span>
    </span>
    {#if selectedRun.provider_session_id}
      <span class="ctx-item ctx-provider-session">
        <span class="ctx-k">provider session</span>
        <code data-testid="provider-session-id">{selectedRun.provider_session_id}</code>
      </span>
    {/if}
    <span class="ctx-item ctx-time">
      <span class="ctx-k">活跃</span>
      <span>{formatRelativeTime(selectedRun.last_active_at ?? selectedRun.started_at)}</span>
    </span>
    {#if hostOpencodeModels.length > 0}
      <span class="ctx-item ctx-model">
        <span class="ctx-k">model</span>
        <select
          class="model-select"
          data-testid="host-default-model"
          aria-label="默认模型"
          disabled={modelSwitchBusy || status !== "connected"}
          on:change={(e) => onSelectHostModel(e.currentTarget.value)}
        >
          {#each hostOpencodeModels as model (model)}
            <option value={model} selected={model === (hostOpencodeDefaultModel || hostOpencodeModels[0])}>{model}</option>
          {/each}
        </select>
      </span>
    {:else if hostOpencodeModelsError}
      <span class="ctx-item ctx-model" title={hostOpencodeModelsError}>模型列表不可用</span>
    {/if}
    {#if modelSwitchError}
      <span class="model-switch-error" role="alert">{modelSwitchError}</span>
    {/if}
    <ContextMeter snapshot={contextSnapshot} fallbackReason={contextFallbackReason} model={selectedRun.model ?? ""} />
    <button class="ctx-refresh" type="button" on:click={onRefreshMessages} disabled={!selectedRunId || !authenticated} title="刷新会话消息">刷新</button>
    {#if selectedThreadId}
      <button
        class="secondary thread-action-btn"
        type="button"
        data-testid="thread-clear-btn"
        disabled={!selectedThreadId || status !== "connected" || threadClearBusy || threadForkBusy}
        on:click={onClearThread}
      >{threadClearBusy ? "正在开启新上下文…" : "新上下文"}</button>
      <button
        class="secondary thread-action-btn"
        type="button"
        data-testid="thread-fork-btn"
        disabled={!selectedThreadId || status !== "connected" || threadClearBusy || threadForkBusy}
        on:click={onForkThread}
      >{threadForkBusy ? "正在 Fork…" : "Fork 当前会话"}</button>
    {/if}
  </div>

  {#if errorSummary}
    <div class="error-summary" role="alert" data-testid="error-summary" aria-label="错误摘要">
      <div class="error-summary-head">
        <span class="error-summary-dot" aria-hidden="true"></span>
        <span class="error-summary-title">错误摘要</span>
        {#if errorSummary.exitCode !== null}
          <span class="error-summary-meta" data-testid="error-summary-exit">exit_code {errorSummary.exitCode}</span>
        {/if}
        {#if errorSummary.hasToolError}
          <span class="error-summary-meta" data-testid="error-summary-tool">工具调用失败</span>
        {/if}
        {#if errorSummary.truncated}
          <span class="error-summary-meta error-summary-trunc">仅显示最后 200 字符</span>
        {/if}
      </div>
      {#if errorSummary.stderr}
        <pre class="error-summary-stderr" data-testid="error-summary-stderr">{errorSummary.stderr}</pre>
      {:else}
        <div class="error-summary-empty" data-testid="error-summary-empty">无 stderr 输出</div>
      {/if}
    </div>
  {/if}

  {#if threadActionError}
    <div class="thread-action-error" role="alert" data-testid="thread-action-error">{threadActionError}</div>
  {/if}

  {#if authenticated && status !== "connected"}
    <div class="offline-banner">
      <span class="dot" data-online="0" aria-hidden="true"></span>
      <span>离线</span>
      <button class="secondary" on:click={onResumeSession} type="button">重连</button>
      <button class="secondary" on:click={onRefreshSelectedSession} disabled={!selectedRunId} type="button">刷新</button>
    </div>
  {/if}

  {#if deadInfo}
    <div class="dead-banner" data-testid="dead-session-banner" role="alert">
      <span class="dead-dot" aria-hidden="true"></span>
      <div class="dead-text">
        <div class="dead-title">{deadText}，消息已无法送达</div>
        <div class="dead-sub">新建会话后可继续对话，原会话内容不受影响。</div>
      </div>
      <button data-testid="dead-session-new" on:click={onRecreateDeadSession} disabled={deadRecreating} type="button">
        {deadRecreating ? "新建中…" : "新建会话"}
      </button>
    </div>
  {/if}

  {#if staleConfirmOpen}
    <div class="modal-overlay" data-testid="stale-confirm" role="dialog" aria-modal="true">
      <div class="modal">
        <div class="modal-head">
          <div class="modal-title">会话已结束，仍要发送吗？</div>
          <button class="secondary" on:click={onCloseStaleConfirm} type="button">关闭</button>
        </div>
        <div class="modal-body">对方可能已收不到这条消息。建议新建会话继续。</div>
        <div class="modal-actions">
          <button class="secondary" on:click={onCloseStaleConfirm} type="button">取消</button>
          <button class="secondary" data-testid="stale-confirm-new" on:click={onRecreateDeadSession} disabled={deadRecreating} type="button">新建会话</button>
          <button data-testid="stale-confirm-send" on:click={onConfirmStaleSend} type="button">仍要发送</button>
        </div>
      </div>
    </div>
  {/if}



  {#if selectedAwaiting}
      <div class="pinned-actions">
        {#if awaitingIsApproval(selectedAwaiting)}
          <ApprovalCard
            awaiting={selectedAwaiting}
            runTool={selectedRun.tool}
            {status}
            {approvalForSession}
            bind:approvalAnswersJson
            {onSendDecision}
            {onSendAction}
            {onToggleApprovalForSession}
            onOpenModal={onOpenApprovalModal}
          />
        {:else if awaitingIsPrompt(selectedAwaiting)}
          <AwaitingCard
            awaiting={selectedAwaiting}
            {status}
            onSendInput={(text) => onSendDecision(text)}
          />
        {/if}
      </div>
    {/if}

     {#if !hasActiveRun && selectedThreadId}
       <div class="resume-state" role="status" aria-live="polite" data-testid="thread-resume-state">
         {#if resumeState === "resumable"}
           <span>已结束 · 发送将恢复上次上下文</span>
         {:else}
           <span>已结束 · 当前没有可恢复的上次上下文</span>
         {/if}
       </div>
     {/if}
     {#if threadInputError}
       <div class="thread-input-error" role="alert" data-testid="thread-input-error">
         <span>{threadInputError}</span>
         <button class="secondary" type="button" on:click={onClearThread} disabled={threadClearBusy || threadForkBusy}>
           {threadClearBusy ? "正在开启新上下文…" : "开启新上下文"}
         </button>
       </div>
     {/if}
     <ChatFeed
       {uiBlocks}
       {selectedRun}
       {renderMarkdownBasic}
       {formatAbsTime}
       {copyText}
       {selectedRunId}
       {selectedOutput}
       {tailLines}
       hasOlderMessages={hasOlderMessages}
       loadingEarlierMessages={loadingEarlierMessages}
       onLoadEarlierMessages={onLoadEarlierMessages}
       onSendMessage={onSendChatInput}
       onSwitchToOutputTab={onSwitchToOutputTabAction}
     />
     {#if isMobile}
       <div class="mobile-action-bar">
         <button class="secondary" on:click={() => onSendStop("int")} disabled={!selectedRunId || !hasActiveRun || status !== "connected"} type="button" title="Ctrl+C">中断</button>
         <button on:click={onOpenStopConfirm} disabled={!selectedRunId || !hasActiveRun || status !== "connected"} type="button">停止</button>
       </div>
     {/if}
       <ChatInput
        {selectedRunId}
        {status}
        {selectedRunReady}
        {selectedAwaiting}
        {awaitingIsApproval}
        {awaitingWantsYesNo}
        isStale={isStale}
        threadBusy={threadInputBusy}
        endedHint={threadInputBusy ? (resumeState === "resumable" ? "恢复并发送中…" : "发送中…") : ""}
        onSendChatInput={onSendChatInput}
        onOpenInputModal={onOpenInputModal}
      />
  </div>

  {#if workbenchOpen}
    {#if !isDesktopWide}
      <button class="workbench-backdrop" type="button" aria-label="关闭工作台" tabindex="-1" data-testid="workbench-backdrop" on:click={closeWorkbench}></button>
    {/if}
    <div class="workbench-host" class:drawer={!isDesktopWide} id="session-workbench">
      <WorkbenchPanel
        cwd={selectedRun.cwd}
        {selectedRunId}
        {status}
        isDrawer={!isDesktopWide}
        onClose={closeWorkbench}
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
        {onFetchFile}
        {onSearchFiles}
        {onFetchGitStatus}
        {onFetchGitDiff}
        {outputAutoScroll}
        bind:outputSearchText
        {outputSearchMatches}
        {outputSearchCursor}
        {outputSearchActive}
        {outputHtml}
        {outputDisplayText}
        {outputIsAtBottom}
        {onToggleOutputAutoScroll}
        {onQueueStdin}
        {onRunOutputSearch}
        {onPrevOutputMatch}
        {onNextOutputMatch}
        {onClearOutputSearch}
        {onCopyOutput}
        {onJumpToLatest}
        {onResumeOutputAutoScroll}
        {onOutputScroll}
        {onSearchKeydown}
        {onOpenInputModal}
        {todos}
        {todoText}
        {todoSuggestions}
        {structuredTodos}
        {onAddTodo}
        {onToggleTodo}
        {onRemoveTodo}
      />
    </div>
  {/if}
  </div>
  </div>
{/if}

<style>
  .chat-tab-layout {
    display: flex;
    flex-direction: column;
    height: 100%;
    flex: 1 1 auto;
    min-height: 0;
    max-width: 100%;
    overflow: hidden;
  }

  .chat-tab-layout > * {
    min-width: 0;
  }

  .detail-workspace {
    flex: 1 1 auto;
    min-height: 0;
    min-width: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    overflow: hidden;
  }

  .chat-pane {
    min-width: 0;
    min-height: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .workbench-host {
    display: none;
    min-width: 0;
    min-height: 0;
    height: 100%;
  }

  .workbench-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 0 9px;
    white-space: nowrap;
  }

  .workbench-toggle.active {
    border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
    background: color-mix(in srgb, var(--accent) 10%, var(--surface));
    color: color-mix(in srgb, var(--accent) 66%, var(--text));
  }

  .workbench-backdrop {
    display: none;
  }

  @media (min-width: 1280px) {
    .detail-workspace.workbench-open {
      grid-template-columns: minmax(0, 1fr) 360px;
      gap: 10px;
    }

    .detail-workspace.workbench-open .workbench-host {
      display: block;
      order: 2;
    }

    .detail-workspace.workbench-open .chat-pane {
      order: 1;
    }
  }

  @media (max-width: 1279px) {
    .workbench-host.drawer {
      display: block;
      position: fixed;
      top: 0;
      right: 0;
      bottom: 0;
      width: min(360px, 88vw);
      height: auto;
      z-index: 70;
      padding: 8px;
      box-sizing: border-box;
      background: var(--bg);
      box-shadow: var(--shadow-md);
    }

    .workbench-host.drawer > :global(.workbench-panel) {
      height: 100%;
      border-radius: var(--radius-lg);
      box-shadow: var(--shadow-md);
    }

    .workbench-backdrop {
      display: block;
      position: fixed;
      inset: 0;
      z-index: 65;
      padding: 0;
      border: 0;
      background: rgba(8, 14, 11, 0.42);
      cursor: pointer;
    }
  }

  .detail-head {
    position: static;
    flex: 0 0 auto;
    min-width: 0;
    background: var(--bg);
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    flex-wrap: wrap;
  }

  .detail-title {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    flex: 1 1 auto;
  }

  .detail-title-main {
    font-weight: 900;
    font-size: 15px;
    line-height: 1.2;
    overflow-wrap: anywhere;
    word-break: break-word;
    min-width: 0;
  }

  .context-bar {
    flex: 0 0 auto;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-1) var(--s-3);
    margin-top: var(--s-2);
    padding: var(--s-2) var(--s-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface);
    font-size: 12px;
    min-width: 0;
  }

  .error-summary {
    flex: 0 0 auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: var(--s-2);
    padding: var(--s-2) var(--s-3);
    border: 1px solid color-mix(in srgb, var(--danger) 36%, var(--border));
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--danger) 8%, var(--surface));
    min-width: 0;
  }

  .error-summary-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px 8px;
    min-width: 0;
  }

  .error-summary-dot {
    width: 6px;
    height: 6px;
    border: 2px solid currentColor;
    transform: rotate(45deg);
    background: transparent;
    flex: 0 0 auto;
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
  }

  .error-summary-title {
    font-size: 13px;
    font-weight: 700;
    line-height: 1.35;
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
  }

  .error-summary-meta {
    display: inline-flex;
    align-items: center;
    padding: 1px 6px;
    border: 1px solid color-mix(in srgb, var(--danger) 28%, var(--border));
    border-radius: 999px;
    background: color-mix(in srgb, var(--surface) 82%, transparent);
    color: color-mix(in srgb, var(--danger) 58%, var(--text));
    font-size: 11px;
    font-weight: 600;
    line-height: 1.4;
    white-space: nowrap;
  }

  .error-summary-stderr {
    margin: 0;
    padding: 8px 10px;
    border: 1px solid color-mix(in srgb, var(--danger) 20%, var(--border));
    border-radius: calc(var(--radius-md) - 4px);
    background: color-mix(in srgb, var(--surface-2) 78%, var(--surface));
    color: var(--text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, "Liberation Mono", monospace;
    font-size: 12px;
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    word-break: break-word;
    max-width: 100%;
    overflow-x: auto;
  }

  .error-summary-empty {
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-dim);
  }

  .ctx-item {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 100%;
    color: var(--text-dim);
  }

  .ctx-item code {
    color: var(--text);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ctx-k {
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.05em;
    color: var(--text-dim);
    flex: 0 0 auto;
  }

  .ctx-sub {
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ctx-cwd {
    flex: 1 1 220px;
    min-width: 120px;
  }

  .ctx-cwd code {
    display: block;
    min-width: 0;
    max-width: 100%;
  }

  .ctx-model {
    gap: 4px;
  }

  .model-select {
    border: none;
    background: transparent;
    color: var(--text);
    font-size: 12px;
    font-weight: 600;
    font-family: inherit;
    max-width: 180px;
    padding: 0;
    cursor: pointer;
  }

  .model-select:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .model-switch-error {
    color: var(--danger);
    font-size: 12px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .ctx-refresh {
    flex: 0 0 auto;
    height: 28px;
    padding: 0 10px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .ctx-refresh:hover:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
  }

  .ctx-refresh:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .ctx-refresh:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .detail-actions {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    min-width: 0;
    max-width: 100%;
  }

  .dot {
    width: 10px;
    height: 10px;
    border-radius: 999px;
    background: rgba(100, 116, 139, 0.7);
    flex: 0 0 auto;
  }

  .dot[data-online="1"] {
    background: var(--success);
  }

  .offline-banner {
    margin-top: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-lg);
    border: 1px solid color-mix(in srgb, var(--danger) 20%, transparent);
    background: color-mix(in srgb, var(--danger) 8%, transparent);
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    align-items: center;
    font-size: 12px;
    font-weight: 900;
    color: var(--danger);
  }

  .dead-banner {
    margin-top: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-lg);
    border: 1px solid color-mix(in srgb, var(--warning) 35%, transparent);
    background: color-mix(in srgb, var(--warning) 10%, transparent);
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    align-items: center;
    font-size: 12px;
  }

  .dead-dot {
    width: 10px;
    height: 10px;
    border-radius: 999px;
    background: var(--warning);
    flex: 0 0 auto;
  }

  .dead-text {
    flex: 1 1 auto;
    min-width: 0;
  }

  .dead-title {
    font-weight: 900;
    color: var(--text-strong);
  }

  .dead-sub {
    color: var(--muted);
    margin-top: 2px;
  }

  .modal-overlay {
    position: fixed;
    inset: 0;
    background: rgba(17, 24, 39, 0.45);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
    z-index: 100;
  }

  .modal {
    width: 100%;
    max-width: 520px;
    border-radius: 18px;
    border: 1px solid var(--border);
    background: var(--bg-surface);
    padding: 14px;
    box-shadow:
      0 2px 12px rgba(0, 0, 0, 0.4),
      0 18px 50px rgba(0, 0, 0, 0.5);
  }

  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .modal-title {
    font-weight: 900;
    font-size: 14px;
  }

  .modal-body {
    margin-top: 10px;
    color: var(--muted);
    font-size: 13px;
  }

  .modal-actions {
    margin-top: 12px;
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }


  .detail-todo {
    flex: 0 0 auto;
    margin-top: var(--s-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    font-size: 12px;
  }

  .detail-todo-summary {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-height: 32px;
    padding: 0 var(--s-3);
    cursor: pointer;
    color: var(--text-dim);
    font-weight: 600;
    list-style: none;
  }

  .detail-todo-summary::-webkit-details-marker {
    display: none;
  }

  .detail-todo-summary::before {
    content: "▸";
    font-size: 11px;
  }

  .detail-todo[open] .detail-todo-summary::before {
    content: "▾";
  }

  .detail-todo-count {
    color: var(--text);
    font-family: "Geist Mono", monospace;
  }

  .detail-todo-body {
    max-height: 180px;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: var(--s-2) var(--s-3) var(--s-3);
    border-top: 1px solid var(--border);
  }

  .detail-todo-body :global(h2) {
    display: none;
  }

  .pinned-actions {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 10px 0 12px;
    flex: 0 0 auto;
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
  }

  .pinned-actions > :global(*) {
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
  }

  :global(.pinned-actions .approval-card) {
    box-sizing: border-box;
    max-width: 100%;
    overflow-wrap: anywhere;
  }

  :global(.pinned-actions .approval-card .session-op-args) {
    overflow-wrap: anywhere;
    word-break: break-word;
    min-width: 0;
  }

  .mobile-action-bar {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
    padding: 8px 0;
    position: sticky;
    bottom: 0;
    background: var(--bg);
    z-index: 10;
    flex: 0 0 auto;
    min-width: 0;
    max-width: 100%;
  }

  .mobile-action-bar button {
    flex: 1;
    max-width: 120px;
  }

  @media (max-width: 767px) {
    /* Slim mobile chat: header + messages + composer only. */
    /* Single compact mobile action row: hide continue + bottom duplicate bar,
       keep only back/interrupt/stop in .detail-actions (sticky top). */
    .detail-actions .btn-continue,
    .detail-actions .run-state,
    .mobile-action-bar {
      display: none !important;
    }
    .context-bar {
      margin-top: var(--s-1);
      padding: var(--s-2);
      gap: var(--s-1) var(--s-2);
      font-size: var(--fs-meta);
    }
    .error-summary {
      margin-top: var(--s-1);
      padding: var(--s-2);
    }
    .error-summary-title {
      font-size: 13px;
    }
    .error-summary-stderr {
      padding: 7px 8px;
      font-size: 12px;
    }
    .ctx-item code {
      font-size: var(--fs-meta);
    }
    .model-select {
      font-size: 13px;
    }
    .ctx-refresh {
      height: 44px;
      padding: 0 12px;
      font-size: 13px;
    }
    .thread-action-btn {
      font-size: 13px;
    }
    .ctx-cwd {
      flex: 1 1 140px;
      min-width: 100px;
    }
    .ctx-time,
    .ctx-session {
      display: none;
    }
    .detail-head {
      gap: 6px;
      align-items: center;
      flex-wrap: nowrap;
      min-height: 44px;
      padding: 4px 0;
      position: sticky;
      top: 0;
      z-index: 10;
      background: var(--bg);
    }
    .detail-title {
      gap: 2px;
    }
    .detail-title-main {
      font-size: var(--fs-title);
      line-height: 1.25;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .detail-actions {
      gap: 4px;
      flex-wrap: nowrap;
      flex: 0 0 auto;
    }
    .workbench-toggle-label {
      display: none;
    }
    .workbench-toggle {
      padding: 0 8px;
    }
    .detail-actions button {
      font-size: 13px;
      min-height: 34px;
      padding: 0 9px;
      border-radius: 10px;
    }
  }

  .thread-action-btn { min-height: 32px; padding: 4px 10px; font-size: 12px; white-space: nowrap; }
  .thread-action-error, .thread-input-error {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid color-mix(in srgb, var(--danger) 35%, var(--border));
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    color: var(--text);
    font-size: 12px;
    line-height: 1.4;
    overflow-wrap: anywhere;
  }
  .resume-state {
    flex: 0 0 auto;
    margin-top: 8px;
    padding: 7px 10px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-dim);
    font-size: 12px;
    line-height: 1.4;
  }
  @media (max-width: 640px) {
    .thread-action-btn { min-height: 44px; }
  }


  /* Paper & Ink refinements (WEB-087) */
  .detail-head {
    background: transparent;
    padding: 16px 20px 0;
    gap: 8px 12px;
    align-items: center;
  }

  .detail-title {
    gap: 4px;
  }

  .detail-title-main {
    font-weight: 620;
    font-size: 16px;
    line-height: 1.25;
    letter-spacing: -0.022em;
  }

  .detail-actions {
    gap: 6px;
  }

  .workbench-toggle {
    min-height: 30px;
    padding: 0 8px;
    border-radius: 7px;
    background: transparent;
    font-size: 12.5px;
    font-weight: 540;
  }

  .workbench-toggle.active {
    border-color: var(--border);
    background: var(--surface-2);
    color: var(--text);
  }

  .context-bar {
    margin-top: 4px;
    padding: 7px 20px 11px;
    border: 0;
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    background: transparent;
    gap: 5px 14px;
    font-size: 11.5px;
    align-items: center;
  }

  .ctx-item {
    gap: 5px;
    color: var(--text-dim);
  }

  .ctx-item code {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--text-dim);
  }

  .ctx-k {
    font-size: 10.5px;
    font-weight: 500;
    letter-spacing: 0.015em;
    color: var(--text-dim);
    opacity: 0.85;
  }

  .ctx-cwd code {
    color: var(--text);
  }

  .ctx-refresh,
  .thread-action-btn {
    min-height: 26px;
    height: 26px;
    padding: 0 7px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--text-dim);
    font-size: 11.5px;
    font-weight: 520;
  }

  .ctx-refresh:hover:not(:disabled),
  .thread-action-btn:hover:not(:disabled) {
    border: 0;
    background: var(--surface-2);
    color: var(--text);
  }

  .error-summary {
    margin: 10px 20px 0;
    padding: 10px 12px;
    border: 0;
    border-left: 2px solid var(--danger);
    border-radius: 8px;
    background: color-mix(in srgb, var(--danger) 7%, transparent);
  }

  .error-summary-title {
    font-weight: 600;
  }

  .error-summary-meta {
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    font-size: 11px;
  }

  .error-summary-stderr {
    border-radius: 6px;
    background: var(--surface-2);
  }

  .offline-banner,
  .dead-banner {
    margin: 10px 20px 0;
    border-radius: 8px;
  }

  .detail-workspace.workbench-open {
    gap: 0;
  }

  .detail-workspace.workbench-open .workbench-host {
    border-left: 1px solid var(--border);
  }

  .workbench-host.drawer {
    padding: 0;
    background: var(--bg);
  }

  .workbench-host.drawer > :global(.workbench-panel) {
    border-radius: 0;
    box-shadow: none;
  }

  .modal {
    border-radius: 14px;
    box-shadow: var(--shadow-md);
  }

  .pinned-actions,
  .mobile-action-bar {
    border-radius: 10px;
  }

  @media (max-width: 767px) {
    .detail-head {
      padding: 12px 14px 0;
    }

    .detail-title-main {
      font-size: var(--fs-title);
    }

    .context-bar {
      padding: 6px 14px 10px;
      gap: 6px 10px;
      font-size: var(--fs-meta);
    }

    .ctx-item code,
    .ctx-k {
      font-size: var(--fs-meta);
    }

    .ctx-refresh,
    .thread-action-btn {
      min-height: 44px;
      height: 44px;
      padding: 0 10px;
      font-size: var(--fs-meta);
    }

    .error-summary,
    .offline-banner,
    .dead-banner {
      margin: 8px 14px 0;
    }

    .detail-workspace.workbench-open .workbench-host {
      border-left: 0;
    }
  }

</style>
