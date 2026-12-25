<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import BlocksRenderer from "./BlocksRenderer.svelte";
  import type { UiBlock } from "../blocks/types";

  const INITIAL_WINDOW_BLOCKS = 150;
  const EARLIER_STEP_BLOCKS = 150;
  const INITIAL_RENDER_BATCH = 40;
  const RENDER_BATCH = 40;

  let {
    uiBlocks = [] as UiBlock[],
    selectedRun = null as any,
    renderMarkdownBasic = ((src: string) => "") as (src: string) => string,
    formatAbsTime = ((ts: string) => "") as (ts: string) => string,
    copyText = ((text: string) => {}) as (text: string) => void,
    selectedRunId = "",
    selectedOutput = "",
    tailLines = ((text: string, n: number) => "") as (text: string, n: number) => string,
    hasOlderMessages = false,
    loadingEarlierMessages = false,
    onLoadEarlierMessages = (() => {}) as () => void | Promise<void>,
    onSendMessage = ((text: string) => {}) as (text: string) => void,
  } = $props();

  let feedEl: HTMLDivElement;
  let autoScroll = $state(true);
  let visibleCount = $state(INITIAL_WINDOW_BLOCKS);
  let progressiveCount = $state(INITIAL_RENDER_BATCH);
  let localLoading = $state(false);
  let lastRunId = "";

  let visibleBlocks = $derived(uiBlocks.slice(Math.max(0, uiBlocks.length - visibleCount)));
  let hiddenCount = $derived(Math.max(0, uiBlocks.length - visibleBlocks.length));
  let loadingEarlier = $derived(localLoading || loadingEarlierMessages);
  let renderedBlocks = $derived(visibleBlocks.slice(Math.max(0, visibleBlocks.length - progressiveCount)));

  let quickOptions = $derived.by(() => {
    if (uiBlocks.length === 0) return [];
    const last = uiBlocks[uiBlocks.length - 1];
    if (!last || (last.role !== "assistant" && last.kind === "tool.result")) return [];
    const text = (last.text ?? ("result_details" in last ? last.result_details : "") ?? "") as string;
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


  $effect(() => {
    if (selectedRunId !== lastRunId) {
      lastRunId = selectedRunId;
      visibleCount = INITIAL_WINDOW_BLOCKS;
      progressiveCount = INITIAL_RENDER_BATCH;
      autoScroll = true;
    }
  });

  $effect(() => {
    const blocks = renderedBlocks;
    if (blocks.length > 0 && autoScroll) {
      tick().then(() => scrollToBottom());
    }
  });

  $effect(() => {
    const pending = Math.max(0, visibleBlocks.length - renderedBlocks.length);
    if (pending <= 0) return;
    const id = requestAnimationFrame(() => {
      progressiveCount = Math.min(visibleBlocks.length, progressiveCount + RENDER_BATCH);
    });
    return () => cancelAnimationFrame(id);
  });

  function scrollToBottom() {
    if (!feedEl) return;
    feedEl.scrollTop = feedEl.scrollHeight;
  }

  let scrollRaf = 0;
  function handleScroll() {
    if (scrollRaf) return;
    scrollRaf = requestAnimationFrame(() => {
      scrollRaf = 0;
      if (!feedEl) return;
      const threshold = 80;
      autoScroll = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight < threshold;
    });
  }

  onDestroy(() => {
    if (scrollRaf) cancelAnimationFrame(scrollRaf);
  });

  async function handleLoadEarlier() {
    if (loadingEarlier) return;
    autoScroll = false;
    const beforeLen = uiBlocks.length;
    const beforeHeight = feedEl?.scrollHeight ?? 0;
    const beforeTop = feedEl?.scrollTop ?? 0;
    visibleCount += EARLIER_STEP_BLOCKS;
    if (hasOlderMessages) {
      localLoading = true;
      try {
        await onLoadEarlierMessages();
        await tick();
        const added = Math.max(0, uiBlocks.length - beforeLen);
        visibleCount += added;
      } finally {
        localLoading = false;
      }
    }
    await tick();
    progressiveCount = visibleCount;
    if (feedEl) {
      feedEl.scrollTop = beforeTop + (feedEl.scrollHeight - beforeHeight);
    }
  }
</script>

<div class="chat-feed" bind:this={feedEl} onscroll={handleScroll}>
  <div class="feed-column">
    {#if hiddenCount > 0 || hasOlderMessages}
      <div class="earlier-bar">
        {#if loadingEarlier}
          <span class="earlier-loading">正在加载更早…</span>
        {:else}
          <button class="earlier-btn" type="button" onclick={handleLoadEarlier}>加载更早</button>
          {#if hiddenCount > 0}
            <span class="earlier-hint">还有 {hiddenCount} 块更早内容暂未渲染</span>
          {/if}
        {/if}
      </div>
    {/if}

    {#if uiBlocks.length === 0}
      <div class="empty-feed">
        <p>消息将在对话中显示</p>
      </div>
    {:else}
      <BlocksRenderer
        blocks={renderedBlocks}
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
    overflow-anchor: none;
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    background: var(--bg);
    padding: var(--s-4) var(--s-5);
    box-sizing: border-box;
    box-shadow: inset 0 1px 0 color-mix(in srgb, var(--surface) 64%, transparent);
  }

  .feed-column {
    width: 100%;
    max-width: 72ch;
    margin: 0 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .earlier-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--s-2);
    min-height: 32px;
    padding-bottom: var(--s-2);
    margin-bottom: var(--s-2);
    border-bottom: 1px solid var(--border);
  }

  .earlier-btn {
    padding: 4px 12px;
    border-radius: 999px;
    border: 1px solid var(--border-strong, var(--border));
    background: var(--surface-2);
    color: var(--text);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .earlier-btn:hover {
    border-color: var(--accent);
    color: var(--accent-bright);
  }

  .earlier-hint,
  .earlier-loading {
    font-size: 12px;
    color: var(--text-dim);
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
    color: color-mix(in srgb, var(--accent-bright) 82%, var(--text));
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }

  .opt-btn {
  }

  .opt-btn:hover {
    filter: brightness(1.08);
  }

  @media (max-width: 767px) {
    .chat-feed {
      margin-top: var(--s-2);
      padding: var(--s-2);
      border-radius: var(--radius-md);
    }
    .scroll-btn {
      bottom: calc(176px + env(safe-area-inset-bottom, 0px));
    }
    .quick-options {
      gap: 6px;
      margin-top: 8px;
      padding-top: 8px;
    }
  }

  /* Paper & Ink refinements (WEB-087) */
  .chat-feed {
    margin-top: 0;
    padding: 24px 22px 12px;
    border: 0;
    border-radius: 0;
    background: transparent;
    box-shadow: none;
  }

  .feed-column {
    max-width: 76ch;
  }

  .earlier-bar {
    padding-bottom: 12px;
    margin-bottom: 18px;
  }

  .earlier-btn {
    padding: 5px 11px;
    border-radius: 7px;
    background: transparent;
    font-size: 12px;
    font-weight: 520;
  }

  .earlier-btn:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }

  .empty-feed {
    padding: 56px 16px;
  }

  .empty-feed p {
    font-size: 13px;
  }

  .scroll-btn {
    bottom: 92px;
    padding: 7px 12px;
    border-radius: 8px;
    background: var(--surface);
    color: var(--text);
    font-size: 12px;
    font-weight: 540;
    box-shadow: var(--shadow-sm);
  }

  .scroll-btn:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }

  .quick-options {
    gap: 6px;
    margin-top: 10px;
    padding-top: 10px;
  }

  .opt-btn {
    padding: 7px 11px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 12.5px;
    font-weight: 520;
  }

  .opt-btn:hover {
    border-color: var(--border-strong);
    background: var(--surface-2);
    color: var(--text);
  }

  @media (max-width: 767px) {
    .chat-feed {
      margin-top: 0;
      padding: 16px 14px 8px;
      border-radius: 0;
    }

    .scroll-btn {
      bottom: calc(172px + env(safe-area-inset-bottom, 0px));
    }
  }

</style>
