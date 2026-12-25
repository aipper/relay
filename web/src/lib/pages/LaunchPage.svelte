<script lang="ts">
  import { relay } from "../stores/relay-store.svelte";
  import { providerSessionDisplayTitle, providerSessionReason } from "../threads";

  let providerSearchTimer: ReturnType<typeof setTimeout> | null = null;
  function onProviderQueryInput(value: string) {
    relay.providerSessionQuery = value;
    if (providerSearchTimer) clearTimeout(providerSearchTimer);
    providerSearchTimer = setTimeout(() => { void relay.searchProviderSessions(value); }, 250);
  }

  function selectHost(ev: Event) {
    relay.startHostId = (ev.currentTarget as HTMLSelectElement).value;
    relay.clearStartProjectBinding();
    relay.providerSessionSelectedKey = "";
    relay.providerSessionProjectId = "";
    relay.providerSessionRestoreError = "";
    setTimeout(() => relay.maybeLoadProviderSessions(), 0);
  }

  function selectStartTool(ev: Event) {
    relay.startTool = (ev.currentTarget as HTMLSelectElement).value;
    relay.startOpencodeModel = "";
    relay.providerSessionSelectedKey = "";
    relay.providerSessionProjectId = "";
    relay.providerSessionRestoreError = "";
    setTimeout(() => relay.maybeLoadProviderSessions(), 0);
  }

  function candidateKey(c: { provider: string; native_session_id: string }): string {
    return `${c.provider}:${c.native_session_id}`;
  }

  function hostProjects() {
    return relay.projects.filter((p) => p.host_id === relay.startHostId && !p.archived_at);
  }
</script>

<div class="page-section">
  <h2 class="page-title">启动运行</h2>
  <p class="page-desc">在远程主机上启动一个 AI 编码会话</p>
  {#if relay.startProject}
    <p class="project-hint" data-testid="start-project-hint">目标项目：{relay.startProject.name}（{relay.startProject.host_id} · {relay.startProject.root_path}）</p>
  {/if}

  <div class="launch-form">
    <div class="field">
      <label class="field-label">主机</label>
      {#if relay.hosts.length > 0}
        <select class="select" bind:value={relay.startHostId} onchange={selectHost}>
          {#each relay.hosts as h (h.id)}
            <option value={h.id}>{h.id}{h.online ? "（在线）" : "（离线）"}</option>
          {/each}
        </select>
      {:else}
        <input class="input" bind:value={relay.startHostId} oninput={() => relay.clearStartProjectBinding()} placeholder="host-dev" />
      {/if}
    </div>

    <div class="field">
      <label class="field-label">工具</label>
      <select class="select" bind:value={relay.startTool} onchange={selectStartTool}>
        {#each relay.currentStartToolOptions as option (option.value)}
          <option value={option.value}>{option.label}</option>
        {/each}
      </select>
      <div class="field-hint">
        {#if relay.currentStartHostToolsLoading}
          正在检测该主机已安装的工具…
        {:else if relay.currentStartToolStatuses && relay.currentStartToolOptions.length > 0}
          可用工具：{relay.currentStartToolOptions.map((o) => o.label).join(" / ")}
        {:else if relay.currentStartToolStatuses && relay.currentStartToolOptions.length === 0}
          当前主机未检测到可用工具
        {:else}
          将根据所选主机动态检测可用工具
        {/if}
      </div>
    </div>

    {#if relay.startTool === "opencode" || relay.startTool === "pi"}
      <div class="field">
        <label class="field-label">模型</label>
        <select
          class="select"
          bind:value={relay.startOpencodeModel}
          disabled={relay.currentStartHostToolsLoading || relay.currentStartOpencodeModels.length === 0}
        >
          {#if relay.currentStartOpencodeModels.length === 0}
            <option value="">使用主机默认模型</option>
          {:else}
            {#each relay.currentStartOpencodeModels as model (model)}
              <option value={model}>{model}</option>
            {/each}
          {/if}
        </select>
        <div class="field-hint">
          {#if relay.currentStartHostToolsLoading}
            正在读取模型配置…
          {:else if relay.currentStartOpencodeModelsError}
            模型配置失败：{relay.currentStartOpencodeModelsError}
          {:else if relay.currentStartOpencodeModels.length > 0}
            将覆盖 {relay.startTool} 默认模型
            {#if relay.currentStartOpencodeDefaultModel}（默认：{relay.currentStartOpencodeDefaultModel}）{/if}
          {:else}
            未读取到显式模型列表，沿用主机默认
          {/if}
        </div>
      </div>

      <section class="provider-import" data-testid="provider-session-import" aria-label="已有 Provider 会话">
        <div class="provider-head">
          <span class="field-label" id="provider-import-label">已有 Provider 会话</span>
          <button class="link-btn" type="button" onclick={() => relay.loadProviderSessions()} disabled={relay.providerSessionsLoading || relay.status !== "connected"}>刷新</button>
        </div>
        <div class="provider-search">
          <input
            class="input"
            type="search"
            aria-label="搜索 Provider 会话"
            placeholder="搜索标题 / 会话 ID / 目录"
            value={relay.providerSessionQuery}
            oninput={(e) => onProviderQueryInput((e.currentTarget as HTMLInputElement).value)}
          />
        </div>
        {#if relay.providerSessionsLoading}
          <div class="provider-list provider-loading" aria-busy="true" aria-label="正在加载 Provider 会话">
            <div class="ps-skeleton"></div>
            <div class="ps-skeleton"></div>
            <div class="ps-skeleton"></div>
          </div>
        {:else if relay.providerSessionsError}
          <div class="provider-error" role="alert">
            加载 Provider 会话失败：{relay.providerSessionsError}
            <button class="link-btn" type="button" onclick={() => relay.loadProviderSessions()}>重试</button>
          </div>
        {:else if relay.providerSessions.length === 0}
          <div class="provider-empty" data-testid="provider-session-empty">没有找到 Provider 会话，可在下方用新目录启动新 Thread。</div>
        {:else}
          <ul class="provider-list" aria-labelledby="provider-import-label">
            {#each relay.providerSessions as c (candidateKey(c))}
              {@const bound = Boolean(c.bound || c.thread_id)}
              {@const unavailable = !c.resumable}
              <li
                class="ps-row"
                class:unbound={!bound}
                class:bound={bound}
                class:unavailable={unavailable}
                class:selected={relay.providerSessionSelectedKey === candidateKey(c)}
                data-provider-session={c.native_session_id}
              >
                <button
                  class="ps-main"
                  type="button"
                  disabled={(unavailable && !bound) || (bound && !c.thread_id)}
                  aria-pressed={relay.providerSessionSelectedKey === candidateKey(c)}
                  onclick={() => bound ? relay.openBoundProviderSession(c.thread_id ?? "") : relay.selectProviderSession(c)}
                >
                  <span class="ps-title-line">
                    <span class="ps-title">{providerSessionDisplayTitle(c)}</span>
                    <span class="ps-badge" data-kind={bound ? "bound" : "unbound"}>{bound ? `已绑定 · ${c.thread_title || c.thread_id || "Thread"}` : "未绑定"}</span>
                    {#if unavailable}
                      <span class="ps-reason" role="note">{providerSessionReason(c.unavailable_reason)}</span>
                    {/if}
                  </span>
                  <span class="ps-meta">
                    <code>{c.native_session_id}</code>
                    {#if c.cwd}<span class="ps-cwd" title={c.cwd}>{c.cwd}</span>{/if}
                    {#if c.updated_at}<span>{relay.formatRelativeTime(c.updated_at)}</span>{/if}
                  </span>
                </button>
                {#if bound && c.thread_id}
                  <button class="secondary ps-action" type="button" onclick={() => relay.openBoundProviderSession(c.thread_id ?? "")}>打开 Thread</button>
                {:else}
                  <button class="secondary ps-action" type="button" disabled={unavailable} onclick={() => relay.selectProviderSession(c)}>
                    {relay.providerSessionSelectedKey === candidateKey(c) ? "已选择" : "选择"}
                  </button>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}

        {#if relay.selectedProviderSession}
          {@const selected = relay.selectedProviderSession}
          {@const bound = Boolean(selected.bound || selected.thread_id)}
          <div class="provider-selected" data-testid="provider-session-selected">
            <div class="provider-selected-title">已选：{providerSessionDisplayTitle(selected)}</div>
            {#if bound}
              <div class="field-hint">已绑定 Thread：{selected.thread_title || selected.thread_id}</div>
              <button class="secondary" type="button" onclick={() => relay.openBoundProviderSession(selected.thread_id ?? "")}>打开 Thread</button>
            {:else}
              <div class="field">
                <label class="field-label" for="provider-project-select">项目（必填）</label>
                <select
                  id="provider-project-select"
                  class="select"
                  value={relay.providerSessionProjectId}
                  onchange={(e) => { relay.providerSessionProjectId = (e.currentTarget as HTMLSelectElement).value; relay.providerSessionRestoreError = ""; }}
                >
                  <option value="">-- 请选择项目 --</option>
                  {#each hostProjects() as project (project.id)}
                    <option value={project.id}>{project.name}（{project.root_path}）</option>
                  {/each}
                </select>
                {#if selected.project?.root_path}
                  <div class="field-hint">Host 解析目录：{selected.project.root_path}（可改选其他项目）</div>
                {/if}
                {#if !relay.providerSessionProjectId}
                  <div class="provider-required" role="status">请选择项目后才能恢复未绑定会话</div>
                {/if}
              </div>
              <button
                class="btn-primary provider-restore-btn"
                type="button"
                disabled={relay.providerSessionRestoreBusy || !relay.providerSessionResumeCheck.ok}
                title={relay.providerSessionResumeCheck.reason}
                onclick={() => relay.restoreProviderSession()}
              >
                {relay.providerSessionRestoreBusy ? "恢复中…" : "恢复并打开 Thread"}
              </button>
              {#if !relay.providerSessionResumeCheck.ok}
                <div class="field-hint" role="status">{relay.providerSessionResumeCheck.reason}</div>
              {/if}
            {/if}
            {#if relay.providerSessionRestoreError}
              <div class="error-banner" role="alert">{relay.providerSessionRestoreError}</div>
            {/if}
          </div>
        {/if}
      </section>
    {/if}

    <div class="field">
      <label class="field-label">CWD（可选）</label>
      <input class="input" bind:value={relay.startCwd} oninput={() => relay.clearStartProjectBinding()} placeholder={relay.lastSuggestedStartCwd || "/path/to/project"} />
      <div class="field-hint">
        会记住每台主机最近使用的目录。
        {#if relay.lastSuggestedStartCwd}
          <button class="link-btn" onclick={() => relay.applySuggestedStartCwd(true)}>回填 {relay.lastSuggestedStartCwd}</button>
        {:else}
          请填远程主机上的真实目录
        {/if}
      </div>
    </div>

    <div class="field">
      <label class="field-label">命令（可选）</label>
      <input class="input" bind:value={relay.startCmd} placeholder={`留空使用 ${relay.startTool} 默认入口`} />
    </div>

    <button
      class="btn-primary"
      onclick={() => relay.startRun()}
      disabled={relay.status !== "connected" || relay.currentStartHostToolsLoading || (relay.currentStartToolStatuses !== null && relay.currentStartToolOptions.length === 0)}
    >
      启动
    </button>

    {#if relay.startError}
      <div class="error-banner">{relay.startError}</div>
    {/if}
  </div>
</div>

<style>
  .page-section {
    max-width: 480px;
    margin: 0 auto;
    width: 100%;
  }

  .page-title {
    font-family: "Hanken Grotesk", sans-serif;
    font-size: 22px;
    font-weight: 700;
    color: var(--text);
    margin: 0 0 4px 0;
  }

  .page-desc {
    font-size: 14px;
    color: var(--muted);
    margin: 0 0 24px 0;
  }

  .project-hint {
    margin: 0 0 16px 0;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-dim);
    font-size: 12px;
    line-height: 1.4;
  }

  .launch-form {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field-label {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .field-hint {
    font-size: 12px;
    color: var(--muted);
    line-height: 1.4;
  }

  .input, .select {
    width: 100%;
    box-sizing: border-box;
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--bg-input);
    color: var(--text);
    font-size: 14px;
    font-family: inherit;
    outline: none;
  }

  .input:focus, .select:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 20%, transparent);
  }

  .select {
    appearance: none;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 24 24' fill='none' stroke='%2394a3b8' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpolyline points='6 9 12 15 18 9'%3E%3C/polyline%3E%3C/svg%3E");
    background-repeat: no-repeat;
    background-position: right 12px center;
    padding-right: 36px;
  }

  .link-btn {
    border: none;
    background: transparent;
    color: color-mix(in srgb, var(--accent-bright) 80%, var(--text));
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    padding: 0;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .btn-primary {
    width: 100%;
    padding: 12px;
    border: none;
    border-radius: 10px;
    background: var(--accent);
    color: white;
    font-size: 15px;
    font-weight: 600;
    cursor: pointer;
    transition: opacity var(--t-fast, 120ms) ease;
  }

  .btn-primary:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .btn-primary:not(:disabled):hover {
    opacity: 0.9;
  }

  .error-banner {
    padding: 10px 12px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 25%, transparent);
    color: var(--danger);
    font-size: 13px;
    line-height: 1.4;
  }

  .provider-import {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    min-width: 0;
  }
  .provider-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .provider-search .input { padding: 8px 10px; font-size: 13px; }
  .provider-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 300px;
    overflow-y: auto;
  }
  .provider-loading { min-height: 168px; }
  .ps-skeleton { height: 48px; border-radius: 8px; background: var(--surface-2); animation: ps-pulse 1.2s ease-in-out infinite; }
  @keyframes ps-pulse { 0%, 100% { opacity: 0.55; } 50% { opacity: 1; } }
  @media (prefers-reduced-motion: reduce) { .ps-skeleton { animation: none; } }
  .ps-row {
    display: flex;
    align-items: center;
    gap: 6px;
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 6px;
    background: var(--bg);
    min-width: 0;
  }
  .ps-row.unbound { border-color: color-mix(in srgb, var(--accent) 55%, var(--border)); background: color-mix(in srgb, var(--accent) 7%, var(--bg)); }
  .ps-row.bound { border-color: color-mix(in srgb, var(--text-dim) 45%, var(--border)); }
  .ps-row.selected { box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 45%, transparent); }
  .ps-row.unavailable { border-style: dashed; }
  .ps-main {
    flex: 1 1 auto;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font: inherit;
  }
  .ps-main:disabled { cursor: not-allowed; }
  .ps-title-line { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; min-width: 0; }
  .ps-title { font-size: 13px; font-weight: 600; overflow-wrap: anywhere; }
  .ps-badge { font-size: 11px; padding: 2px 6px; border-radius: 999px; border: 1px solid var(--border); color: var(--text-dim); }
  .ps-badge[data-kind="unbound"] { color: color-mix(in srgb, var(--accent-bright) 80%, var(--text)); border-color: color-mix(in srgb, var(--accent) 45%, var(--border)); }
  .ps-badge[data-kind="bound"] { color: var(--text-dim); }
  .ps-reason { font-size: 11px; color: color-mix(in srgb, var(--warning) 62%, var(--text)); }
  .ps-meta { display: flex; flex-wrap: wrap; gap: 6px; font-size: 12px; color: var(--text-dim); min-width: 0; }
  .ps-meta code { font-size: 12px; color: var(--text-dim); }
  .ps-cwd { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 180px; }
  .ps-action { flex: 0 0 auto; min-height: 36px; padding: 6px 10px; font-size: 12px; }
  .provider-selected { display: flex; flex-direction: column; gap: 8px; padding-top: 8px; border-top: 1px solid var(--border); }
  .provider-selected-title { font-size: 13px; font-weight: 600; overflow-wrap: anywhere; }
  .provider-required { font-size: 12px; color: color-mix(in srgb, var(--warning) 62%, var(--text)); }
  .provider-empty, .provider-error { font-size: 12px; color: var(--text-dim); padding: 12px 4px; }
  .provider-error { color: var(--danger); }
  .provider-restore-btn { padding: 9px 12px; font-size: 14px; }
  @media (max-width: 640px) {
    .ps-action { min-height: 44px; }
    .ps-cwd { max-width: 100%; }
  }


  /* Paper & Ink refinements (WEB-087) */
  .page-section {
    max-width: 560px;
    padding: 8px 0 32px;
  }

  .page-title {
    font-family: var(--font-sans);
    font-size: 24px;
    font-weight: 640;
    letter-spacing: -0.035em;
    margin: 0 0 5px;
  }

  .page-desc {
    font-size: 13px;
    color: var(--text-dim);
    margin: 0 0 24px;
  }

  .project-hint {
    padding: 8px 10px;
    border-radius: 7px;
    border: 0;
    border-left: 2px solid var(--accent-bright);
    background: color-mix(in srgb, var(--accent) 7%, transparent);
    color: var(--text-dim);
    font-size: 12px;
  }

  .launch-form {
    gap: 18px;
  }

  .field-label {
    font-size: 12px;
    font-weight: 540;
    color: var(--text-dim);
  }

  .input, .select {
    padding: 9px 11px;
    border-radius: 8px;
    font-size: 13.5px;
  }

  .select {
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 24 24' fill='none' stroke='%2359605a' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpolyline points='6 9 12 15 18 9'%3E%3C/polyline%3E%3C/svg%3E");
  }

  .btn-primary {
    min-height: 42px;
    border-radius: 8px;
    background: var(--accent);
    font-size: 14px;
    font-weight: 600;
  }

  .btn-primary:not(:disabled):hover {
    background: color-mix(in srgb, var(--accent) 88%, #000);
    filter: none;
  }

  .provider-import {
    padding: 12px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--surface-2) 32%, var(--surface));
  }

  .ps-row {
    border-radius: 7px;
    background: var(--surface);
  }

  .ps-row.unbound {
    background: color-mix(in srgb, var(--accent) 5%, var(--surface));
  }

  .ps-badge {
    border-radius: 4px;
    padding: 1px 5px;
    font-size: 10.5px;
  }

  .ps-meta, .ps-meta code {
    font-family: var(--font-mono);
    font-size: 11px;
  }

  .error-banner {
    border-radius: 8px;
    border: 0;
    border-left: 2px solid var(--danger);
    background: color-mix(in srgb, var(--danger) 8%, transparent);
  }

</style>
