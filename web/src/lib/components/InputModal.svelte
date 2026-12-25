<script lang="ts">
  export let show: boolean = false;
  export let text: string = "";
  export let selectedRunId: string = "";
  export let status: string = "";

  export let onClose: () => void = () => {};
  export let onSend: () => void = () => {};
  export let onQuickInput: (text: string) => void = () => {};

  let textareaEl: HTMLTextAreaElement;
  let localText = "";

  $: localText = text;

  function handleSend() {
    onSend();
  }
</script>

{#if show}
  <div class="modal-overlay" role="dialog" aria-modal="true">
    <div class="modal">
      <div class="modal-head">
        <div class="modal-title">输入</div>
        <button class="secondary" on:click={onClose} type="button">关闭</button>
      </div>
      <div class="modal-body">
        <textarea
          class="input-textarea"
          bind:this={textareaEl}
          bind:value={localText}
          placeholder=""
          rows="3"
        ></textarea>
        <div class="quick-inputs">
          <button class="secondary" on:click={() => onQuickInput("y\n")} type="button">y</button>
          <button class="secondary" on:click={() => onQuickInput("n\n")} type="button">n</button>
          <button class="secondary" on:click={() => onQuickInput("continue\n")} type="button">continue</button>
        </div>
      </div>
      <div class="modal-actions">
        <button class="secondary" on:click={onClose} type="button">取消</button>
        <button on:click={handleSend} disabled={!selectedRunId || status !== "connected"} type="button">发送</button>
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

  .input-textarea {
    width: 100%;
    min-height: 96px;
    padding: 10px 12px;
    border-radius: var(--radius-lg);
    border: 1px solid var(--border);
    background: var(--bg-input);
    font: inherit;
    font-size: 13px;
    color: var(--text-strong);
    box-sizing: border-box;
    resize: vertical;
  }

  .quick-inputs {
    margin-top: 10px;
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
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

  .input-textarea {
    min-height: 112px;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid var(--border-strong);
    background: var(--surface-2);
    color: var(--text);
    font-size: 13px;
    line-height: 1.55;
  }

  .input-textarea:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .quick-inputs {
    gap: 6px;
  }

</style>
