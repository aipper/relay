<script lang="ts">
  import { onMount, tick } from "svelte";
  import BlocksRenderer from "./BlocksRenderer.svelte";

  let {
    uiBlocks = [] as any[],
    selectedRun = null as any,
    renderMarkdownBasic = ((src: string) => "") as (src: string) => string,
    formatAbsTime = ((ts: string) => "") as (ts: string) => string,
    copyText = ((text: string) => {}) as (text: string) => void,
    selectedRunId = "",
    selectedOutput = "",
    tailLines = ((text: string, n: number) => "") as (text: string, n: number) => string,
    onSendMessage = ((text: string) => {}) as (text: string) => void,
  } = $props();

  let feedEl: HTMLDivElement;
  let autoScroll = true;

  let quickOptions = $derived.by(() => {
    if (uiBlocks.length === 0) return [];
    const last = uiBlocks[uiBlocks.length - 1];
    if (!last || (last.role !== "assistant" && last.kind === "tool.result")) return [];
    const text = (last.text ?? last.result_details ?? "") as string;
    if (!text) return [];
    return extractOptions(text);
  });

  function extractOptions(text: string): string[] {
    const lines = text.split("\n");
    const out: string[] = [];
    for (const line of lines) {
      const trimmed = line.trim();
      if (!trimmed) continue;
      if (/^\s/.test(line)) continue;
      const m1 = trimmed.match(/^(?:\d+)[.)]\s+(.+)/);
      if (m1?.[1]) { out.push(m1[1]); continue; }
      const m2 = trimmed.match(/^[-*]\s+(.+)/);
      if (m2?.[1]) { out.push(m2[1]); continue; }
      const m3 = trimmed.match(/^([A-Za-z\u4e00-\u9fff][\w\u4e00-\u9fff]*)[:：]\s*(.+)/);
      if (m3?.[1] && m3[2]) { out.push(m3[1] + '：' + m3[2]); continue; }
    }
    return out.slice(0, 8);
  }

  onMount(() => {
    scrollToBottom();
  });

  $effect(() => {
    const n = uiBlocks.length;
    if (n > 0 && autoScroll) {
      tick().then(() => scrollToBottom());
    }
  });

  function scrollToBottom() {
    if (!feedEl) return;
    feedEl.scrollTop = feedEl.scrollHeight;
  }

  function handleScroll() {
    if (!feedEl) return;
    const threshold = 80;
    autoScroll = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight < threshold;
  }
</script>

<div class="chat-feed" bind:this={feedEl} onscroll={handleScroll}>
  {#if uiBlocks.length === 0}
    <div class="empty-feed">
      <p>消息将在对话中显示</p>
    </div>
  {:else}
    <BlocksRenderer
      blocks={uiBlocks}
      runTool={selectedRun?.tool ?? ""}
      {renderMarkdownBasic}
      {formatAbsTime}
      {copyText}
    />
  {/if}

  {#if quickOptions.length > 0}
    <div class="quick-options">
      {#each quickOptions as opt, i (i)}
        <button class="opt-btn" onclick={() => onSendMessage(opt)} type="button">
          {opt}
        </button>
      {/each}
    </div>
  {/if}
</div>

{#if !autoScroll && uiBlocks.length > 0}
  <button class="scroll-btn" onclick={scrollToBottom} type="button">↓ 最新</button>
{/if}

<style>
  .chat-feed {
    margin-top: 12px;
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    border-radius: 16px;
    border: 1px solid var(--border);
    background: var(--bg);
    padding: 12px 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .empty-feed {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 40px 16px;
    color: var(--text-dim);
    gap: 12px;
    text-align: center;
  }

  .empty-feed p {
    margin: 0;
    font-size: 14px;
  }

  .scroll-btn {
    position: fixed;
    bottom: 96px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 20;
    padding: 8px 16px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
  }

  .scroll-btn:hover {
    border-color: var(--accent-bright);
    color: var(--accent-bright);
  }

  .quick-options {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }

  .opt-btn {
    padding: 8px 14px;
    border-radius: 999px;
    border: 1px solid var(--user-bubble-border);
    background: var(--user-bubble-bg);
    color: var(--accent-bright);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    transition: filter 150ms ease;
  }

  .opt-btn:hover {
    filter: brightness(1.15);
  }

  :global(.chat-row) {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 10px 0;
    width: 100%;
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
  }

  :global(.chat-row > *) {
    min-width: 0;
    max-width: 100%;
  }

  :global(.chat-row[data-role="assistant"]) {
    align-items: flex-start;
  }

  :global(.chat-row[data-role="user"]) {
    align-items: flex-end;
  }

  :global(.chat-row[data-role="system"]) {
    align-items: center;
    text-align: center;
  }

  :global(.chat-bubble) {
    position: relative;
    max-width: 78%;
    min-width: 0;
    box-sizing: border-box;
    padding: 10px 14px;
    border-radius: 18px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    word-break: break-word;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    line-height: 1.55;
    font-size: 14px;
  }

  :global(.chat-bubble p),
  :global(.chat-bubble code) {
    overflow-wrap: anywhere;
    word-break: break-word;
    min-width: 0;
    max-width: 100%;
  }

  :global(.chat-bubble pre) {
    overflow-x: auto;
    max-width: 100%;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    word-break: break-word;
  }

  :global(.chat-bubble[data-role="assistant"]) {
    background: var(--surface);
    border-bottom-left-radius: 6px;
    align-self: flex-start;
  }

  :global(.chat-bubble[data-role="user"]) {
    background: var(--user-bubble-bg);
    border-color: var(--user-bubble-border);
    border-bottom-right-radius: 6px;
    align-self: flex-end;
  }

  :global(.chat-bubble:hover .copy-btn) {
    opacity: 1;
  }

  :global(.copy-btn) {
    position: absolute;
    top: 6px;
    right: 6px;
    opacity: 0;
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 4px;
    cursor: pointer;
    color: var(--text-dim);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: opacity 150ms ease, color 150ms ease;
    z-index: 2;
  }

  :global(.copy-btn:active),
  :global(.copy-btn:focus-visible) {
    opacity: 1;
    color: var(--accent-bright);
  }

  :global(.chat-system) {
    max-width: 78%;
    font-size: 12px;
    color: var(--text-dim);
    word-break: break-word;
  }

  :global(.chat-ts) {
    font-size: 11px;
    color: var(--text-dim);
  }

  :global(.tool-card) {
    width: 100%;
    border-radius: 14px;
    border: 1px solid var(--border);
    background: var(--surface);
    padding: 10px 12px;
    text-align: left;
  }

  :global(.tool-card summary) {
    cursor: pointer;
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    list-style: none;
  }

  :global(.tool-card summary::-webkit-details-marker) {
    display: none;
  }

  :global(.tool-card-body) {
    margin-top: 8px;
    text-align: left;
  }

  :global(.tool-card-actions) {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    margin-bottom: 10px;
  }

  :global(.tool-card-label) {
    font-size: 12px;
    color: var(--text-dim);
    margin-bottom: 6px;
  }

  :global(.tool-json) {
    margin: 0;
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
    font-size: 12px;
    white-space: pre-wrap;
    word-break: break-word;
    overflow: auto;
    max-height: 240px;
  }

  /* Mobile compact execution strip: tighter feed + tool/thinking blocks,
     single-line status rows with ellipsis. Desktop untouched. */
  @media (max-width: 767px) {
    .chat-feed {
      margin-top: 8px;
      padding: 8px 8px 12px;
      border-radius: 12px;
    }
    :global(.chat-row) {
      gap: 2px;
      margin: 6px 0;
    }
    :global(.chat-bubble) {
      padding: 8px 12px;
      font-size: 13.5px;
      line-height: 1.5;
    }
    :global(.tool-card) {
      padding: 6px 8px;
      border-radius: 10px;
    }
    :global(.tool-card summary) {
      gap: 6px;
      flex-wrap: nowrap;
      overflow: hidden;
    }
    :global(.tool-card-body) {
      margin-top: 6px;
    }
    :global(.tool-card-actions) {
      gap: 6px;
      margin-bottom: 6px;
    }
    :global(.tool-card-label) {
      margin-bottom: 4px;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    :global(.chat-ts) {
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .quick-options {
      gap: 6px;
      margin-top: 8px;
      padding-top: 8px;
    }
  }
</style>
