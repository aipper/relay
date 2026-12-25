<script lang="ts">
  import { normalizePermissionActions } from "../stores/utils";

  export let show: boolean = false;
  export let awaiting: any = null;
  export let runTool: string = "";
  export let showArgs: boolean = false;
  export let approvalForSession: boolean = false;
  export let approvalAnswersJson: string = "";
  export let selectedRunId: string = "";
  export let status: string = "";

  export let riskForOpTool: (tool: string | null) => { kind: string; label: string } | null = () => null;

  export let onClose: () => void = () => {};
  export let onSendDecision: (decision: string) => void = () => {};
  export let onSendAction: (actionId: string) => void = () => {};
  export let onAbortRun: () => void = () => {};
  export let onToggleApprovalForSession: (v: boolean) => void = () => {};

  const ACTION_RANK: Record<string, number> = { abort: 0, deny: 1, custom: 2, approve: 3 };

  $: actionList = normalizePermissionActions(awaiting?.actions).sort(
    (a, b) => (ACTION_RANK[a.behavior] ?? 2) - (ACTION_RANK[b.behavior] ?? 2),
  );

  function actionClass(behavior: string): string {
    if (behavior === "approve") return "btn-primary";
    if (behavior === "abort") return "btn-danger-outline";
    return "btn-outline";
  }

  function handleOverlayClick(ev: MouseEvent) {
    if (ev.target === ev.currentTarget) onClose();
  }

  function focusTrap(node: HTMLElement, closeFn: () => void) {
    let close = closeFn;
    const selector =
      'button:not([disabled]),[href],input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])';
    const focusables = () =>
      Array.from(node.querySelectorAll<HTMLElement>(selector)).filter(
        (el) => el.offsetParent !== null || el === document.activeElement,
      );
    const prev = (typeof document !== "undefined" ? document.activeElement : null) as HTMLElement | null;
    const timer = setTimeout(() => {
      const initial = node.querySelector<HTMLElement>("[data-autofocus]") ?? focusables()[0] ?? node;
      initial.focus();
    }, 0);

    const onKeydown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        ev.preventDefault();
        ev.stopPropagation();
        close();
        return;
      }
      if (ev.key !== "Tab") return;
      const list = focusables();
      if (list.length === 0) {
        ev.preventDefault();
        node.focus();
        return;
      }
      const first = list[0]!;
      const last = list[list.length - 1]!;
      const active = document.activeElement as HTMLElement | null;
      if (ev.shiftKey) {
        if (!active || active === first || active === node || !node.contains(active)) {
          ev.preventDefault();
          last.focus();
        }
      } else if (!active || active === last || !node.contains(active)) {
        ev.preventDefault();
        first.focus();
      }
    };

    node.addEventListener("keydown", onKeydown);
    return {
      update(next: () => void) {
        close = next;
      },
      destroy() {
        clearTimeout(timer);
        node.removeEventListener("keydown", onKeydown);
        if (prev && typeof document !== "undefined" && document.contains(prev)) prev.focus();
      },
    };
  }
</script>

{#if show && awaiting}
  {@const risk = riskForOpTool(awaiting.op_tool)}
  <div
    class="modal-overlay"
    role="dialog"
    aria-modal="true"
    aria-labelledby="approval-modal-title"
    on:click={handleOverlayClick}
  >
    <div class="modal" tabindex="-1" use:focusTrap={onClose}>
      <div class="modal-head">
        <div class="modal-title" id="approval-modal-title">待审批</div>
      </div>
      <div class="modal-body">
        <div class="approval-meta">
          <span class="meta-pill">
            <span class="meta-k">tool</span>
            <span class="meta-v">{runTool}</span>
          </span>
          {#if awaiting.op_tool}
            <span class="meta-pill">
              <span class="meta-k">op</span>
              <span class="meta-v"><code>{awaiting.op_tool}</code></span>
            </span>
          {/if}
          {#if risk}
            <span class="risk-pill" data-kind={risk.kind}>{risk.label}</span>
          {/if}
        </div>

        {#if awaiting.op_args_summary}
          <div class="approval-summary"><code>{awaiting.op_args_summary}</code></div>
        {/if}

        {#if awaiting.prompt}
          <div class="approval-prompt">{awaiting.prompt}</div>
        {/if}

        <div class="approval-extra">
          <label class="checkbox">
            <input
              type="checkbox"
              checked={approvalForSession}
              on:change={onToggleApprovalForSession}
              disabled={!awaiting.op_tool || status !== "connected"}
            />
            本会话允许{#if awaiting.op_tool}（<code>{awaiting.op_tool}</code>）{/if}
          </label>
        </div>

        {#if awaiting.questions !== undefined && awaiting.questions !== null}
          <div class="approval-questions">
            <div class="approval-questions-title">需要回答</div>
            <pre class="approval-questions-json">{JSON.stringify(awaiting.questions, null, 2)}</pre>
            <div class="approval-answers-label">answers（JSON）</div>
            <textarea
              class="approval-answers"
              rows="5"
              bind:value={approvalAnswersJson}
              placeholder={"{}"}
              disabled={status !== "connected"}
            ></textarea>
          </div>
        {/if}

        {#if awaiting.op_args !== undefined && awaiting.op_args !== null}
          <details class="approval-details" open={showArgs}>
            <summary>参数</summary>
            <pre>{JSON.stringify(awaiting.op_args, null, 2)}</pre>
          </details>
        {/if}
      </div>
      <div class="modal-actions">
        <button class="btn-ghost" data-autofocus on:click={onClose} type="button">取消</button>
        {#if actionList.length > 0}
          {#each actionList as action (action.id)}
            <button
              class={actionClass(action.behavior)}
              on:click={() => { onSendAction(action.id); onClose(); }}
              disabled={!selectedRunId || status !== "connected"}
              type="button"
            >{action.label}</button>
          {/each}
          {#if !actionList.some((a) => a.behavior === "abort")}
            <button
              class="btn-danger-outline"
              on:click={() => { onAbortRun(); onClose(); }}
              disabled={!selectedRunId || status !== "connected"}
              type="button"
            >中止运行</button>
          {/if}
        {:else}
          <button
            class="btn-danger-outline"
            on:click={() => { onAbortRun(); onClose(); }}
            disabled={!selectedRunId || status !== "connected"}
            type="button"
          >中止运行</button>
          <button
            class="btn-outline"
            on:click={() => { onSendDecision("deny"); onClose(); }}
            disabled={!selectedRunId || status !== "connected"}
            type="button"
          >拒绝</button>
          <button
            class="btn-primary"
            on:click={() => { onSendDecision("approve"); onClose(); }}
            disabled={!selectedRunId || status !== "connected"}
            type="button"
          >同意</button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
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

  .modal:focus {
    outline: none;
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
  }

  .approval-meta {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }

  .risk-pill {
    display: inline-flex;
    align-items: center;
    padding: 4px 8px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    font-weight: 900;
    font-size: 12px;
  }

  .risk-pill[data-kind="read"] {
    background: color-mix(in srgb, #38bdf8 12%, transparent);
    border-color: color-mix(in srgb, #38bdf8 25%, transparent);
    color: color-mix(in srgb, #38bdf8 42%, var(--text));
  }

  .risk-pill[data-kind="write"] {
    background: color-mix(in srgb, var(--warning) 12%, transparent);
    border-color: color-mix(in srgb, var(--warning) 25%, transparent);
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
  }

  .risk-pill[data-kind="exec"] {
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border-color: color-mix(in srgb, var(--danger) 25%, transparent);
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
  }

  .risk-pill[data-kind="other"] {
    background: color-mix(in srgb, var(--muted) 12%, transparent);
    border-color: color-mix(in srgb, var(--muted) 25%, transparent);
    color: var(--text-secondary);
  }

  .approval-summary {
    margin-top: 10px;
    color: var(--text-strong);
  }

  .approval-summary code {
    font-size: 12px;
  }

  .approval-prompt {
    margin-top: 10px;
    font-size: 13px;
    color: var(--text-strong);
    white-space: pre-wrap;
    word-break: break-word;
  }

  .approval-extra {
    margin-top: 10px;
  }

  .approval-details {
    margin-top: 10px;
  }

  .approval-details summary {
    cursor: pointer;
    font-weight: 900;
    color: var(--text-secondary);
  }

  .modal-actions {
    margin-top: 12px;
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: flex-end;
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
  }

  .meta-k {
    color: var(--muted);
    font-weight: 900;
  }

  .meta-v {
    color: var(--text-strong);
    font-weight: 900;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .approval-questions-title {
    font-size: 12px;
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    font-weight: 800;
    margin-bottom: 6px;
  }

  .approval-questions-json {
    margin: 0;
    padding: 10px 12px;
    border-radius: var(--radius-lg);
    border: 1px solid rgba(249, 115, 22, 0.25);
    background: var(--bg-canvas);
    font-size: 12px;
    white-space: pre-wrap;
    word-break: break-word;
    overflow: auto;
    max-height: 240px;
  }

  .approval-answers-label {
    display: block;
    margin-top: 10px;
    font-size: 12px;
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    font-weight: 800;
  }

  .approval-answers {
    width: 100%;
    margin-top: 6px;
    font-size: 12px;
  }

  /* Paper & Ink refinements (WEB-087) */
  .modal-overlay {
    background: color-mix(in srgb, #0b0f0d 52%, transparent);
    backdrop-filter: blur(3px);
    padding: 20px;
  }

  .modal {
    max-width: 560px;
    border-radius: 12px;
    border: 1px solid var(--border-strong);
    background: var(--surface);
    color: var(--text);
    padding: 20px;
    box-shadow: var(--shadow-md);
  }

  .modal-head {
    align-items: baseline;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border);
  }

  .modal-title {
    font-size: 15px;
    font-weight: 620;
    letter-spacing: -0.01em;
  }

  .modal-body {
    margin-top: 14px;
    color: var(--text);
  }

  .modal-actions {
    margin-top: 16px;
    gap: 8px;
  }

  @media (max-width: 640px) {
    .modal-overlay {
      padding: 12px;
      align-items: flex-end;
    }

    .modal {
      border-radius: 14px;
      padding: 16px;
    }
  }

  .risk-pill {
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: color-mix(in srgb, var(--warning) 82%, var(--text));
    font-size: 11.5px;
    font-weight: 560;
  }

  .approval-meta {
    gap: 10px;
  }

  .approval-meta .meta-pill {
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    font-size: 12px;
  }

  .approval-meta .meta-k {
    font-family: var(--font-mono);
    font-size: 10.5px;
    font-weight: 500;
    color: var(--text-dim);
  }

  .approval-meta .meta-v,
  .approval-meta .meta-v code {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--text);
  }

  .approval-summary {
    margin-top: 10px;
    padding: 8px 10px;
    border-radius: 7px;
    background: var(--surface-2);
  }

  .approval-summary code,
  .approval-questions-json,
  .approval-answers,
  .approval-details pre {
    font-family: var(--font-mono);
    font-size: 11.5px;
    line-height: 1.55;
  }

  .approval-summary code {
    white-space: pre-wrap;
    word-break: break-word;
  }

  .approval-prompt {
    margin-top: 12px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text);
    font-size: 13.5px;
  }

  .approval-extra {
    margin-top: 12px;
    font-size: 12px;
    color: var(--text-dim);
  }

  .approval-questions-json,
  .approval-answers {
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
  }

  .approval-answers {
    padding: 8px 10px;
    font-size: 12px;
  }

  .approval-details {
    margin-top: 12px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
  }

  .approval-details pre {
    border-radius: 7px;
    background: var(--surface-2);
    padding: 10px;
  }

</style>
