<script lang="ts">
  import type { UiBlock } from "../blocks/types";

  export let blocks: UiBlock[];
  export let renderMarkdownBasic: (src: string) => string;
  export let formatAbsTime: (ts: string) => string;
  export let copyText: (text: string) => void | Promise<void>;
  export let runTool: string;

  function doCopy(text: string) {
    void copyText(text);
  }
</script>

{#each blocks as b (b.id)}
  {#if b.type === "tool_pair"}
    <div class="chat-row" data-role="system">
      <details open class="tool-card">
        <summary>
          <code class="tool-name">{b.label}</code>
          {#if b.actor}<code class="actor-pill">actor={b.actor}</code>{/if}
          {#if b.ok === true}
            <span class="tool-status ok">✓ ok</span>
          {:else if b.ok === false}
            <span class="tool-status err">✕ error</span>
          {:else}
            <span class="tool-status pending">… running</span>
          {/if}
          <span class="tool-chevron" aria-hidden="true">⌄</span>
        </summary>
        <div class="tool-card-body">
          <div class="tool-card-actions">
            <button
              class="mini-btn"
              type="button"
              on:click={() => doCopy(b.call_json ?? b.call_details ?? "")}
            >
              复制 call
            </button>
            <button
              class="mini-btn"
              type="button"
              on:click={() => doCopy(b.result_json ?? b.result_details ?? "")}
            >
              复制 result
            </button>
            {#if b.request_id}
              <button class="mini-btn" type="button" on:click={() => doCopy(b.request_id || "")}>复制 request_id</button>
            {/if}
          </div>

          <div class="tool-card-label">call</div>
          {#if b.call_json}
            <pre class="tool-json">{b.call_json}</pre>
          {:else}
            <div class="tool-md">{@html renderMarkdownBasic(b.call_details || "")}</div>
          {/if}

          <div class="tool-card-label" style="margin-top:10px">result</div>
          {#if b.result_json}
            <pre class="tool-json">{b.result_json}</pre>
          {:else}
            <div class="tool-md">{@html renderMarkdownBasic(b.result_details || "")}</div>
          {/if}
        </div>
      </details>
      <div class="chat-ts">{formatAbsTime(b.ts)}</div>
    </div>
  {:else}
    {#if b.kind === "run.permission_requested"}
      <div class="chat-row" data-role="system">
        <div class="perm-event">
          <span class="perm-event-badge">审批</span>
          {#if runTool}
            <span class="perm-event-tool">{runTool}</span>
          {/if}
          {#if b.text}
            <span class="perm-event-text">{b.text}</span>
          {/if}
        </div>
        <div class="chat-ts">{formatAbsTime(b.ts)}</div>
      </div>
    {:else if b.kind === "run.awaiting_input"}
      <div class="chat-row" data-role="system">
        <div class="awaiting-card">
          {#if b.text}
            <div class="awaiting-card-prompt">{b.text}</div>
          {/if}
        </div>
        <div class="chat-ts">{formatAbsTime(b.ts)}</div>
      </div>
    {:else if b.kind === "thinking" || b.kind === "reasoning" || (b.text || "").startsWith("Thought for")}
      <div class="chat-row" data-role="assistant">
        <details class="thinking-row">
          <summary>
            <span class="thinking-pill">🧠 Thinking</span>
            <span class="tool-chevron" aria-hidden="true">⌄</span>
          </summary>
          <div class="thinking-body">{@html renderMarkdownBasic(b.text || "")}</div>
        </details>
        <div class="chat-ts">{formatAbsTime(b.ts)}</div>
      </div>
    {:else}
      <div class="chat-row" data-role={b.role}>
        {#if b.role === "system"}
          <div class="chat-system">
            {@html renderMarkdownBasic(b.text || "")}
          </div>
        {:else}
          <div class="chat-bubble" data-role={b.role}>
            {@html renderMarkdownBasic(b.text || "")}
            <button class="copy-btn" on:click={() => doCopy(b.text || "")} type="button" title="复制文本">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>
            </button>
          </div>
        {/if}
        <div class="chat-ts">{formatAbsTime(b.ts)}</div>
      </div>
    {/if}
  {/if}
{/each}

<style>
  .chat-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 10px 0;
    width: 100%;
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
  }
  .chat-row > * {
    min-width: 0;
    max-width: 100%;
  }
  .chat-row[data-role="assistant"] { align-items: flex-start; }
  .chat-row[data-role="user"] { align-items: flex-end; }
  .chat-row[data-role="system"] { align-items: center; text-align: center; }

  .chat-bubble {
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
  .chat-bubble p,
  .chat-bubble code {
    overflow-wrap: anywhere;
    word-break: break-word;
    min-width: 0;
    max-width: 100%;
  }
  .chat-bubble pre {
    overflow-x: auto;
    max-width: 100%;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    word-break: break-word;
  }
  .chat-bubble[data-role="assistant"] {
    background: var(--surface);
    border-bottom-left-radius: 6px;
    align-self: flex-start;
  }
  .chat-bubble[data-role="user"] {
    background: var(--user-bubble-bg);
    border-color: var(--user-bubble-border);
    border-bottom-right-radius: 6px;
    align-self: flex-end;
    color: var(--text);
  }
  .chat-bubble:hover .copy-btn { opacity: 1; }
  .copy-btn {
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
  .copy-btn:active, .copy-btn:focus-visible { opacity: 1; color: var(--accent-bright); }

  .chat-system {
    max-width: 78%;
    font-size: 12px;
    color: var(--text-dim);
    word-break: break-word;
  }
  .chat-ts { font-size: 11px; color: var(--text-dim); }

  .tool-card {
    width: 100%;
    border-radius: 14px;
    border: 1px solid var(--border);
    background: var(--surface);
    padding: 10px 12px;
    text-align: left;
  }
  .tool-card summary {
    cursor: pointer;
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    list-style: none;
  }
  .tool-card summary::-webkit-details-marker { display: none; }
  .tool-name {
    font-size: 12px;
    color: var(--text);
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 2px 8px;
  }
  .actor-pill {
    font-size: 11px;
    color: var(--text-dim);
    background: transparent;
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 2px 8px;
  }
  .tool-status { font-size: 12px; font-weight: 700; }
  .tool-status.ok { color: var(--accent-bright); }
  .tool-status.err { color: var(--danger); }
  .tool-status.pending { color: var(--warning); }
  .tool-chevron { margin-left: auto; color: var(--text-dim); font-size: 14px; }
  .tool-card-body { margin-top: 8px; text-align: left; }
  .tool-card-actions { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 10px; }
  .mini-btn {
    background: var(--surface-2);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 6px 10px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .tool-card-label { font-size: 12px; color: var(--text-dim); margin-bottom: 6px; }
  .tool-json {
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
  .tool-md { font-size: 13px; line-height: 1.55; color: var(--text); }

  .thinking-row {
    width: 100%;
    border-radius: 14px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    padding: 8px 12px;
    text-align: left;
  }
  .thinking-row summary {
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 8px;
    list-style: none;
  }
  .thinking-row summary::-webkit-details-marker { display: none; }
  .thinking-pill {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-dim);
    background: transparent;
  }
  .thinking-body { margin-top: 8px; font-size: 13px; line-height: 1.55; color: var(--text-dim); }

  .perm-event {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px;
    font-size: 12px;
    color: var(--text-dim);
    text-align: left;
  }
  .perm-event-badge {
    display: inline-flex;
    align-items: center;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--warning) 45%, transparent);
    color: var(--warning);
    font-size: 11px;
    font-weight: 700;
  }
  .perm-event-tool {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", "Courier New", monospace;
    color: var(--text-dim);
  }
  .perm-event-text {
    color: var(--text);
  }
  .awaiting-card {
    width: 100%;
    border-radius: 14px;
    border: 1px solid var(--warning);
    background: var(--surface);
    padding: 12px;
    text-align: left;
  }
  .awaiting-card-prompt {
    font-size: 14px;
    line-height: 1.55;
    color: var(--text);
  }

  /* Mobile compact execution strip: tighter tool/thinking blocks, single-line
     status rows with ellipsis. Desktop untouched. */
  @media (max-width: 767px) {
    .chat-row {
      gap: 2px;
      margin: 6px 0;
    }
    .tool-card {
      padding: 6px 8px;
      border-radius: 10px;
    }
    .tool-card summary {
      gap: 6px;
      flex-wrap: nowrap;
      overflow: hidden;
    }
    .tool-name {
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      max-width: 55vw;
      flex: 0 1 auto;
    }
    .actor-pill {
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      max-width: 30vw;
      flex: 0 1 auto;
    }
    .tool-status {
      white-space: nowrap;
      flex: 0 0 auto;
    }
    .tool-chevron {
      flex: 0 0 auto;
    }
    .tool-card-body {
      margin-top: 6px;
    }
    .tool-card-actions {
      gap: 6px;
      margin-bottom: 6px;
    }
    .thinking-row {
      padding: 6px 8px;
      border-radius: 10px;
    }
    .thinking-body {
      margin-top: 6px;
    }
    .chat-ts {
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
  }
</style>
