<script lang="ts">
  import type { SessionTodo } from "../stores/types";
  import { sessionTodoProgress, todoStatusState, todoStatusLabel } from "../stores/utils";

  export let todos: any[] = [];
  export let todoText: string = "";
  export let todoSuggestions: string[] = [];
  export let structuredTodos: SessionTodo[] | null = null;
  export let selectedRunId: string = "";

  export let onAddTodo: (text: string) => void = () => {};
  export let onToggleTodo: (id: string) => void = () => {};
  export let onRemoveTodo: (id: string) => void = () => {};

  let localTodoText = "";

  $: localTodoText = todoText;
  $: hasStructured = structuredTodos !== null;
  $: progress = sessionTodoProgress(structuredTodos ?? []);
  $: completedTotal = structuredTodos?.length ?? 0;

  function addTodo() {
    if (localTodoText.trim()) {
      onAddTodo(localTodoText);
      localTodoText = "";
    }
  }
</script>

<h2>待办</h2>

{#if hasStructured}
  <section class="structured-todos" data-testid="structured-todos" aria-label="OpenCode 计划">
    <div class="structured-head">
      <span class="structured-kicker">OpenCode 计划</span>
      {#if completedTotal > 0}
        <span
          class="structured-count"
          data-testid="structured-todo-progress"
          aria-label={`已完成 ${progress.completed} / ${progress.total}`}
        >已完成 {progress.completed} / {progress.total}</span>
      {/if}
    </div>
    {#if completedTotal === 0}
      <div class="structured-empty">OpenCode 暂无计划</div>
    {:else}
      <ul class="structured-list" role="list">
        {#each structuredTodos ?? [] as t, idx (`${idx}-${t.content}`)}
          {@const state = todoStatusState(t.status)}
          <li class="structured-item" data-testid="structured-todo-item" data-status={state}>
            <span class="structured-mark state-{state}" aria-hidden="true">
              {state === "completed" ? "✓" : state === "cancelled" ? "×" : state === "in_progress" ? "◐" : "○"}
            </span>
            <span class="structured-content" class:done={state === "completed" || state === "cancelled"}>{t.content}</span>
            <span class="structured-status">{todoStatusLabel(t.status)}</span>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="structured-source">由 OpenCode 自动同步</div>
  </section>
{/if}

{#if !hasStructured && todoSuggestions.length > 0}
  <div class="todo-suggestions">
    <strong>建议（来自输出）</strong>
    <ul>
      {#each todoSuggestions as s (s)}
        <li>
          <button on:click={() => onAddTodo(s)} disabled={!selectedRunId}>添加</button>
          {s}
        </li>
      {/each}
    </ul>
  </div>
{/if}

<div class="todo-local-head">本地补充</div>
<div class="todo-add-row">
  <input bind:value={localTodoText} placeholder="新增待办…" />
  <button on:click={addTodo} disabled={!selectedRunId}>
    添加
  </button>
</div>

{#if todos.length > 0}
  <ul class="todo-list">
    {#each todos as t (t.id)}
      <li>
        <label class="todo-item">
          <input type="checkbox" checked={t.done} on:change={() => onToggleTodo(t.id)} />
          <span class:done={t.done}>{t.text}</span>
        </label>
        <button on:click={() => onRemoveTodo(t.id)}>移除</button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  h2 {
    margin: 0 0 8px;
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
  }
  .structured-todos {
    margin: 0 0 10px;
    padding: 9px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md, 12px);
    background: color-mix(in srgb, var(--surface-2) 60%, var(--surface));
    min-width: 0;
  }
  .structured-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 7px;
  }
  .structured-kicker {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    color: var(--accent-bright);
  }
  .structured-count {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .structured-list {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .structured-item {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    align-items: start;
    gap: 7px;
    min-width: 0;
    font-size: 12px;
    line-height: 1.45;
    color: var(--text);
  }
  .structured-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    margin-top: 1px;
    border-radius: 50%;
    font-size: 10px;
    font-weight: 700;
    line-height: 1;
  }
  .structured-mark.state-pending {
    border: 1px solid var(--border);
    color: var(--text-dim);
  }
  .structured-mark.state-in_progress {
    border: 1px solid color-mix(in srgb, var(--accent) 50%, var(--border));
    background: color-mix(in srgb, var(--accent) 16%, var(--surface));
    color: var(--accent-bright);
  }
  .structured-mark.state-completed {
    border: 1px solid color-mix(in srgb, var(--success) 55%, var(--border));
    background: color-mix(in srgb, var(--success) 18%, var(--surface));
    color: var(--success);
  }
  .structured-mark.state-cancelled {
    border: 1px solid var(--border);
    color: var(--text-dim);
  }
  .structured-content {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .structured-content.done {
    text-decoration: line-through;
    color: var(--text-dim);
  }
  .structured-status {
    font-size: 11px;
    line-height: 1.5;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .structured-empty {
    font-size: 12px;
    color: var(--text-dim);
  }
  .structured-source {
    margin: 7px 0 0;
    font-size: 10.5px;
    color: var(--text-dim);
  }
  .todo-local-head {
    margin: 8px 0 6px;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-dim);
  }
  .todo-add-row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
    margin-bottom: 8px;
  }
  .todo-suggestions {
    margin: 8px 0;
    padding: 8px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    color: var(--text);
    font-size: 12px;
  }
  .todo-suggestions strong {
    display: block;
    margin-bottom: 4px;
    font-size: 11px;
    color: var(--text-dim);
  }
  .todo-suggestions ul,
  .todo-list {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .todo-suggestions li,
  .todo-list li {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-size: 12px;
    color: var(--text);
  }
  .todo-item {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    overflow-wrap: anywhere;
  }
  .done {
    text-decoration: line-through;
    color: var(--text-dim);
  }

  /* Paper & Ink refinements (WEB-087) */
  h2 {
    margin-bottom: 10px;
    font-size: 13px;
    font-weight: 610;
    letter-spacing: -0.01em;
  }

  .structured-todos {
    margin: 0 0 12px;
    padding: 0 0 12px;
    border: 0;
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    background: transparent;
  }

  .structured-head {
    margin-bottom: 8px;
  }

  .structured-kicker {
    font-family: var(--font-mono);
    font-size: 10px;
    font-weight: 540;
    letter-spacing: 0.04em;
    color: var(--accent-bright);
  }

  .structured-count {
    font-size: 11px;
    font-weight: 520;
  }

  .structured-list {
    gap: 7px;
  }

  .structured-mark {
    width: 14px;
    height: 14px;
    border-radius: 4px;
    font-size: 9px;
  }

  .structured-mark.state-in_progress {
    border-radius: 50%;
  }

  .structured-mark.state-completed {
    border-radius: 4px;
    background: transparent;
  }

  .structured-status {
    font-size: 10.5px;
    font-weight: 500;
  }

  .todo-source {
    font-family: var(--font-mono);
  }

  .todo-suggestions {
    margin: 10px 0;
    padding: 10px;
    border: 0;
    border-radius: 7px;
    background: color-mix(in srgb, var(--surface-2) 55%, transparent);
  }

  .todo-add-row {
    gap: 6px;
  }

  .todo-list,
  .todo-suggestions ul {
    gap: 7px;
  }

</style>
