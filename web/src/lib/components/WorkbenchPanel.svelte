<script lang="ts">
  import OutputView from "./OutputView.svelte";
  import TodoPanel from "./TodoPanel.svelte";
  import { todoStatusState } from "../stores/utils";

  type WorkbenchTab = "files" | "diff" | "terminal" | "todos";

  export let cwd: string = "";
  export let selectedRunId: string = "";
  export let status: string = "";
  export let isDrawer: boolean = false;
  export let onClose: () => void = () => {};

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

  export let outputAutoScroll: boolean = false;
  export let outputSearchText: string = "";
  export let outputSearchMatches: any[] = [];
  export let outputSearchCursor: number = 0;
  export let outputSearchActive: boolean = false;
  export let outputHtml: string = "";
  export let outputDisplayText: string = "";
  export let outputIsAtBottom: boolean = false;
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
  export let onOpenInputModal: (text?: string) => void = () => {};

  export let todos: any[] = [];
  export let todoText: string = "";
  export let todoSuggestions: string[] = [];
  export let structuredTodos: any[] | null = null;
  export let onAddTodo: (text: string) => void = () => {};
  export let onToggleTodo: (id: string) => void = () => {};
  export let onRemoveTodo: (id: string) => void = () => {};

  const TAB_KEY = "relay:workbench-tab";
  let activeTab: WorkbenchTab = "files";
  try {
    const saved = localStorage.getItem(TAB_KEY);
    if (saved === "files" || saved === "diff" || saved === "terminal" || saved === "todos") activeTab = saved;
  } catch { /* private mode */ }

  function setTab(tab: WorkbenchTab) {
    activeTab = tab;
    try { localStorage.setItem(TAB_KEY, tab); } catch { /* ignore */ }
  }

  function onTabKeydown(ev: KeyboardEvent, current: WorkbenchTab) {
    const order: WorkbenchTab[] = ["files", "diff", "terminal", "todos"];
    const idx = order.indexOf(current);
    if (ev.key === "ArrowRight" || ev.key === "ArrowLeft") {
      ev.preventDefault();
      const next = order[(idx + (ev.key === "ArrowRight" ? 1 : order.length - 1)) % order.length];
      setTab(next);
      const el = document.getElementById(`wb-tab-${next}`) as HTMLButtonElement | null;
      el?.focus();
    }
  }

  let connected = false;
  let canAct = false;
  let cwdLabel = "";
  let openTodoCount = 0;
  $: connected = status === "connected" && Boolean(selectedRunId);
  $: canAct = connected;
  $: cwdLabel = cwd ? (cwd.split("/").filter(Boolean).pop() || cwd) : "";
  $: openTodoCount = structuredTodos !== null
    ? structuredTodos.filter((t: any) => {
        const st = todoStatusState(t.status);
        return st === "pending" || st === "in_progress";
      }).length
    : todos.filter((t) => !t.done).length;
  const tabs: { id: WorkbenchTab; label: string }[] = [
    { id: "files", label: "文件" },
    { id: "diff", label: "Diff" },
    { id: "terminal", label: "终端" },
    { id: "todos", label: "待办" },
  ];
</script>

<aside class="workbench-panel" data-testid="workbench-pane" aria-label="会话工作台">
  <header class="wb-head">
    <div class="wb-title-wrap">
      <span class="wb-title">工作台</span>
      {#if cwdLabel}
        <span class="wb-sub" title={cwd}>{cwdLabel}</span>
      {/if}
    </div>
    <button class="wb-close" type="button" data-testid="workbench-close" on:click={onClose} aria-label="关闭工作台" title="关闭工作台">
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
        <path d="M6 6l12 12M18 6L6 18"/>
      </svg>
    </button>
  </header>

  <div class="wb-tabs" role="tablist" aria-label="工作台视图">
    {#each tabs as tab (tab.id)}
      <button
        id={`wb-tab-${tab.id}`}
        class="wb-tab"
        class:active={activeTab === tab.id}
        type="button"
        role="tab"
        aria-selected={activeTab === tab.id}
        aria-controls={`wb-panel-${tab.id}`}
        tabindex={activeTab === tab.id ? 0 : -1}
        data-testid={`wb-tab-${tab.id}`}
        on:click={() => setTab(tab.id)}
        on:keydown={(e) => onTabKeydown(e, tab.id)}
      >
        <span>{tab.label}</span>
        {#if tab.id === "todos" && openTodoCount > 0}
          <span class="wb-count">{openTodoCount}</span>
        {/if}
      </button>
    {/each}
  </div>

  <div class="wb-body">
    {#if activeTab === "files"}
      <section id="wb-panel-files" class="wb-panel" role="tabpanel" aria-labelledby="wb-tab-files">
        <div class="wb-section">
          <label class="wb-label" for="wb-file-path">读取文件（run cwd）</label>
          <div class="wb-form-row">
            <input id="wb-file-path" class="wb-input" bind:value={filePath} placeholder="README.md" on:keydown={(e) => { if (e.key === "Enter" && canAct) onFetchFile(); }} />
            <button class="wb-btn primary" type="button" on:click={onFetchFile} disabled={!canAct}>读取</button>
          </div>
          {#if fileError}
            <div class="wb-error" role="alert">{fileError}</div>
          {/if}
          <pre class="wb-pre" data-testid="wb-file-content">{fileContent || (fileError ? "读取失败" : "输入路径后读取")}</pre>
        </div>

        <div class="wb-section">
          <label class="wb-label" for="wb-file-search">搜索内容（run cwd）</label>
          <div class="wb-form-row">
            <input id="wb-file-search" class="wb-input" bind:value={searchQuery} placeholder="TODO" on:keydown={(e) => { if (e.key === "Enter" && canAct) onSearchFiles(); }} />
            <button class="wb-btn" type="button" on:click={onSearchFiles} disabled={!canAct}>搜索</button>
          </div>
          {#if searchError}
            <div class="wb-error" role="alert">{searchError}</div>
          {/if}
          {#if searchMatches.length === 0}
            <div class="wb-empty">暂无匹配</div>
          {:else}
            {#if searchTruncated}
              <div class="wb-warn" role="status">结果已截断，仅显示前部分</div>
            {/if}
            <ul class="wb-matches">
              {#each searchMatches as m (m.path + ":" + m.line + ":" + m.column)}
                <li class="wb-match">
                  <code>{m.path}:{m.line}:{m.column}</code>
                  <span>{m.text}</span>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      </section>
    {:else if activeTab === "diff"}
      <section id="wb-panel-diff" class="wb-panel" role="tabpanel" aria-labelledby="wb-tab-diff">
        <div class="wb-section">
          <div class="wb-row-between">
            <span class="wb-label">Git 变更（run cwd）</span>
            <div class="wb-inline-actions">
              <button class="wb-btn" type="button" on:click={onFetchGitStatus} disabled={!canAct}>状态</button>
              <button class="wb-btn primary" type="button" on:click={onFetchGitDiff} disabled={!canAct}>差异</button>
            </div>
          </div>
          <label class="wb-label" for="wb-diff-path">Diff 路径（可选，相对）</label>
          <div class="wb-form-row">
            <input id="wb-diff-path" class="wb-input" bind:value={gitDiffPath} placeholder="src/main.rs" on:keydown={(e) => { if (e.key === "Enter" && canAct) onFetchGitDiff(); }} />
          </div>
          {#if gitError}
            <div class="wb-error" role="alert">{gitError}</div>
          {/if}
          <div class="wb-subhead">状态</div>
          <pre class="wb-pre compact" data-testid="wb-git-status">{gitStatus || "暂无变更"}</pre>
          <div class="wb-subhead">差异</div>
          <pre class="wb-pre diff" data-testid="wb-git-diff">{gitDiff || "暂无变更"}</pre>
        </div>
      </section>
    {:else if activeTab === "terminal"}
      <section id="wb-panel-terminal" class="wb-panel terminal" role="tabpanel" aria-labelledby="wb-tab-terminal">
        {#if !connected}
          <div class="wb-empty">连接后可查看终端输出</div>
        {:else}
          <OutputView
            {outputAutoScroll}
            {selectedRunId}
            {status}
            {outputSearchText}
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
            {onOpenInputModal}
            {onOutputScroll}
            {onSearchKeydown}
          />
        {/if}
      </section>
    {:else}
      <section id="wb-panel-todos" class="wb-panel" role="tabpanel" aria-labelledby="wb-tab-todos">
        <div class="wb-todo-wrap">
          {#if structuredTodos === null && todos.length === 0 && todoSuggestions.length === 0}
            <div class="wb-empty">暂无待办</div>
          {/if}
          <TodoPanel
            {todos}
            {todoText}
            {todoSuggestions}
            {structuredTodos}
            {selectedRunId}
            {onAddTodo}
            {onToggleTodo}
            {onRemoveTodo}
          />
        </div>
      </section>
    {/if}
  </div>
</aside>

<style>
  .workbench-panel {
    min-width: 0;
    min-height: 0;
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--surface-2) 36%, var(--surface));
    color: var(--text);
  }

  .wb-head {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 44px;
    padding: 8px 10px 6px 12px;
    border-bottom: 1px solid var(--border);
  }

  .wb-title-wrap {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .wb-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
    flex: 0 0 auto;
  }

  .wb-sub {
    font-size: 11px;
    color: var(--text-dim);
    font-family: "Geist Mono", ui-monospace, SFMono-Regular, Menlo, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .wb-close {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border-radius: 9px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
  }

  .wb-close:hover {
    border-color: var(--border);
    background: var(--surface);
    color: var(--text);
  }

  .wb-close:focus-visible,
  .wb-tab:focus-visible,
  .wb-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .wb-tabs {
    flex: 0 0 auto;
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 4px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
  }

  .wb-tab {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-width: 0;
    height: 32px;
    padding: 0 6px;
    border-radius: 8px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-dim);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }

  .wb-tab:hover {
    background: color-mix(in srgb, var(--surface) 60%, transparent);
    color: var(--text);
  }

  .wb-tab.active {
    border-color: var(--border);
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow-sm);
  }

  .wb-count {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    font-size: 10px;
    font-weight: 700;
  }

  .wb-body {
    flex: 1 1 auto;
    min-height: 0;
    overflow: hidden;
  }

  .wb-panel {
    height: 100%;
    box-sizing: border-box;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }

  .wb-panel.terminal {
    padding: 10px;
  }

  .wb-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .wb-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-dim);
  }

  .wb-subhead {
    margin-top: 2px;
    font-size: 11px;
    font-weight: 700;
    color: var(--text-dim);
  }

  .wb-form-row {
    display: flex;
    gap: 6px;
    min-width: 0;
  }

  .wb-input {
    flex: 1 1 auto;
    min-width: 0;
    height: 32px;
    box-sizing: border-box;
    padding: 0 10px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 12px;
  }

  .wb-input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .wb-btn {
    flex: 0 0 auto;
    min-width: 52px;
    height: 32px;
    padding: 0 10px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .wb-btn:hover:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent-bright);
  }

  .wb-btn.primary {
    border-color: color-mix(in srgb, var(--accent) 55%, var(--border));
    background: color-mix(in srgb, var(--accent) 12%, var(--surface));
    color: color-mix(in srgb, var(--accent) 66%, var(--text));
  }

  .wb-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
    transform: none;
  }

  .wb-row-between {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .wb-inline-actions {
    display: flex;
    gap: 6px;
  }

  .wb-pre {
    margin: 0;
    min-width: 0;
    max-width: 100%;
    max-height: 220px;
    overflow: auto;
    box-sizing: border-box;
    padding: 10px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    font-family: "Geist Mono", ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    line-height: 1.55;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .wb-pre.compact {
    max-height: 120px;
  }

  .wb-pre.diff {
    max-height: 46vh;
  }

  .wb-error,
  .wb-warn {
    padding: 7px 9px;
    border-radius: 8px;
    font-size: 12px;
    line-height: 1.45;
    overflow-wrap: anywhere;
  }

  .wb-error {
    border: 1px solid color-mix(in srgb, var(--danger) 35%, var(--border));
    background: color-mix(in srgb, var(--danger) 9%, transparent);
    color: var(--danger);
  }

  .wb-warn {
    border: 1px solid color-mix(in srgb, var(--warning) 35%, var(--border));
    background: color-mix(in srgb, var(--warning) 9%, transparent);
    color: color-mix(in srgb, var(--warning) 72%, var(--text));
  }

  .wb-empty {
    padding: 14px 10px;
    border: 1px dashed var(--border);
    border-radius: 9px;
    color: var(--text-dim);
    font-size: 12px;
    text-align: center;
  }

  .wb-matches {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .wb-match {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding: 7px 9px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    font-size: 11px;
    overflow-wrap: anywhere;
  }

  .wb-match:hover {
    background: color-mix(in srgb, var(--surface-2) 60%, var(--surface));
  }

  .wb-match code {
    color: var(--accent-bright);
    font-family: "Geist Mono", ui-monospace, monospace;
    font-size: 10px;
  }

  .wb-match span {
    color: var(--text);
  }

  .wb-todo-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .wb-todo-wrap :global(h2) {
    display: none;
  }

  .wb-todo-wrap :global(input:not([type="checkbox"])) {
    flex: 1 1 auto;
    min-width: 0;
    height: 32px;
    box-sizing: border-box;
    padding: 0 10px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 12px;
  }

  .wb-todo-wrap :global(input:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .wb-todo-wrap :global(button) {
    min-height: 30px;
    padding: 0 10px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .wb-todo-wrap :global(button:hover:not(:disabled)) {
    border-color: var(--accent);
    color: var(--accent-bright);
  }

  .wb-todo-wrap :global(button:disabled) {
    opacity: 0.55;
    cursor: not-allowed;
    transform: none;
  }

  .wb-todo-wrap :global(ul) {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .wb-todo-wrap :global(li) {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    padding: 7px 8px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    font-size: 12px;
    color: var(--text);
  }

  .wb-todo-wrap :global(label) {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    overflow-wrap: anywhere;
  }

  .wb-todo-wrap :global(li > div) {
    background: var(--bg) !important;
    border-radius: 8px;
    color: var(--text);
  }

  .wb-todo-wrap :global(strong) {
    display: block;
    margin-bottom: 4px;
    color: var(--text);
    font-size: 11px;
  }

  .wb-todo-wrap :global(.structured-item) {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    align-items: start;
    gap: 7px;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
  }

  .wb-todo-wrap :global(.wb-panel .terminal) {
    padding: 0;
  }

  .wb-panel.terminal :global(.output-toolbar) {
    margin-top: 0;
    gap: 6px;
  }

  .wb-panel.terminal :global(.output-searchbar) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto auto auto;
    gap: 4px;
    align-items: center;
    width: 100%;
  }

  .wb-panel.terminal :global(.output-searchbar input) {
    min-width: 0;
    width: 100%;
    height: 30px;
    box-sizing: border-box;
    padding: 0 8px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 12px;
    box-shadow: none;
  }

  .wb-panel.terminal :global(.output-toolbar button) {
    min-width: 0;
    min-height: 30px;
    height: 30px;
    padding: 0 7px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 11px;
    font-weight: 600;
    box-shadow: none;
    white-space: nowrap;
  }

  .wb-panel.terminal :global(.output-toolbar button:hover:not(:disabled)) {
    border-color: var(--accent);
    color: var(--accent-bright);
  }

  .wb-panel.terminal :global(.output-toolbar button:disabled) {
    opacity: 0.55;
    cursor: not-allowed;
    transform: none;
  }

  .wb-panel.terminal :global(.output-actions) {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }

  .wb-panel.terminal :global(.output-count) {
    font-size: 11px;
    color: var(--text-dim);
    font-weight: 600;
  }

  .wb-panel.terminal :global(.output-feed) {
    min-height: 220px;
    max-height: 46vh;
    margin-top: 6px;
    border-radius: var(--radius-md);
    background: var(--bg);
  }

  .wb-panel.terminal :global(.output-pre) {
    font-size: 11px;
    line-height: 1.55;
    color: var(--text);
  }

  .wb-panel.terminal :global(.paused-badge) {
    border-color: color-mix(in srgb, var(--warning) 35%, var(--border));
    background: color-mix(in srgb, var(--warning) 14%, var(--surface));
    color: color-mix(in srgb, var(--warning) 72%, var(--text));
  }

  .wb-panel.terminal :global(.detail-input) {
    margin-top: 8px;
  }

  @media (max-width: 640px) {
    .wb-panel {
      padding: 10px;
    }
    .wb-title {
      font-size: 15px;
    }
    .wb-sub {
      font-size: var(--fs-meta);
    }
    .wb-tab {
      height: 40px;
      font-size: var(--fs-ui);
    }
    .wb-count {
      font-size: var(--fs-micro);
    }
    .wb-label,
    .wb-subhead {
      font-size: var(--fs-meta);
    }
    .wb-input,
    .wb-todo-wrap :global(input:not([type="checkbox"])) {
      font-size: var(--fs-input);
    }
    .wb-btn {
      height: 40px;
      min-height: 40px;
      font-size: 13px;
    }
    .wb-close {
      width: 40px;
      height: 40px;
    }
    .wb-empty,
    .wb-error,
    .wb-warn {
      font-size: 13px;
    }
    .wb-pre {
      font-size: var(--fs-meta);
    }
    .wb-match {
      font-size: var(--fs-meta);
    }
    .wb-match code {
      font-size: var(--fs-micro);
    }
    .wb-todo-wrap :global(button) {
      min-height: 40px;
      font-size: 13px;
    }
    .wb-todo-wrap :global(li) {
      font-size: 13px;
    }
    .wb-todo-wrap :global(strong) {
      font-size: var(--fs-meta);
    }
    .wb-panel.terminal :global(.output-searchbar input) {
      height: 36px;
      font-size: var(--fs-input);
      padding: 0 8px;
    }
    .wb-panel.terminal :global(.output-toolbar button) {
      height: 36px;
      min-height: 36px;
      padding: 0 8px;
      font-size: 13px;
    }
    .wb-panel.terminal :global(.output-count) {
      font-size: var(--fs-meta);
    }
    .wb-panel.terminal :global(.output-feed) {
      min-height: 180px;
    }
    .wb-panel.terminal :global(.output-pre) {
      font-size: var(--fs-meta);
    }
  }

  /* Paper & Ink refinements (WEB-087) */
  .workbench-panel {
    border: 0;
    border-radius: 0;
    background: var(--surface);
  }

  .wb-head {
    min-height: 44px;
    padding: 14px 14px 6px 16px;
    border-bottom: 0;
  }

  .wb-title {
    font-weight: 610;
    letter-spacing: -0.01em;
  }

  .wb-sub {
    font-family: var(--font-mono);
  }

  .wb-close {
    width: 28px;
    height: 28px;
    border-radius: 6px;
  }

  .wb-close:hover {
    border-color: transparent;
    background: var(--surface-2);
  }

  .wb-tabs {
    gap: 12px;
    padding: 0 16px;
    border-bottom: 1px solid var(--border);
  }

  .wb-tab {
    height: 36px;
    padding: 0 2px;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: var(--text-dim);
    font-weight: 540;
    box-shadow: inset 0 -2px 0 transparent;
  }

  .wb-tab:hover {
    background: transparent;
    color: var(--text);
  }

  .wb-tab.active {
    border: 0;
    background: transparent;
    color: var(--text);
    box-shadow: inset 0 -2px 0 var(--accent-bright);
  }

  .wb-count {
    min-width: 0;
    height: auto;
    padding: 0;
    border-radius: 0;
    background: transparent;
    color: color-mix(in srgb, var(--warning) 82%, var(--text));
    font-size: 10.5px;
    font-weight: 560;
  }

  .wb-panel {
    padding: 14px 16px 18px;
    gap: 16px;
  }

  .wb-panel.terminal {
    padding: 12px 14px;
  }

  .wb-label,
  .wb-subhead {
    font-size: 11px;
    font-weight: 540;
    color: var(--text-dim);
  }

  .wb-input {
    border-radius: 8px;
    background: var(--surface-2);
  }

  .wb-btn {
    border-radius: 7px;
    background: transparent;
    color: var(--text);
    font-weight: 530;
  }

  .wb-btn:hover:not(:disabled) {
    border-color: var(--border-strong);
    background: var(--surface-2);
    color: var(--text);
  }

  .wb-btn.primary {
    border-color: color-mix(in srgb, var(--accent) 86%, #000);
    background: var(--accent);
    color: #fff;
  }

  .wb-btn.primary:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 88%, #000);
    color: #fff;
  }

  .wb-pre {
    border-radius: 8px;
    border-color: var(--border);
    background: var(--surface-2);
    font-family: var(--font-mono);
    line-height: 1.6;
  }

  .wb-empty {
    padding: 18px 10px;
    border: 0;
    border-radius: 8px;
    background: color-mix(in srgb, var(--surface-2) 40%, transparent);
  }

  .wb-match {
    padding: 7px 8px;
    border: 0;
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    background: transparent;
  }

  .wb-match:hover {
    background: var(--surface-2);
  }

  .wb-match code {
    font-family: var(--font-mono);
  }

  .wb-error,
  .wb-warn {
    border-radius: 7px;
    border: 0;
    border-left: 2px solid currentColor;
  }

  @media (max-width: 767px) {
    .wb-head {
      padding: 12px 12px 6px 14px;
    }

    .wb-tabs {
      padding: 0 12px;
    }

    .wb-tab {
      height: 40px;
    }

    .wb-close {
      width: 40px;
      height: 40px;
      border-radius: 8px;
    }

    .wb-label,
    .wb-subhead {
      font-size: var(--fs-meta);
    }

    .wb-count {
      font-size: var(--fs-micro);
    }

    .wb-panel {
      padding: 14px;
    }
  }

</style>
