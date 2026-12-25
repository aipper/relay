<script lang="ts">
  import type { UiBlock } from "../blocks/types";
  import { eventBadgeFor } from "../blocks/badges";
  import {
    compactionTriggerLabel,
    contextSummaryLine,
    formatCompactTokens,
    parseCompactionData,
    parseContextSnapshot,
  } from "../context";

  export let blocks: UiBlock[];
  export let renderMarkdownBasic: (src: string) => string;
  export let formatAbsTime: (ts: string) => string;
  export let copyText: (text: string) => void | Promise<void>;
  export let runTool: string;

  function isRecord(v: unknown): v is Record<string, unknown> {
    return Boolean(v) && typeof v === "object";
  }

  function doCopy(text: string) {
    void copyText(text);
  }

  function toolLabelFromText(text: string): string {
    const t = (text || "").trim();
    const m = t.match(/^tool\.(?:call|result)\s+(\S+)/);
    return m?.[1] || "tool";
  }

  function resultOkFromText(text: string): boolean | null {
    if (/(^|\s)ok=true(\s|$)/.test(text || "")) return true;
    if (/(^|\s)ok=false(\s|$)/.test(text || "")) return false;
    return null;
  }

  let openTools: Record<string, boolean> = {};
  function handleToolToggle(id: string, e: Event) {
    const open = Boolean((e.currentTarget as HTMLDetailsElement | null)?.open);
    openTools = { ...openTools, [id]: open };
  }
</script>

{#each blocks as b (b.id)}
  {#if b.type === "tool_pair"}
    <div class="chat-row" data-role="system">
      <details class="tool-card" on:toggle={(e) => handleToolToggle(b.id, e)}>
        <summary>
          <span class="event-badge" data-kind="tool_call">工具调用</span>
          <code class="tool-name">{b.label}</code>
          {#if b.ok === true}
            <span class="tool-status ok">✓ ok</span>
          {:else if b.ok === false}
            <span class="tool-status err">✕ error</span>
          {:else}
            <span class="tool-status pending">… running</span>
          {/if}
          <time class="chat-time">{formatAbsTime(b.ts)}</time>
          <span class="tool-chevron" aria-hidden="true">⌄</span>
        </summary>
        {#if openTools[b.id]}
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

          <div class="tool-card-label"><span class="event-badge" data-kind="tool_call">工具调用</span> call</div>
          {#if b.call_json}
            <pre class="tool-json">{b.call_json}</pre>
          {:else}
            <div class="tool-md">{@html renderMarkdownBasic(b.call_details || "")}</div>
          {/if}

          <div class="tool-card-label" style="margin-top:10px"><span class="event-badge" data-kind="tool_result">工具结果</span> result</div>
          {#if b.result_json}
            <pre class="tool-json">{b.result_json}</pre>
          {:else}
            <div class="tool-md">{@html renderMarkdownBasic(b.result_details || "")}</div>
          {/if}
        </div>
        {/if}
      </details>
    </div>
  {:else}
    {#if b.kind === "run.started"}
      <div class="run-boundary" data-testid="run-boundary" data-run-id={b.run_id ?? ""}>
        <span class="run-boundary-line" aria-hidden="true"></span>
        <span class="event-badge" data-kind="system">系统</span>
        <span class="run-boundary-label">Run 开始 · run started</span>
        {#if b.run_id}<code>{b.run_id}</code>{/if}
        <time class="chat-time">{formatAbsTime(b.ts)}</time>
        <span class="run-boundary-line" aria-hidden="true"></span>
      </div>
    {:else if b.kind === "run.context_cleared"}
      <div class="context-cleared" data-testid="context-cleared-boundary" role="separator">
        <span aria-hidden="true">◇</span>
        <span>上下文已清空</span>
        {#if isRecord(b.data) && typeof b.data["previous_run_id"] === "string"}
          <code>前序 Run {String(b.data["previous_run_id"])}</code>
        {/if}
        <time class="chat-time">{formatAbsTime(b.ts)}</time>
        <span aria-hidden="true">◇</span>
      </div>
    {:else if b.kind === "run.compaction"}
      {@const compaction = parseCompactionData(b.data)}
      <div
        class="run-compaction"
        data-testid="run-compaction-row"
        data-trigger={compaction?.trigger ?? ""}
        role="separator"
        aria-label={`上下文已压缩 · ${compactionTriggerLabel(compaction?.trigger ?? "")}`}
      >
        <span class="run-boundary-line" aria-hidden="true"></span>
        <span class="event-badge" data-kind="system">系统</span>
        <span class="run-compaction-label">上下文已压缩</span>
        <span class="run-compaction-trigger">触发：{compactionTriggerLabel(compaction?.trigger ?? "")}</span>
        {#if compaction?.tokens_before !== undefined}
          <span data-testid="compaction-tokens-before">压缩前 {formatCompactTokens(compaction.tokens_before)}</span>
        {/if}
        {#if compaction?.tokens_after !== undefined}
          <span data-testid="compaction-tokens-after">压缩后 {formatCompactTokens(compaction.tokens_after)}</span>
        {/if}
        {#if compaction?.turns_covered !== undefined}
          <span data-testid="compaction-turns-covered">覆盖 {compaction.turns_covered} 轮</span>
        {/if}
        <time class="chat-time">{formatAbsTime(b.ts)}</time>
        <span class="run-boundary-line" aria-hidden="true"></span>
      </div>
    {:else if b.kind === "run.context"}
      {@const contextSnap = parseContextSnapshot(b.data)}
      <div
        class="context-snapshot-row"
        data-testid="context-snapshot-row"
        data-run-id={b.run_id ?? ""}
        data-state={contextSnap?.state ?? "unknown"}
      >
        <span class="event-badge" data-kind="system">上下文</span>
        <span class="context-snapshot-text">{contextSummaryLine(contextSnap)}</span>
        <time class="chat-time">{formatAbsTime(b.ts)}</time>
      </div>
    {:else if b.kind === "run.permission_requested"}
      <div class="chat-row" data-role="system">
        <span class="event-badge" data-kind="approval">审批</span>
        <time class="chat-time">{formatAbsTime(b.ts)}</time>
        <div class="perm-event">
          {#if runTool}
            <span class="perm-event-tool">{runTool}</span>
          {/if}
          {#if b.text}
            <span class="perm-event-text">{b.text}</span>
          {/if}
        </div>
      </div>
    {:else if b.kind === "run.awaiting_input"}
      <div class="chat-row" data-role="system">
        <span class="event-badge" data-kind="system">系统</span>
        <time class="chat-time">{formatAbsTime(b.ts)}</time>
        {#if b.text}
          <div class="awaiting-card">
            <div class="awaiting-card-prompt">{b.text}</div>
          </div>
        {/if}
      </div>
    {:else if b.kind === "thinking" || b.kind === "reasoning" || (b.text || "").startsWith("Thought for")}
      <div class="chat-row" data-role="assistant">
        <details class="thinking-row">
          <summary>
            <span class="event-badge" data-kind="assistant">助手</span>
            <span class="thinking-pill">思考</span>
            <time class="chat-time">{formatAbsTime(b.ts)}</time>
            <span class="tool-chevron" aria-hidden="true">⌄</span>
          </summary>
          <div class="thinking-body">{@html renderMarkdownBasic(b.text || "")}</div>
        </details>
      </div>
    {:else if b.kind === "tool.call" || b.kind === "tool.result"}
      {@const badge = eventBadgeFor(b.kind, b.role, b.text)}
      {@const label = toolLabelFromText(b.text || "")}
      {@const ok = resultOkFromText(b.text || "")}
      <div class="chat-row" data-role="system">
        <details class="tool-card" data-event-kind={b.kind} on:toggle={(e) => handleToolToggle(b.id, e)}>
          <summary>
            <span class="event-badge" data-kind={badge.kind}>{badge.label}</span>
            <code class="tool-name">{label}</code>
            {#if b.kind === "tool.result" && ok === true}
              <span class="tool-status ok">✓ ok</span>
            {:else if b.kind === "tool.result" && ok === false}
              <span class="tool-status err">✕ error</span>
            {/if}
            <time class="chat-time">{formatAbsTime(b.ts)}</time>
            <span class="tool-chevron" aria-hidden="true">⌄</span>
          </summary>
          {#if openTools[b.id]}
          <div class="tool-card-body">
            <pre class="tool-json">{b.text}</pre>
          </div>
          {/if}
        </details>
      </div>
    {:else}
      {@const badge = eventBadgeFor(b.kind, b.role, b.text)}
      {@const isSystem = badge.kind === "system"}
      <div class="chat-row" data-role={isSystem ? "system" : b.role}>
        <span class="event-badge" data-kind={badge.kind}>{badge.label}</span>
        <time class="chat-time">{formatAbsTime(b.ts)}</time>
        {#if isSystem}
          <div class="chat-system">
            {@html renderMarkdownBasic(b.text || "")}
          </div>
        {:else}
          <div class="chat-bubble" data-role={b.role}>
            {@html renderMarkdownBasic(b.text || "")}
            <button class="copy-btn" on:click={() => doCopy(b.text || "")} type="button" title="复制文本" aria-label="复制文本"></button>
          </div>
        {/if}
      </div>
    {/if}
  {/if}
{/each}

<style>
  .chat-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: var(--s-2);
    row-gap: var(--s-1);
    width: 100%;
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
    content-visibility: auto;
    contain-intrinsic-size: auto 80px;
  }
  .chat-row > * {
    min-width: 0;
    max-width: 100%;
  }
  .chat-row[data-role="assistant"] { justify-content: flex-start; }
  .chat-row[data-role="user"] { justify-content: flex-end; }
  .chat-row[data-role="system"] { justify-content: center; text-align: center; }
  .chat-row > .chat-bubble,
  .chat-row > .chat-system,
  .chat-row > .perm-event,
  .chat-row > .awaiting-card { flex-basis: 100%; }


  .chat-time {
    font-family: "Geist", "JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 11px;
    color: var(--text-dim);
    white-space: nowrap;
  }

  .event-badge {
    display: inline-flex;
    align-items: center;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text-dim);
    font-size: 11px;
    font-weight: 600;
    line-height: 1.3;
    white-space: nowrap;
    flex: 0 0 auto;
  }
  .event-badge[data-kind="user"] {
    color: color-mix(in srgb, var(--accent-bright) 82%, var(--text));
    border-color: color-mix(in srgb, var(--accent) 35%, transparent);
    background: var(--user-bubble-bg);
  }
  .event-badge[data-kind="assistant"] { color: var(--text); }
  .event-badge[data-kind="tool_call"] {
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    border-color: color-mix(in srgb, var(--warning) 35%, transparent);
    background: color-mix(in srgb, var(--warning) 12%, transparent);
  }
  .event-badge[data-kind="tool_result"] {
    color: color-mix(in srgb, var(--success) 82%, var(--text));
    border-color: color-mix(in srgb, var(--success) 35%, transparent);
    background: color-mix(in srgb, var(--success) 12%, transparent);
  }
  .event-badge[data-kind="approval"] {
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    border-color: color-mix(in srgb, var(--warning) 45%, transparent);
    background: color-mix(in srgb, var(--warning) 12%, transparent);
  }
  .event-badge[data-kind="system"] { color: var(--text-dim); }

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
    transition: opacity var(--t-fast, 120ms) ease;
    z-index: 2;
  }
  .copy-btn::before {
    content: "⧉";
    font-size: 13px;
    line-height: 1;
  }
  .copy-btn:active, .copy-btn:focus-visible { opacity: 1; color: var(--accent-bright); }

  .chat-system {
    max-width: 78%;
    font-size: 12px;
    color: var(--text-dim);
    word-break: break-word;
  }

  .tool-card {
    width: 100%;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface);
    padding: 8px 12px;
    text-align: left;
  }
  .tool-card summary {
    cursor: pointer;
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: nowrap;
    list-style: none;
    min-height: 24px;
    overflow: hidden;
  }
  .tool-card summary::-webkit-details-marker { display: none; }
  .tool-name {
    font-size: 12px;
    color: var(--text);
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 2px 8px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tool-status { font-size: 12px; font-weight: 700; white-space: nowrap; flex: 0 0 auto; }
  .tool-status.ok { color: color-mix(in srgb, var(--success) 82%, var(--text)); }
  .tool-status.err { color: color-mix(in srgb, var(--danger) 70%, var(--text)); }
  .tool-status.pending { color: color-mix(in srgb, var(--warning) 62%, var(--text)); }
  .tool-chevron { color: var(--text-dim); font-size: 14px; flex: 0 0 auto; }
  .tool-card summary .chat-time { margin-left: auto; flex: 0 0 auto; }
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
  .tool-card-label {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-dim);
    margin-bottom: 6px;
  }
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
    border-radius: 10px;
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
  .thinking-row summary .chat-time { margin-left: auto; }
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
    justify-content: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-dim);
    text-align: left;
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
    border-radius: 10px;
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
    }
    .tool-name {
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      max-width: 45vw;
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
    .chat-time {
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      font-size: var(--fs-meta);
    }
    .event-badge {
      font-size: var(--fs-meta);
    }
  }

  .run-boundary, .context-cleared {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 14px 0 10px;
    color: var(--text-dim);
    font-size: 12px;
    font-weight: 600;
    min-width: 0;
    flex-wrap: wrap;
  }
  .run-boundary-line { flex: 1 1 24px; height: 1px; background: var(--border); }
  .run-boundary-label { color: var(--text-dim); }
  .run-boundary code { font-size: 11px; color: var(--text-dim); overflow-wrap: anywhere; }
  .context-cleared {
    justify-content: center;
    padding: 6px 10px;
    border: 1px dashed var(--warning);
    border-radius: 999px;
    color: var(--text);
    background: color-mix(in srgb, var(--warning) 10%, transparent);
  }
  .context-cleared code { font-size: 11px; color: var(--text); }
  .context-cleared .chat-time { color: var(--text); }

  .run-compaction, .context-snapshot-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    min-width: 0;
    color: var(--text-dim);
    font-size: 12px;
    font-weight: 600;
  }
  .run-compaction {
    justify-content: center;
    margin: 12px 0 10px;
    padding: 6px 10px;
    border: 1px dashed var(--border-strong, var(--border));
    border-radius: 999px;
    background: var(--surface-2);
  }
  .run-compaction-label { color: var(--text); }
  .run-compaction-trigger { color: var(--text-dim); }
  .run-compaction .chat-time { color: var(--text-dim); }
  .context-snapshot-row {
    margin: 6px 0;
    padding: 2px 0;
  }
  .context-snapshot-text {
    min-width: 0;
    color: var(--text);
    overflow-wrap: anywhere;
  }

  /* Paper & Ink refinements (WEB-087) */
  .chat-row {
    margin: 9px 0;
    row-gap: 4px;
  }

  .chat-time {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--text-dim);
    opacity: 0.8;
  }

  .event-badge {
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    font-size: 11px;
    font-weight: 560;
    letter-spacing: 0.015em;
  }

  .event-badge[data-kind="user"] {
    color: var(--accent-bright);
    background: transparent;
  }

  .event-badge[data-kind="assistant"] {
    color: var(--text-dim);
  }

  .event-badge[data-kind="tool_call"] {
    color: color-mix(in srgb, var(--warning) 82%, var(--text));
    background: transparent;
  }

  .event-badge[data-kind="tool_result"] {
    color: color-mix(in srgb, var(--success) 88%, var(--text));
    background: transparent;
  }

  .event-badge[data-kind="approval"] {
    color: color-mix(in srgb, var(--warning) 82%, var(--text));
    background: transparent;
  }

  .chat-bubble {
    max-width: 86%;
    padding: 9px 13px;
    border-radius: 12px;
    border: 1px solid var(--border);
    background: var(--surface);
    font-size: 14px;
    line-height: 1.64;
    white-space: normal;
  }

  .chat-bubble[data-role="assistant"] {
    max-width: 100%;
    padding: 3px 28px 8px 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    font-size: 14.5px;
    line-height: 1.68;
  }

  .chat-row > .chat-bubble[data-role="user"] {
    flex-basis: auto;
    width: fit-content;
    max-width: 82%;
    padding: 9px 32px 9px 13px;
    border: 1px solid var(--user-bubble-border);
    border-radius: 12px 12px 4px 12px;
    background: var(--user-bubble-bg);
    color: var(--text);
  }

  :global(.chat-bubble[data-role] p) {
    margin: 0 0 8px;
  }

  :global(.chat-bubble[data-role] p:first-child) {
    margin-top: 0;
  }

  :global(.chat-bubble[data-role] p:last-of-type) {
    margin-bottom: 0;
  }

  .chat-bubble[data-role="user"] :global(p:first-child) {
    margin-top: 0;
  }

  .chat-bubble[data-role="user"] :global(p:last-child) {
    margin-bottom: 0;
  }

  .chat-bubble[data-role="assistant"] :global(p:first-child) {
    margin-top: 0;
  }

  .chat-bubble[data-role="assistant"] :global(p:last-child) {
    margin-bottom: 0;
  }

  .copy-btn {
    top: 2px;
    right: 0;
    border-color: transparent;
    background: var(--surface-2);
  }

  .chat-system {
    max-width: 100%;
    font-size: 12px;
    color: var(--text-dim);
  }

  .tool-card {
    border-radius: 8px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--surface-2) 22%, transparent);
    padding: 6px 10px;
  }

  .tool-card[open] {
    background: color-mix(in srgb, var(--surface-2) 34%, transparent);
  }

  .tool-name {
    font-family: var(--font-mono);
    font-size: 11.5px;
    font-weight: 520;
    color: var(--text);
    background: transparent;
    border: 0;
    border-radius: 0;
    padding: 0;
  }

  .tool-status {
    font-size: 11.5px;
    font-weight: 560;
  }

  .tool-card-body {
    margin-top: 6px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
  }

  .tool-json {
    border-radius: 7px;
    background: var(--surface);
    font-family: var(--font-mono);
    font-size: 11.5px;
  }

  .tool-md {
    font-size: 13px;
    line-height: 1.6;
  }

  .mini-btn {
    padding: 5px 9px;
    border-radius: 6px;
    background: transparent;
    font-size: 11.5px;
    font-weight: 520;
  }

  .mini-btn:hover {
    background: var(--surface);
    border-color: var(--border-strong);
  }

  .thinking-row {
    padding: 5px 0;
    border: 0;
    border-radius: 0;
    background: transparent;
  }

  .thinking-pill {
    font-size: 11.5px;
    font-weight: 540;
  }

  .thinking-body {
    margin-top: 5px;
    padding-left: 10px;
    border-left: 1px solid var(--border);
    font-size: 12.5px;
    line-height: 1.6;
  }

  .awaiting-card {
    border-radius: 8px;
    border: 0;
    border-left: 2px solid var(--warning);
    background: color-mix(in srgb, var(--warning) 7%, transparent);
  }

  .perm-event {
    font-size: 11.5px;
  }

  @media (max-width: 767px) {
    .chat-row {
      margin: 7px 0;
    }

    .event-badge {
      font-size: var(--fs-meta);
    }

    .chat-time {
      font-size: var(--fs-meta);
    }

    .chat-bubble {
      max-width: 90%;
      font-size: var(--fs-ui);
    }

    .chat-bubble[data-role="assistant"] {
      max-width: 100%;
      font-size: 14.5px;
    }

    .chat-bubble[data-role="user"] {
      max-width: 88%;
    }

    .chat-row > .chat-bubble[data-role="user"] {
      max-width: 88%;
    }

    .tool-card {
      padding: 6px 8px;
      border-radius: 8px;
    }

    .tool-name,
    .tool-status {
      font-size: var(--fs-meta);
    }

    .thinking-row {
      padding: 5px 0;
      border-radius: 0;
    }
  }

</style>
