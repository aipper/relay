<script lang="ts">
  import {
    contextSeverity,
    contextUnknownMeta,
    formatCompactTokens,
    formatPercent,
    snapshotPercent,
    type ContextSnapshot,
    type ContextUnknownReason,
  } from "../context";

  export let snapshot: ContextSnapshot | null = null;
  export let fallbackReason: ContextUnknownReason = "new_run";
  export let model = "";

  $: effective = snapshot ?? ({ state: "unknown", captured_at: "", reason: fallbackReason } as ContextSnapshot);
  $: rawPercent = snapshotPercent(effective);
  $: percentText = rawPercent === null
    ? null
    : effective.state === "percentage"
      ? formatPercent(rawPercent)
      : formatPercent(Math.round(rawPercent * 10) / 10);
  $: kind = effective.state === "unknown" ? "unknown" : contextSeverity(rawPercent);
  $: barWidth = rawPercent === null ? 0 : Math.min(Math.max(rawPercent, 0), 100);
  $: unknownMeta = effective.state === "unknown" ? contextUnknownMeta(effective.reason ?? fallbackReason) : null;
  $: shownModel = (effective.model || model || "").trim();
  $: titleText = effective.state === "unknown"
    ? unknownMeta?.detail ?? ""
    : effective.state === "report"
      ? `提供商精确上下文汇总${shownModel ? ` · ${shownModel}` : ""}`
      : effective.state === "estimate"
        ? `按最新响应 usage 估算${shownModel ? ` · ${shownModel}` : ""}`
        : `提供商上报的上下文占用比例${shownModel ? ` · ${shownModel}` : ""}`;
  $: hasReportDetails = effective.state === "report" && Boolean(
    effective.auto_compact_at_tokens !== undefined
    || effective.categories?.length
    || (effective.categories_omitted ?? 0) > 0,
  );
</script>

<div
  class="context-meter"
  data-testid="context-meter"
  data-state={effective.state}
  data-kind={kind}
  role="group"
  aria-label="上下文使用量"
  title={titleText}
>
  {#if effective.state === "unknown"}
    <span class="context-label">上下文</span>
    <span class="context-unknown" data-testid="context-unknown" role="status" aria-live="polite">
      <span class="context-badge context-badge-unknown">{unknownMeta?.headline}</span>
      <span class="context-reason" data-testid="context-reason">{unknownMeta?.detail}</span>
    </span>
    <span class="context-track context-track-empty" aria-hidden="true"></span>
  {:else}
    <span class="context-label">上下文</span>
    {#if effective.state === "estimate"}
      <span class="context-badge" data-testid="context-estimate-badge">估算</span>
    {/if}
    {#if effective.state === "percentage"}
      <span class="context-value" data-testid="context-percent" aria-label={`上下文占用 ${percentText}`}>{percentText}</span>
    {:else}
      <span
        class="context-value"
        data-testid="context-used"
        aria-label={`已用 ${effective.used_tokens ?? 0} tokens`}
      >{formatCompactTokens(effective.used_tokens ?? 0)}</span>
      {#if effective.window_tokens !== undefined}
        <span class="context-sep" aria-hidden="true">/</span>
        <span
          class="context-window"
          data-testid="context-window"
          aria-label={`窗口 ${effective.window_tokens} tokens`}
        >{formatCompactTokens(effective.window_tokens)}</span>
      {/if}
      {#if percentText !== null}
        <span class="context-percent" data-testid="context-percent">{percentText}</span>
      {/if}
    {/if}
    {#if rawPercent !== null}
      <span
        class="context-track"
        data-testid="context-meter-track"
        role="progressbar"
        aria-label="上下文使用比例"
        aria-valuemin="0"
        aria-valuemax={Math.max(100, rawPercent)}
        aria-valuenow={rawPercent}
        aria-valuetext={percentText ?? formatPercent(rawPercent)}
      >
        <span class="context-fill" style={`width: ${barWidth}%`}></span>
      </span>
    {:else}
      <span class="context-track context-track-empty" data-testid="context-meter-track" aria-hidden="true">
        <span class="context-fill" style="width: 0%"></span>
      </span>
    {/if}
  {/if}

  {#if hasReportDetails}
    <details class="context-details" data-testid="context-categories">
      <summary>明细</summary>
      <div class="context-details-body">
        {#if effective.auto_compact_at_tokens !== undefined}
          <div class="context-detail-line" data-testid="context-auto-compact">
            自动压缩阈值 <strong>{formatCompactTokens(effective.auto_compact_at_tokens)}</strong>
          </div>
        {/if}
        {#if effective.categories?.length}
          <ul class="context-category-list">
            {#each effective.categories as cat (cat.name)}
              <li class="context-category-row">
                <span class="context-category-name">{cat.name}</span>
                <span class="context-category-tokens">{formatCompactTokens(cat.tokens)}</span>
                {#if cat.deferred}
                  <span class="context-category-deferred">延迟</span>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
        {#if (effective.categories_omitted ?? 0) > 0}
          <div class="context-detail-line" data-testid="context-categories-omitted">
            另有 {effective.categories_omitted} 类未列出
          </div>
        {/if}
      </div>
    </details>
  {/if}
</div>

<style>
  .context-meter {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 8px;
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
    padding: 4px 10px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
    font-size: 12px;
    line-height: 1.3;
  }

  .context-label {
    color: var(--text-dim);
    font-weight: 600;
    white-space: nowrap;
  }

  .context-value,
  .context-window,
  .context-percent {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .context-value {
    font-weight: 700;
    color: var(--text-strong, var(--text));
  }

  .context-window {
    color: var(--text-dim);
  }

  .context-sep {
    color: var(--text-dim);
    margin: 0 -4px;
  }

  .context-percent {
    color: var(--text-dim);
    font-weight: 600;
  }

  .context-meter[data-kind="warn"] .context-percent {
    color: color-mix(in srgb, var(--warning) 70%, var(--text));
  }

  .context-meter[data-kind="high"] .context-percent {
    color: color-mix(in srgb, var(--danger) 76%, var(--text));
  }

  .context-badge {
    display: inline-flex;
    align-items: center;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: color-mix(in srgb, var(--accent-bright) 82%, var(--text));
    font-size: 11px;
    font-weight: 700;
    white-space: nowrap;
    flex: 0 0 auto;
  }

  .context-badge-unknown {
    border-color: var(--border-strong, var(--border));
    background: var(--surface);
    color: var(--text-dim);
  }

  .context-unknown {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 6px;
    min-width: 0;
    color: var(--text-dim);
  }

  .context-reason {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .context-track {
    position: relative;
    flex: 0 1 96px;
    min-width: 48px;
    height: 6px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--border) 68%, var(--surface));
    overflow: hidden;
  }

  .context-track-empty {
    background: color-mix(in srgb, var(--border) 45%, var(--surface));
  }

  .context-fill {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--success);
  }

  .context-meter[data-kind="warn"] .context-fill {
    background: var(--warning);
  }

  .context-meter[data-kind="high"] .context-fill {
    background: var(--danger);
  }

  .context-details {
    position: relative;
    flex: 0 0 auto;
    min-width: 0;
  }

  .context-details summary {
    display: inline-flex;
    align-items: center;
    min-height: 32px;
    padding: 0 6px;
    border-radius: 8px;
    color: var(--text-dim);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    list-style: none;
    user-select: none;
  }

  .context-details summary::-webkit-details-marker {
    display: none;
  }

  .context-details summary::after {
    content: " ▾";
    font-size: 10px;
  }

  .context-details[open] summary::after {
    content: " ▴";
  }

  .context-details summary:hover {
    color: var(--text);
  }

  .context-details summary:focus-visible {
    outline: 2px solid var(--accent-bright);
    outline-offset: 2px;
  }

  .context-details-body {
    position: absolute;
    top: 100%;
    right: 0;
    z-index: 15;
    margin-top: 4px;
    max-width: min(280px, calc(100vw - 32px));
    max-height: 220px;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 8px 10px;
    border-radius: var(--radius-sm, 10px);
    border: 1px solid var(--border-strong, var(--border));
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 8px 24px color-mix(in srgb, var(--bg) 55%, transparent);
    box-sizing: border-box;
  }

  .context-detail-line {
    color: var(--text-dim);
    font-size: 12px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .context-detail-line strong {
    color: var(--text);
  }

  .context-category-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 4px 0;
    padding: 0;
    list-style: none;
  }

  .context-category-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-size: 12px;
    line-height: 1.4;
  }

  .context-category-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
    flex: 1 1 auto;
  }

  .context-category-tokens {
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    flex: 0 0 auto;
  }

  .context-category-deferred {
    padding: 0 5px;
    border-radius: 999px;
    border: 1px solid var(--border);
    color: var(--text-dim);
    font-size: 10px;
    white-space: nowrap;
    flex: 0 0 auto;
  }

  @media (max-width: 1023px) {
    .context-meter {
      border-radius: var(--radius-md, 13px);
    }
    .context-details-body {
      position: static;
      right: auto;
      margin-top: 6px;
      width: 100%;
      max-width: 100%;
    }
  }

  @media (max-width: 767px) {
    .context-meter {
      width: 100%;
      flex-wrap: wrap;
      padding: 6px 10px;
    }
    .context-details summary {
      min-height: 44px;
      padding: 0 8px;
    }
    .context-details-body {
      max-height: 180px;
    }
  }

  @media (pointer: coarse) {
    .context-details summary {
      min-height: 44px;
    }
  }

  /* Paper & Ink refinements (WEB-087) */
  .context-meter {
    padding: 0;
    gap: 4px 6px;
    border: 0;
    border-radius: 0;
    background: transparent;
    font-size: 11.5px;
  }

  .context-label {
    font-size: 11px;
    font-weight: 520;
    color: var(--text-dim);
  }

  .context-value {
    font-weight: 620;
  }

  .context-percent {
    font-weight: 520;
  }

  .context-badge {
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: var(--accent-bright);
    font-size: 11px;
    font-weight: 540;
  }

  .context-track {
    height: 4px;
    flex-basis: 68px;
    min-width: 40px;
    border-radius: 2px;
    background: var(--surface-2);
  }

  .context-fill {
    border-radius: 2px;
    background: var(--accent-bright);
  }

  .context-details summary {
    padding: 0 4px;
    font-size: 11.5px;
    font-weight: 520;
  }

  .context-details-body {
    border-radius: 8px;
    box-shadow: var(--shadow-md);
  }

  .context-category-deferred {
    padding: 0;
    border: 0;
    border-radius: 0;
    font-size: 10px;
  }

  @media (max-width: 767px) {
    .context-meter {
      padding: 4px 0;
      width: 100%;
      border-radius: 0;
    }
  }

</style>
