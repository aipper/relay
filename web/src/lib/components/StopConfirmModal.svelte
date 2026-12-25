<script lang="ts">
  export let show: boolean = false;
  export let runId: string = "";
  export let status: string = "";

  export let onClose: () => void = () => {};
  export let onStop: (signal: string) => void = () => {};
</script>

{#if show}
  <div class="modal-overlay" role="dialog" aria-modal="true">
    <div class="modal">
      <div class="modal-head">
        <div class="modal-title">停止会话</div>
        <button class="secondary" on:click={onClose} type="button">关闭</button>
      </div>
      <div class="modal-body">
        <code>{runId}</code>
      </div>
      <div class="modal-actions">
        <button class="secondary" on:click={onClose} type="button">取消</button>
        <button
          on:click={() => { onStop("term"); onClose(); }}
          disabled={!runId || status !== "connected"}
          type="button"
        >
          停止
        </button>
        <button
          class="danger"
          on:click={() => { onStop("kill"); onClose(); }}
          disabled={!runId || status !== "connected"}
          type="button"
        >
          强制停止
        </button>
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

  .modal-actions {
    margin-top: 12px;
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .modal-actions .secondary {
    background: var(--bg-surface);
  }

  button.danger {
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border-color: color-mix(in srgb, var(--danger) 26%, transparent);
    color: var(--danger);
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

  .modal-actions .secondary {
    background: transparent;
  }

  button.danger {
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-color: color-mix(in srgb, var(--danger) 30%, var(--border));
    color: var(--danger);
  }

</style>
