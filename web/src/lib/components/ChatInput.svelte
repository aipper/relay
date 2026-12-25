<script lang="ts">
  import { tick } from "svelte";

  let {
    selectedRunId = "",
    status = "",
    selectedRunReady = false,
    selectedAwaiting = null as any,
    awaitingIsApproval = ((a: any) => false) as (a: any) => boolean,
    awaitingWantsYesNo = ((a: any) => false) as (a: any) => boolean,
    onSendChatInput = ((text: string) => {}) as (text: string) => void,
    onOpenInputModal = ((text: string) => {}) as (text: string) => void,
    isStale = false,
    threadBusy = false,
    endedHint = "",
  } = $props();

  const commands = [
    { cmd: "/new", label: "新对话", desc: "开始新的对话" },
    { cmd: "/reset", label: "重置", desc: "重置当前对话" },
    { cmd: "/model", label: "切换模型", desc: "更换 LLM 模型" },
    { cmd: "/session", label: "切换会话", desc: "切换到指定会话" },
    { cmd: "/skills", label: "浏览 Skills", desc: "列出可用 skills" },
    { cmd: "/retry", label: "重试", desc: "重试上一次回复" },
    { cmd: "/undo", label: "撤销", desc: "撤销上一步" },
    { cmd: "/compress", label: "压缩", desc: "压缩上下文节省 token" },
    { cmd: "/usage", label: "用量", desc: "查看 token 用量统计" },
    { cmd: "/insights", label: "洞察", desc: "查看 AI 行为洞察" },
    { cmd: "/stop", label: "中断", desc: "中断当前处理" },
  ];

  const quickPrompts = [
    { key: "#解释", label: "解释代码", desc: "解释选中的代码", text: "请解释这段代码的作用和设计意图" },
    { key: "#测试", label: "写测试", desc: "为函数补单元测试", text: "为这段代码编写单元测试，覆盖主要分支和边界情况" },
    { key: "#重构", label: "重构", desc: "提升可读性", text: "重构这段代码，提升可读性和可维护性，保持行为不变" },
    { key: "#审查", label: "代码审查", desc: "指出问题", text: "审查这段代码，指出潜在 bug、风格问题和改进建议" },
    { key: "#修复", label: "修复 bug", desc: "定位并修复", text: "找出这段代码里的 bug 并给出最小修复" },
    { key: "#文档", label: "补文档", desc: "加注释/文档", text: "为这个文件补充文档注释，说明公开接口的用法" },
    { key: "#优化", label: "性能优化", desc: "提速/降耗", text: "分析这段代码的性能瓶颈并给出优化方案" },
    { key: "#格式化", label: "格式化", desc: "统一风格", text: "按项目规范格式化这段代码" },
  ];

  let localText = $state("");
  let textareaEl: HTMLTextAreaElement;
  let showCommands = $state(false);
  let filteredCommands: typeof commands = $state([]);
  let selectedIdx = $state(0);
  let showPrompts = $state(false);
  let filteredPrompts: typeof quickPrompts = $state([]);
  let selectedPromptIdx = $state(0);

  function updateCommands() {
    const text = localText;
    const match = text.match(/^\/([a-z]*)$/i);
    if (match) {
      const partial = match[1]!.toLowerCase();
      filteredCommands = commands.filter((c) => partial.length === 0 || c.cmd.slice(1).startsWith(partial));
      selectedIdx = 0;
      showCommands = filteredCommands.length > 0;
    } else {
      showCommands = false;
    }
  }

  function updatePrompts() {
    const text = localText;
    const match = text.match(/^#(\S*)$/);
    if (match) {
      const partial = match[1] ?? "";
      filteredPrompts = quickPrompts.filter((p) => partial.length === 0 || p.key.slice(1).startsWith(partial));
      selectedPromptIdx = 0;
      showPrompts = filteredPrompts.length > 0;
    } else {
      showPrompts = false;
    }
  }

  // Phase A (paseo-absorb-v1): exact-match local slash commands.
  // Mirrors paseo client-slash-commands semantics: intercept only on
  // exact match, no-args, no-attachments. ChatInput has no attachments
  // prop, so the no-attachments condition is vacuously true here.
  const LOCAL_COMMANDS = new Set(["/quit", "/clear"]);

  function isLocalCommand(text: string): boolean {
    return LOCAL_COMMANDS.has(text.trim());
  }

  function handleLocalCommand(_cmd: string): void {
    // /clear: drop the draft locally; /quit: no-op in the PWA (no PTY to quit).
    // Intentionally never calls onSendChatInput so nothing reaches run.send_input.
    localText = "";
    showCommands = false;
    showPrompts = false;
  }

  function handleSend() {
    if (threadBusy || !localText.trim()) return;
    if (isLocalCommand(localText)) {
      handleLocalCommand(localText.trim());
      return;
    }
    onSendChatInput(localText);
    localText = "";
    showCommands = false;
    showPrompts = false;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (showCommands) {
      if (e.key === "ArrowDown") { e.preventDefault(); selectedIdx = (selectedIdx + 1) % filteredCommands.length; return; }
      if (e.key === "ArrowUp") { e.preventDefault(); selectedIdx = (selectedIdx - 1 + filteredCommands.length) % filteredCommands.length; return; }
      if (e.key === "Tab" || e.key === "Enter") {
        const cmd = filteredCommands[selectedIdx];
        if (cmd) {
          e.preventDefault();
          localText = cmd.cmd + " ";
          showCommands = false;
          tick().then(() => textareaEl?.focus());
          return;
        }
      }
      if (e.key === "Escape") { showCommands = false; return; }
    }
    if (showPrompts) {
      if (e.key === "ArrowDown") { e.preventDefault(); selectedPromptIdx = (selectedPromptIdx + 1) % filteredPrompts.length; return; }
      if (e.key === "ArrowUp") { e.preventDefault(); selectedPromptIdx = (selectedPromptIdx - 1 + filteredPrompts.length) % filteredPrompts.length; return; }
      if (e.key === "Tab" || e.key === "Enter") {
        const p = filteredPrompts[selectedPromptIdx];
        if (p) {
          e.preventDefault();
          localText = p.text;
          showPrompts = false;
          tick().then(() => textareaEl?.focus());
          return;
        }
      }
      if (e.key === "Escape") { showPrompts = false; return; }
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      handleSend();
    }
  }

  function selectCommand(cmd: string) {
    localText = cmd + " ";
    showCommands = false;
    tick().then(() => textareaEl?.focus());
  }

  function selectPrompt(p: { text: string }) {
    localText = p.text;
    showPrompts = false;
    tick().then(() => textareaEl?.focus());
  }

  function handleInput() {
    updateCommands();
    updatePrompts();
  }

  function insertSlash() {
    localText = "/";
    showPrompts = false;
    updateCommands();
    tick().then(() => textareaEl?.focus());
  }
</script>

<div class="chat-input-wrapper">
  {#if isStale}
    <div class="stale-strip" role="status">会话已结束：发送前会先确认，建议新建会话</div>
  {/if}
  {#if showCommands}
    <div class="cmd-popup" role="listbox">
      {#each filteredCommands as cmd, i (cmd.cmd)}
        <button
          class="cmd-item"
          class:selected={i === selectedIdx}
          role="option"
          aria-selected={i === selectedIdx}
          onclick={() => selectCommand(cmd.cmd)}
          onmouseenter={() => (selectedIdx = i)}
          type="button"
        >
          <span class="cmd-key">{cmd.cmd}</span>
          <span class="cmd-label">{cmd.label}</span>
          <span class="cmd-desc">{cmd.desc}</span>
        </button>
      {/each}
    </div>
  {/if}
  {#if showPrompts}
    <div class="cmd-popup prompt-popup" role="listbox">
      {#each filteredPrompts as p, i (p.key)}
        <button
          class="cmd-item"
          class:selected={i === selectedPromptIdx}
          role="option"
          aria-selected={i === selectedPromptIdx}
          onclick={() => selectPrompt(p)}
          onmouseenter={() => (selectedPromptIdx = i)}
          type="button"
        >
          <span class="cmd-key">{p.key}</span>
          <span class="cmd-label">{p.label}</span>
          <span class="cmd-desc">{p.desc}</span>
        </button>
      {/each}
    </div>
  {/if}
  <div class="chat-inputbar" data-stale={isStale ? "1" : "0"}>
    <button
      class="icon-btn"
      onclick={() => onOpenInputModal(localText)}
      disabled={!selectedRunId || status !== "connected"}
      type="button"
      title="附件 / 更多"
      aria-label="附件 / 更多"
    >
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14M5 12h14"/></svg>
    </button>
    <button
      class="icon-btn slash-btn"
      onclick={insertSlash}
      disabled={!selectedRunId || status !== "connected"}
      type="button"
      title="插入 / 命令"
      aria-label="插入斜杠命令"
    >/</button>
    <textarea
      data-testid="chat-input"
      class="chat-textarea"
      bind:this={textareaEl}
      bind:value={localText}
      rows="2"
      onkeydown={handleKeydown}
      oninput={handleInput}
      placeholder={
        threadBusy
          ? (endedHint.includes("恢复") ? "恢复并发送中…" : "发送中…")
          : isStale
          ? "会话已结束：发送前会先确认，建议新建会话"
          : selectedAwaiting && (awaitingIsApproval(selectedAwaiting) || awaitingWantsYesNo(selectedAwaiting))
            ? "待确认（Proceed?）：输入 y/n 或用上方按钮"
            : "输入消息（/ 命令）"
      }
      disabled={!selectedRunId || status !== "connected" || threadBusy}
    ></textarea>
    <button
      data-testid="chat-send"
      class="send-btn"
      onclick={handleSend}
      disabled={!selectedRunId || status !== "connected" || threadBusy || !localText.trim()}
      type="button"
      title={threadBusy ? (endedHint.includes("恢复") ? "恢复并发送中…" : "发送中…") : "发送"}
      aria-label={threadBusy ? (endedHint.includes("恢复") ? "恢复并发送中…" : "发送中…") : "发送"}
    >
      {#if threadBusy && endedHint.includes("恢复")}
        <span class="send-busy-text">恢复并发送中…</span>
      {:else}
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5M5 12l7-7 7 7"/></svg>
      {/if}
    </button>
  </div>
</div>

<style>
  .chat-input-wrapper {
    position: relative;
    flex: 0 0 auto;
    z-index: 10;
    background: var(--bg);
    border-top: 1px solid var(--border);
    padding-top: var(--s-3);
    padding-bottom: var(--s-2);
  }

  .stale-strip {
    font-size: 12px;
    color: var(--warning);
    background: var(--surface-2);
    border: 1px dashed var(--warning);
    border-radius: 10px;
    padding: 8px 12px;
    margin-bottom: 8px;
  }

  .cmd-popup {
    position: absolute;
    bottom: 100%;
    left: 0;
    right: 0;
    z-index: 30;
    max-height: 240px;
    overflow-y: auto;
    border-radius: 14px;
    border: 1px solid var(--border);
    background: var(--surface);
    box-shadow: 0 20px 48px rgba(0, 0, 0, 0.4);
    margin-bottom: 8px;
    padding: 6px;
  }

  .cmd-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 9px 10px;
    border: none;
    border-radius: 10px;
    background: transparent;
    color: var(--text);
    font-size: 13px;
    text-align: left;
    cursor: pointer;
  }

  .cmd-item.selected {
    background: var(--user-bubble-bg);
  }

  .cmd-key {
    font-family: "Geist Mono", monospace;
    font-weight: 700;
    color: var(--accent-bright);
    min-width: 80px;
  }

  .cmd-label {
    font-weight: 600;
    min-width: 60px;
  }

  .cmd-desc {
    color: var(--text-dim);
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chat-inputbar {
    display: flex;
    gap: 8px;
    align-items: flex-end;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 20px;
    padding: 8px;
  }

  .chat-inputbar[data-stale="1"] {
    border-style: dashed;
    border-color: var(--warning);
  }

  .chat-textarea {
    flex: 1;
    min-height: 44px;
    max-height: 160px;
    resize: none;
    background: transparent;
    border: none;
    color: var(--text);
    font-size: 14px;
    line-height: 1.5;
    padding: 10px 8px;
    outline: none;
  }

  .chat-textarea::placeholder {
    color: var(--text-dim);
    opacity: 0.7;
  }

  .icon-btn {
    flex: 0 0 auto;
    width: 36px;
    height: 36px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--surface-2);
    color: var(--text-dim);
    border: 1px solid var(--border);
    cursor: pointer;
    font-size: 16px;
    font-weight: 700;
    padding: 0;
  }

  .icon-btn:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--user-bubble-border);
  }

  .send-btn {
    flex: 0 0 auto;
    width: 40px;
    height: 40px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--accent);
    color: #fff;
    border: none;
    cursor: pointer;
    padding: 0;
  }

  .send-btn:hover:not(:disabled) {
    filter: brightness(1.12);
  }

  .send-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  @media (max-width: 640px) {
    .chat-inputbar {
      border-radius: 18px;
    }
  }

  /* Mobile paseo-style slim composer: compact single row, desktop untouched. */
  @media (max-width: 767px) {
    .chat-input-wrapper {
      padding-top: 6px;
    }
    .chat-inputbar {
      gap: 6px;
      padding: 4px;
    }
    .icon-btn {
      width: 28px;
      height: 28px;
      font-size: 14px;
    }
    .send-btn {
      width: 32px;
      height: 32px;
    }
    .chat-textarea {
      font-size: var(--fs-input);
      line-height: 1.4;
      min-height: 32px;
      padding: 5px 8px;
    }
  }

  .send-busy-text { font-size: 12px; font-weight: 600; white-space: nowrap; }
  .chat-inputbar .send-btn:has(.send-busy-text) { width: auto; padding: 0 12px; }


  /* Paper & Ink refinements (WEB-087) */
  .chat-input-wrapper {
    padding: 8px 22px 16px;
    border-top: 0;
    background: var(--surface);
  }

  .chat-inputbar {
    gap: 4px;
    align-items: flex-end;
    padding: 7px 8px 7px 9px;
    border: 1px solid var(--border-strong);
    border-radius: 14px;
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    transition: border-color var(--t-fast) ease, box-shadow var(--t-fast) ease;
  }

  .chat-inputbar:focus-within {
    border-color: color-mix(in srgb, var(--accent) 58%, var(--border));
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .chat-textarea {
    padding: 9px 6px;
    font-size: 14px;
    line-height: 1.5;
  }

  .icon-btn {
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-dim);
    font-size: 15px;
    font-weight: 540;
  }

  .icon-btn:hover:not(:disabled) {
    color: var(--text);
    border: 0;
    background: var(--surface-2);
  }

  .send-btn {
    width: 36px;
    height: 36px;
    border-radius: 9px;
    background: var(--accent);
    border: 1px solid color-mix(in srgb, var(--accent) 86%, #000);
  }

  .send-btn:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 88%, #000);
    filter: none;
  }

  .cmd-popup {
    border-radius: 10px;
    box-shadow: var(--shadow-md);
  }

  .cmd-item {
    padding: 8px 9px;
    border-radius: 6px;
  }

  .cmd-key {
    font-family: var(--font-mono);
    font-weight: 540;
  }

  .stale-strip {
    border-radius: 8px;
    border: 0;
    border-left: 2px solid var(--warning);
    background: color-mix(in srgb, var(--warning) 8%, transparent);
  }

  @media (max-width: 767px) {
    .chat-input-wrapper {
      padding: 6px 10px calc(8px + env(safe-area-inset-bottom, 0px));
    }

    .chat-inputbar {
      gap: 2px;
      padding: 4px 5px;
      border-radius: 14px;
    }

    .icon-btn {
      width: 44px;
      height: 44px;
      border-radius: 10px;
    }

    .send-btn {
      width: 44px;
      height: 44px;
      border-radius: 10px;
    }

    .chat-textarea {
      min-height: 40px;
      padding: 10px 6px;
      font-size: var(--fs-input);
    }
  }

</style>
