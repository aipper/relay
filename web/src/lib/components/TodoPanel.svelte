<script lang="ts">
  export let todos: any[] = [];
  export let todoText: string = "";
  export let todoSuggestions: string[] = [];
  export let selectedRunId: string = "";

  export let onAddTodo: (text: string) => void = () => {};
  export let onToggleTodo: (id: string) => void = () => {};
  export let onRemoveTodo: (id: string) => void = () => {};

  let localTodoText = "";

  $: localTodoText = todoText;

  function addTodo() {
    if (localTodoText.trim()) {
      onAddTodo(localTodoText);
      localTodoText = "";
    }
  }
</script>

<h2>待办</h2>
<div class="todo-add-row">
  <input bind:value={localTodoText} placeholder="新增待办…" />
  <button on:click={addTodo} disabled={!selectedRunId}>
    添加
  </button>
</div>

{#if todoSuggestions.length > 0}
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
</style>
