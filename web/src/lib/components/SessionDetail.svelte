<script lang="ts">
  import ApprovalCard from "./ApprovalCard.svelte";
  import AwaitingCard from "./AwaitingCard.svelte";
  import ChatFeed from "./ChatFeed.svelte";
  import ChatInput from "./ChatInput.svelte";
  import OutputView from "./OutputView.svelte";

  export let selectedRun: any = null;
  export let selectedRunId: string = "";
  export let isMobile: boolean = false;
  export let token: string = "";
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
  export let renderMarkdownBasic: (src: string) => string = () => "";
  export let formatAbsTime: (ts: string) => string = () => "";
  export let copyText: (text: string) => void | Promise<void> = () => {};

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
  export let onOutputScroll: () => void = () => {};
  export let onSearchKeydown: (e: KeyboardEvent) => void = () => {};

  export let onResumeFromStoredToken: () => void = () => {};
  export let onRefreshSelectedSession: () => void = () => {};
  export let onContinueSession: (run: any) => void = () => {};

  export let deadInfo: { reason: string } | null = null;
  export let deadText: string = "";
  export let isStale: boolean = false;
  export let staleConfirmOpen: boolean = false;
  export let deadRecreating: boolean = false;
  export let onRecreateDeadSession: () => void = () => {};
  export let onCloseStaleConfirm: () => void = () => {};
  export let onConfirmStaleSend: () => void = () => {};
</script>

{#if !selectedRun}
  <div class="subtle"></div>
{:else}
  {@const st = statusLabel(selectedRun)}
  {@const host = hostsById[selectedRun.host_id] ?? null}
  {@const title = sessionTitle(selectedRun)}
  <div class="chat-tab-layout">
  <div class="detail-head">
    <div class="detail-title">
      {#if title}
        <div class="detail-title-main">{title}</div>
      {/if}
      <div class="detail-title-sub">
        <span class="dot" data-online={host?.online ? "1" : "0"} aria-hidden="true"></span>
        <span class="detail-host"><code>{selectedRun.host_id}</code></span>
        <span class="subtle">最近 {formatRelativeTime(host?.last_seen_at ?? null)}</span>
        <span class="subtle">活跃 {formatRelativeTime(selectedRun.last_active_at ?? selectedRun.started_at)}</span>
      </div>
      <div class="detail-meta">
        <span class="meta-pill">
          <span class="meta-k">tool</span>
          <span class="meta-v">{selectedRun.tool}</span>
        </span>
        <span class="meta-pill">
          <span class="meta-k">run</span>
          <span class="meta-v"><code>{selectedRun.id}</code></span>
        </span>
        {#if selectedRun.tool === "opencode" && selectedRun.opencode_session_id}
          <span class="meta-pill">
            <span class="meta-k">opencode</span>
            <span class="meta-v"><code>{selectedRun.opencode_session_id}</code></span>
          </span>
        {/if}
        <span class="meta-pill meta-pill-cwd">
          <span class="meta-k">cwd</span>
          <span class="meta-v"><code>{selectedRun.cwd}</code></span>
        </span>
        {#if hostOpencodeModels.length > 0}
          <span class="meta-pill meta-pill-model">
            <span class="meta-k">model</span>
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
          <span class="meta-pill meta-pill-model" title={hostOpencodeModelsError}>模型列表不可用</span>
        {/if}
        {#if modelSwitchError}
          <span class="model-switch-error" role="alert">{modelSwitchError}</span>
        {/if}
      </div>
      <div class="ctx-bar" data-kind={uiBlocks.length < 80 ? "ok" : uiBlocks.length < 150 ? "warn" : "high"} title="当前上下文消息数（估算，非 token 精确值）">
        <span class="ctx-label">上下文</span>
        <span class="ctx-track"><span class="ctx-fill" style="width:{Math.min(uiBlocks.length / 200, 1) * 100}%"></span></span>
        <span class="ctx-count">{uiBlocks.length}</span>
      </div>
    </div>
    <div class="detail-actions">
      {#if isMobile}
        <button class="secondary" on:click={onBack} type="button">返回</button>
      {/if}
      <span class="session-status" data-kind={st.kind}>{st.label}</span>
      {#if selectedAwaiting && awaitingIsApproval(selectedAwaiting)}
        <button class="btn-approval" on:click={onOpenApprovalModal} disabled={!selectedRunId} type="button">审批</button>
      {/if}
      <button class="secondary" on:click={() => onSendStop("int")} disabled={!selectedRunId || status !== "connected"} type="button" title="Ctrl+C">中断</button>
      <button on:click={onOpenStopConfirm} disabled={!selectedRunId || status !== "connected"}>停止</button>
      <button class="secondary btn-continue" on:click={() => onContinueSession(selectedRun)} type="button">继续此会话</button>
    </div>
  </div>

  {#if token && status !== "connected"}
    <div class="offline-banner">
      <span class="dot" data-online="0" aria-hidden="true"></span>
      <span>离线</span>
      <button class="secondary" on:click={onResumeFromStoredToken} type="button">重连</button>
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

  <div class="detail-tabs" role="tablist" aria-label="session detail tabs">
    <button class="active" role="tab">事件</button>
    <button on:click={onRefreshMessages} disabled={!selectedRunId || !token} style="margin-left:auto">刷新</button>
  </div>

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

     <ChatFeed
       {uiBlocks}
       {selectedRun}
       {renderMarkdownBasic}
       {formatAbsTime}
       {copyText}
       {selectedRunId}
       {selectedOutput}
       {tailLines}
       onSendMessage={onSendChatInput}
       onSwitchToOutputTab={onSwitchToOutputTabAction}
     />
     {#if isMobile}
       <div class="mobile-action-bar">
         {#if selectedAwaiting && awaitingIsApproval(selectedAwaiting)}
           <button on:click={onOpenApprovalModal} disabled={!selectedRunId} type="button">审批</button>
         {/if}
         <button class="secondary" on:click={() => onSendStop("int")} disabled={!selectedRunId || status !== "connected"} type="button" title="Ctrl+C">中断</button>
         <button on:click={onOpenStopConfirm} disabled={!selectedRunId || status !== "connected"} type="button">停止</button>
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
        onSendChatInput={onSendChatInput}
        onOpenInputModal={onOpenInputModal}
      />
  </div>
{/if}

<style>
  .chat-tab-layout {
    display: flex;
    flex-direction: column;
    height: calc(100dvh - 60px - 72px - env(safe-area-inset-top) - env(safe-area-inset-bottom));
    min-height: 0;
    max-width: 100%;
    overflow-x: clip;
  }

  .chat-tab-layout > * {
    min-width: 0;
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

  .detail-title-sub {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
    font-size: 12px;
    color: var(--muted);
    min-width: 0;
    max-width: 100%;
  }

  .detail-host {
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
  }

  .detail-host code {
    font-weight: 900;
    color: var(--text-strong);
    display: inline-block;
    max-width: 100%;
    overflow-wrap: anywhere;
    word-break: break-all;
    white-space: normal;
    vertical-align: bottom;
  }

  .detail-meta {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
    font-size: 12px;
    min-width: 0;
    max-width: 100%;
  }

  .meta-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    max-width: 100%;
    min-width: 0;
    overflow: hidden;
  }

  .meta-k {
    color: var(--muted);
    font-weight: 900;
    flex: 0 0 auto;
  }

  .meta-v {
    color: var(--text-strong);
    font-weight: 900;
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta-v code {
    display: inline-block;
    max-width: 100%;
    overflow-wrap: anywhere;
    word-break: break-all;
    white-space: normal;
    vertical-align: bottom;
  }

  .meta-pill-cwd {
    flex: 1 1 200px;
    min-width: 0;
    max-width: 100%;
    word-break: break-all;
    overflow-wrap: anywhere;
  }

  .meta-pill-cwd code {
    word-break: break-all;
    overflow-wrap: anywhere;
    min-width: 0;
    max-width: 100%;
  }

  .meta-pill-model {
    gap: 4px;
  }

  .model-select {
    border: none;
    background: transparent;
    color: var(--text-strong);
    font-size: 12px;
    font-weight: 800;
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
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  .ctx-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--muted);
    max-width: 360px;
    min-width: 0;
  }

  .ctx-label {
    font-weight: 800;
    flex: 0 0 auto;
  }

  .ctx-track {
    flex: 1 1 auto;
    height: 6px;
    border-radius: 999px;
    background: var(--bg-canvas);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .ctx-fill {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--success);
    transition: width 0.3s ease, background 0.3s ease;
  }

  .ctx-bar[data-kind="warn"] .ctx-fill { background: var(--warning); }
  .ctx-bar[data-kind="high"] .ctx-fill { background: var(--danger); }
  .ctx-bar[data-kind="warn"] .ctx-count { color: var(--warning); }
  .ctx-bar[data-kind="high"] .ctx-count { color: var(--danger); }

  .ctx-count {
    font-family: "Geist Mono", monospace;
    font-weight: 700;
    color: var(--text);
    flex: 0 0 auto;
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

  .detail-tabs {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 12px;
    padding: 6px;
    border-radius: var(--radius-lg);
    background: rgba(148, 163, 184, 0.16);
    border: 1px solid rgba(148, 163, 184, 0.24);
    flex: 0 0 auto;
    min-width: 0;
    max-width: 100%;
  }

  .detail-tabs button {
    border: none;
    background: transparent;
    border-radius: 12px;
    padding: 10px 10px;
    font-weight: 800;
    font-size: 13px;
  }

  .detail-tabs button.active {
    background: color-mix(in srgb, var(--bg-surface) 80%, var(--accent));
    box-shadow: var(--shadow-sm);
    border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent);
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

  /* Mobile detail view: SessionsPage chrome (stats + tools/search bar) and the
     TodoPanel siblings stay in flow around the fixed-height chat box and force
     page-level vertical scroll. SessionDetail styles are only injected while
     the detail is mounted, so these globals apply solely to the chat view;
     list and other views are untouched. !important is required: the page rules
     are Svelte-scoped (.stats-strip.svelte-xxx = 0,2,0, ties a qualified
     global selector) and TodoPanel's row carries an inline display style.
     .page-content's own top/bottom padding (60px/72px for the fixed topbar +
     bottomnav) is also dead space once the chat box is fixed-height, so it is
     zeroed on mobile detail: the layout height calc already reserves
     60px + 72px + safe-areas. The grid gap on .sessions-layout (12px, from
     align:start grid) is zeroed for the same reason. Net: feed + composer
     exactly fill the viewport with no page-level scroll. */
  @media (max-width: 767px) {
    /* Slim mobile chat: header + messages + composer only. */
    .detail-meta,
    .ctx-bar,
    .detail-title-sub,
    .detail-tabs,
    .detail-actions .m-hide {
      display: none !important;
    }
    /* Single compact mobile action row: hide continue + bottom duplicate bar,
       keep only back/interrupt/stop in .detail-actions (sticky top). */
    .detail-actions .btn-continue,
    .detail-actions .session-status,
    .detail-actions .btn-approval,
    .mobile-action-bar {
      display: none !important;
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
      font-size: 13px;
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
    .detail-actions button {
      font-size: 12px;
      padding: 4px 8px;
      border-radius: 10px;
    }
    :global(.page-content > .stats-strip),
    :global(.page-content > .tools-bar),
    :global(.sessions-main > h2),
    :global(.sessions-main > div:not(.chat-tab-layout)) {
      display: none !important;
    }
    :global(.page-content:has(.sessions-layout.mobile-detail-open)) {
      padding: 0 !important;
      min-height: auto;
    }
    :global(.page-content > .sessions-layout.mobile-detail-open) {
      gap: 0;
      margin-top: 60px;
      margin-bottom: 72px;
      margin-bottom: calc(72px + env(safe-area-inset-bottom));
    }
  }
</style>
