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
  <div class="feed-column">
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
</div>

{#if !autoScroll && uiBlocks.length > 0}
  <button class="scroll-btn" onclick={scrollToBottom} type="button">↓ 最新</button>
{/if}

<style>
  .chat-feed {
    margin-top: var(--s-3);
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--bg);
    padding: var(--s-4);
    box-sizing: border-box;
  }

  .feed-column {
    width: 100%;
    max-width: 72ch;
    margin: 0 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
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
  }

  .opt-btn:hover {
    filter: brightness(1.15);
  }

  @media (max-width: 767px) {
    .chat-feed {
      margin-top: var(--s-2);
      padding: var(--s-2);
      border-radius: 10px;
    }
    .quick-options {
      gap: 6px;
      margin-top: 8px;
      padding-top: 8px;
    }
  }
</style>
