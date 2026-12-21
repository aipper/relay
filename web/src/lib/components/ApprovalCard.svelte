<script lang="ts">
  import { normalizePermissionActions } from "../stores/utils";

  export let awaiting: any = null;
  export let runTool: string = "";
  export let status: string = "";
  export let approvalForSession: boolean = false;
  export let approvalAnswersJson: string = "";

  export let onSendDecision: (decision: string) => void = () => {};
  export let onSendAction: (actionId: string) => void = () => {};
  export let onOpenModal: () => void = () => {};
  export let onToggleApprovalForSession: () => void = () => {};

  const ACTION_RANK: Record<string, number> = { abort: 0, deny: 1, custom: 2, approve: 3 };

  $: actionList = normalizePermissionActions(awaiting?.actions).sort(
    (a, b) => (ACTION_RANK[a.behavior] ?? 2) - (ACTION_RANK[b.behavior] ?? 2),
  );

  function actionClass(behavior: string): string {
    if (behavior === "approve") return "btn-primary";
    if (behavior === "abort") return "btn-danger-outline";
    return "btn-outline";
  }
</script>

{#if awaiting}
  <div class="approval-card">
    <div class="approval-card-top">
      <span class="meta-pill">
        <span class="meta-k">tool</span>
        <span class="meta-v">{runTool}</span>
      </span>
      {#if awaiting.op_tool}
        <span class="session-op">{awaiting.op_tool}</span>
      {/if}
      {#if awaiting.op_args_summary}
        <span class="session-op-args">{awaiting.op_args_summary}</span>
      {/if}
      <button class="btn-ghost approval-card-detail" data-testid="open-approval-detail" type="button" on:click={onOpenModal}>查看参数</button>
    </div>
    {#if awaiting.prompt}
      <div class="approval-card-prompt">{awaiting.prompt}</div>
    {/if}

    <div class="approval-card-footer">
      <label class="checkbox">
        <input type="checkbox" checked={approvalForSession} on:change={onToggleApprovalForSession} disabled={!awaiting.op_tool || status !== "connected"} />
        本会话允许{#if awaiting.op_tool}（<code>{awaiting.op_tool}</code>）{/if}
      </label>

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

      <div class="approval-card-actions">
        {#if actionList.length > 0}
          {#each actionList as action (action.id)}
            <button
              class={actionClass(action.behavior)}
              type="button"
              disabled={status !== "connected"}
              on:click={() => onSendAction(action.id)}
            >{action.label}</button>
          {/each}
        {:else}
          <button class="btn-outline" type="button" disabled={status !== "connected"} on:click={() => onSendDecision("deny")}>拒绝</button>
          <button class="btn-primary" type="button" disabled={status !== "connected"} on:click={() => onSendDecision("approve")}>同意</button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .approval-card {
    width: 100%;
    box-sizing: border-box;
    border-radius: var(--radius-lg);
    border: 1px solid color-mix(in srgb, var(--warning) 32%, var(--border));
    background: color-mix(in srgb, var(--warning) 9%, var(--surface));
    padding: 12px 14px;
    box-shadow: var(--shadow-sm);
  }

  .approval-card-top {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }

  .approval-card-detail {
    margin-left: auto;
    padding: 4px 8px;
    font-size: 12px;
  }

  .approval-card-prompt {
    margin-top: 8px;
    font-size: 12px;
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    word-break: break-word;
    white-space: pre-wrap;
  }

  .approval-card-footer {
    margin-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    text-align: left;
  }

  .approval-card-actions {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
    flex-wrap: wrap;
  }

  .approval-questions-title {
    font-size: 12px;
    color: color-mix(in srgb, var(--warning) 62%, var(--text));
    font-weight: 700;
    margin-bottom: 6px;
  }

  .approval-questions-json {
    margin: 0;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    border: 1px solid color-mix(in srgb, var(--warning) 26%, var(--border));
    background: var(--bg);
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
    font-weight: 700;
  }

  .approval-answers {
    width: 100%;
    margin-top: 6px;
    font-size: 12px;
  }

  .session-op,
  .session-op-args {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", "Courier New", monospace;
    font-size: 12px;
    background: color-mix(in srgb, var(--surface-2) 60%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--accent) 22%, var(--border));
    padding: 2px 6px;
    border-radius: 7px;
  }
</style>
