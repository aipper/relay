<script lang="ts">
  import { tick } from "svelte";

  export let outputAutoScroll: boolean = false;
  export let selectedRunId: string = "";
  export let status: string = "";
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
  export let onOpenInputModal: (text?: string) => void = () => {};
  export let onOutputScroll: (atBottom: boolean) => void = () => {};
  export let onSearchKeydown: (e: KeyboardEvent) => void = () => {};

  let outputSearchInputEl: HTMLInputElement;
  let outputFeedEl: HTMLDivElement;

  const OUTPUT_BOTTOM_THRESHOLD = 8;

  function outputAtBottom(el: HTMLDivElement): boolean {
    return el.scrollHeight - el.scrollTop - el.clientHeight <= OUTPUT_BOTTOM_THRESHOLD;
  }

  async function scrollOutputToBottom(): Promise<void> {
    await tick();
    const el = outputFeedEl;
    if (!el || !outputAutoScroll) return;
    el.scrollTop = el.scrollHeight;
    onOutputScroll(true);
  }

  async function scrollToCurrentOutputMatch(): Promise<void> {
    const m = outputSearchMatches[outputSearchCursor];
    if (!m) return;
    await tick();
    document.getElementById(m.id)?.scrollIntoView({ block: "center" });
  }

  function handleOutputScroll(): void {
    if (!outputFeedEl) return;
    onOutputScroll(outputAtBottom(outputFeedEl));
  }

  $: if (outputAutoScroll && outputFeedEl) {
    const _outputKey = `${selectedRunId}:${outputDisplayText.length}:${outputHtml.length}`;
    void scrollOutputToBottom();
  }

  $: if (outputSearchActive && outputSearchMatches.length) {
    const _matchKey = `${outputSearchCursor}:${outputSearchMatches.length}`;
    void scrollToCurrentOutputMatch();
  }
</script>

<div class="output-toolbar">
  <div class="output-searchbar">
    <input
      bind:this={outputSearchInputEl}
      bind:value={outputSearchText}
      on:keydown={onSearchKeydown}
      placeholder="搜索输出"
    />
    <button on:click={onRunOutputSearch} disabled={!outputSearchText.trim()}>搜索</button>
    <button on:click={onPrevOutputMatch} disabled={outputSearchMatches.length === 0}>↑</button>
    <button on:click={onNextOutputMatch} disabled={outputSearchMatches.length === 0}>↓</button>
    {#if outputSearchActive}
      <div class="output-count">
        {outputSearchMatches.length === 0 ? "0/0" : `${outputSearchCursor + 1}/${outputSearchMatches.length}`}
      </div>
    {/if}
    <button on:click={onClearOutputSearch} disabled={!outputSearchText && !outputSearchActive}>清空</button>
  </div>
  <div class="output-actions">
    <button on:click={onToggleOutputAutoScroll} disabled={!selectedRunId}>
      {outputAutoScroll ? "暂停" : "继续"}
    </button>
    {#if !outputAutoScroll && !outputIsAtBottom}
      <button on:click={onJumpToLatest} disabled={!selectedRunId}>跳到最新</button>
    {/if}
    <button on:click={onCopyOutput} disabled={!outputDisplayText}>复制输出</button>
  </div>
</div>
<div class="output-feed-wrap">
  <div class="output-feed" bind:this={outputFeedEl} on:scroll={handleOutputScroll}>
    {#if outputSearchActive}
      <pre class="output-pre">{@html outputHtml}</pre>
    {:else}
      <pre class="output-pre">{outputDisplayText}</pre>
    {/if}
  </div>
  {#if !outputAutoScroll}
    <button class="paused-badge" on:click={onResumeOutputAutoScroll} type="button">已暂停</button>
  {/if}
</div>

<div class="detail-input">
  <button class="secondary" on:click={() => onQueueStdin("\x03")} disabled={!selectedRunId || status !== "connected"} type="button">
    Ctrl+C
  </button>
  <button class="secondary" on:click={onOpenInputModal} disabled={!selectedRunId || status !== "connected"} type="button">
    输入
  </button>
</div>

<style>
  .output-toolbar {
    margin-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .output-searchbar {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }

  .output-searchbar input {
    flex: 1;
    min-width: 160px;
    border-radius: 999px;
  }

  .output-count {
    font-size: 12px;
    color: var(--muted);
    font-weight: 800;
    padding: 0 4px;
  }

  .output-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }

  .output-feed-wrap {
    margin-top: 10px;
    position: relative;
  }

  .output-feed {
    max-height: clamp(320px, 60vh, 720px);
    overflow: auto;
    border-radius: var(--radius-lg);
    border: 1px solid var(--border);
    background: var(--surface-muted);
    padding: 0;
  }

  .output-pre {
    margin: 0;
    border: none;
    border-radius: 0;
    background: transparent;
    max-height: none;
  }

  .paused-badge {
    position: absolute;
    top: 10px;
    right: 10px;
    border-radius: 999px;
    padding: 6px 10px;
    font-size: 12px;
    font-weight: 900;
    border: 1px solid color-mix(in srgb, var(--warning) 35%, var(--border));
    background: color-mix(in srgb, var(--warning) 14%, var(--surface));
    color: color-mix(in srgb, var(--warning) 72%, var(--text));
  }

  :global(.out-mark) {
    background: rgba(245, 158, 11, 0.35);
    color: inherit;
    border-radius: 4px;
    padding: 0 1px;
  }

  :global(.out-mark.current) {
    background: rgba(245, 158, 11, 0.7);
  }

  .detail-input {
    margin-top: 12px;
    display: flex;
    gap: 8px;
    align-items: center;
  }
</style>
