import {
  type Health, type LoginResponse, type RunRow, type ProjectRow,
  type ChatMessage, type ChatMessageApi, type HostInfo,
  type HostToolStatus, type WsEnvelope, type TodoItem,
  type SearchMatch, type OutputMatch,
} from "./types";
import {
  fetchWithTimeout, isRecord, dataString, dataBool, dataAny,
  toWsBase, isProbablyInsecureUrl, parseHostToolStatuses,
  appendTerminalChunk,
  truncateTail, truncateHead, inferDefaultApiBaseUrl,
  uid, compareTsDesc,
  buildProjectGroups,
  connectionIssueFor, connectionIssueLabel, type ConnectionIssue,
} from "./utils";
import { reduceToBlocksIncremental, type ReduceCache } from "../blocks/reduce";
import type { UiBlock } from "../blocks/types";

const START_CWD_STORAGE_KEY = "relay.startCwdByHost.v1";
const PROJECT_COLLAPSED_STORAGE_KEY = "relay.projectCollapsed.v1";
const DEFAULT_SESSION_LIMIT = 200;
const MESSAGE_PAGE_SIZE = 200;
const MAX_LOADED_MESSAGES_PER_RUN = 5000;

class RelayStore {
  defaultApiBaseUrl = $state(inferDefaultApiBaseUrl());
  apiBaseUrl = $state(inferDefaultApiBaseUrl());
  useCustomServer = $state(false);
  customBaseUrl = $state("");
  username = $state("admin");
  password = $state("");
  token = $state("");
  keepSignedIn = $state(true);
  rememberPassword = $state(false);
  status = $state("disconnected");
  loginBusy = $state(false);
  view = $state("sessions");
  health = $state<Health | null>(null);
  events = $state<WsEnvelope[]>([]);
  runs = $state<RunRow[]>([]);
  hosts = $state<HostInfo[]>([]);
  selectedRunId = $state("");
  messagesByRun = $state.raw<Record<string, ChatMessage[]>>({});
  hasOlderMessagesByRun = $state<Record<string, boolean>>({});
  loadingEarlierByRun = $state<Record<string, boolean>>({});
  awaitingByRun = $state<Record<string, any | undefined>>({});
  outputByRun = $state<Record<string, string>>({});
  runReadyByRun = $state<Record<string, boolean>>({});
  lastError = $state("");
  connectionIssue = $state<ConnectionIssue | null>(null);
  toastText = $state("");
  sessionDetailTab = $state<"messages" | "output">("messages");
  outputAutoScroll = $state(true);
  outputIsAtBottom = $state(true);
  outputBufferLines = $state(400);
  outputSearchText = $state("");
  outputSearchActive = $state("");
  outputSearchCursor = $state(0);
  outputSearchMatches = $state<OutputMatch[]>([]);
  outputHtml = $state("");
  isMobile = $state(false);
  sessionSearch = $state("");
  hostGroupCollapsed = $state<Record<string, boolean>>({});
  projects = $state<ProjectRow[]>([]);
  projectsLoading = $state(false);
  projectsError = $state("");
  selectedProjectId = $state("");
  projectCollapsed = $state<Record<string, boolean>>({});
  projectBusyById = $state<Record<string, boolean | undefined>>({});
  projectErrorById = $state<Record<string, string | undefined>>({});
  startProjectId = $state("");
  sidebarSide = $state<"left" | "right">("left");
  approvalModalOpen = $state(false);
  approvalModalShowArgs = $state(false);
  approvalForSession = $state(false);
  approvalAnswersJson = $state("");
  inputModalOpen = $state(false);
  inputModalText = $state("");
  stopConfirmOpen = $state(false);
  // WEB-076 invariant: all HTTP 410 handling lives in postRunInput() only.
  deadSessionByRun = $state<Record<string, { reason: "unknown_run" | "stale_run"; hostId: string }>>({});
  staleConfirmOpen = $state(false);
  deadRecreating = $state(false);
  pendingStaleText = $state("");
  chatInputText = $state("");
  startHostId = $state("host-dev");
  startTool = $state("opencode");
  startCwd = $state("");
  startCmd = $state("");
  startError = $state("");
  startCwdByHost = $state<Record<string, string>>({});
  startOpencodeModel = $state("");
  startOpencodeSessionId = $state("");
  startHostToolsById = $state<Record<string, HostToolStatus[] | undefined>>({});
  startHostToolsLoadingById = $state<Record<string, boolean | undefined>>({});
  filePath = $state("README.md");
  hostModelsSwitchingById = $state<Record<string, boolean | undefined>>({});
  hostModelSwitchErrorByHost = $state<Record<string, string | undefined>>({});
  fileContent = $state("");
  fileError = $state("");
  searchQuery = $state("TODO");
  searchMatches = $state<SearchMatch[]>([]);
  searchTruncated = $state(false);
  searchError = $state("");
  gitDiffPath = $state("");
  gitStatus = $state("");
  gitDiff = $state("");
  gitError = $state("");
  hostDiagHostId = $state("host-dev");
  hostInfo = $state("");
  hostDoctor = $state("");
  hostCapabilities = $state("");
  hostLogs = $state("");
  hostLogsLines = $state("200");
  hostLogsMaxBytes = $state("200000");
  hostDiagError = $state("");
  serverLogsPath = $state("");
  serverLogs = $state("");
  serverLogsLines = $state("200");
  serverLogsMaxBytes = $state("200000");
  serverLogsTruncated = $state(false);
  serverLogsError = $state("");
  todos = $state<TodoItem[]>([]);
  todoText = $state("");
  todoSuggestions = $state<string[]>([]);
  inlineAwaitingText = $state("");
  outputSearchInputEl: HTMLInputElement | null = $state(null);
  #recentSessions: RunRow[] = [];
  #projectsRefreshInFlight = false;
  #blockCaches = new Map<string, ReduceCache>();

  uiBlocks: UiBlock[] = $derived.by(() => {
    const runId = this.selectedRunId ?? "";
    const msgs = this.messagesByRun[runId] ?? [];
    const runTool = this.runToolFor(runId);
    // opencode 系 TUI 会话的对话正文只存在于 run.output，且详情页没有终端 tab：
    // 隐藏 run.output = 事件视图直接变空（PROB-001）。codex 等走缺省过滤（见 reduce）。
    const opts = { runTool, pinnedRequestId: null, includeOutputInEvents: runTool === "opencode" };
    const prev = this.#blockCaches.get(runId) ?? null;
    const next = reduceToBlocksIncremental(prev, msgs, opts);
    if (next !== prev) this.#blockCaches.set(runId, next);
    return next.blocks;
  });
  selectedRun = $derived(this.runs.find((r) => r.id === this.selectedRunId) ?? null);
  selectedRunReady = $derived(this.selectedRunId ? (this.runReadyByRun[this.selectedRunId] ?? true) : true);
  selectedOutput = $derived(this.selectedRunId ? this.outputByRun[this.selectedRunId] ?? "" : "");
  selectedAwaiting = $derived(this.selectedRunId ? this.awaitingByRun[this.selectedRunId] ?? null : null);
  selectedMessages = $derived(this.selectedRunId ? this.messagesByRun[this.selectedRunId] ?? [] : []);
  selectedHasOlderMessages = $derived(this.selectedRunId ? Boolean(this.hasOlderMessagesByRun[this.selectedRunId]) : false);
  selectedLoadingEarlierMessages = $derived(this.selectedRunId ? Boolean(this.loadingEarlierByRun[this.selectedRunId]) : false);
  hostsById = $derived(Object.fromEntries(this.hosts.map((h) => [h.id, h] as const)) as Record<string, HostInfo>);
  projectsById = $derived(Object.fromEntries(this.projects.map((p) => [p.id, p] as const)) as Record<string, ProjectRow>);
  selectedProject = $derived(this.selectedProjectId ? this.projects.find((p) => p.id === this.selectedProjectId) ?? null : null);
  startProject = $derived(this.startProjectId ? this.projects.find((p) => p.id === this.startProjectId) ?? null : null);
  currentStartToolOptions = $derived(this.dynamicStartToolOptions());
  currentStartToolStatuses = $derived(this.startHostToolsById[this.startHostId] ?? null);
  currentStartHostToolsLoading = $derived(Boolean(this.startHostToolsLoadingById[this.startHostId]));
  currentStartOpencodeModels = $derived(this.currentOpencodeToolStatus()?.models?.slice() ?? []);
  currentStartOpencodeDefaultModel = $derived(this.currentOpencodeToolStatus()?.default_model?.trim() ?? "");
  currentStartOpencodeModelsError = $derived(this.currentOpencodeToolStatus()?.models_error?.trim() ?? "");
  currentStartOpencodeModelsNote = $derived(this.currentOpencodeToolStatus()?.models_note?.trim() ?? "");
  selectedRunOpencodeStatus = $derived.by(() => {
    const hostId = this.selectedRun?.host_id ?? "";
    const statuses = hostId ? this.startHostToolsById[hostId] : null;
    return statuses?.find((item) => item.tool === "opencode") ?? null;
  });
  selectedHostOpencodeModels = $derived(this.selectedRunOpencodeStatus?.models?.slice() ?? []);
  selectedHostOpencodeDefaultModel = $derived(this.selectedRunOpencodeStatus?.default_model?.trim() ?? "");
  selectedHostOpencodeModelsError = $derived(this.selectedRunOpencodeStatus?.models_error?.trim() ?? "");
  selectedHostModelSwitchBusy = $derived(Boolean(this.hostModelsSwitchingById[this.selectedRun?.host_id ?? ""]));
  selectedHostModelSwitchError = $derived(this.hostModelSwitchErrorByHost[this.selectedRun?.host_id ?? ""] ?? "");
  isProbablyInsecureUrl = $derived(isProbablyInsecureUrl(this.apiBaseUrl));
  selectedDeadInfo = $derived(this.selectedRunId ? (this.deadSessionByRun[this.selectedRunId] ?? null) : null);
  isSelectedRunDead = $derived(this.selectedDeadInfo !== null);
  isSelectedRunStale = $derived.by(() => {
    if (this.selectedDeadInfo) return true;
    const r = this.runs.find((x) => x.id === this.selectedRunId);
    return r?.status === "stale";
  });

  filteredRuns = $derived.by(() => {
    const q = this.sessionSearch.trim().toLowerCase();
    const projectFilter = this.selectedProjectId.trim();
    const rows = projectFilter ? this.runs.filter((r) => (r.project_id ?? "") === projectFilter) : this.runs;
    if (!q) return rows;
    return rows.filter((r) => {
      const title = this.sessionTitle(r);
      const summary = this.cwdShort(r);
      const host = this.hostsById[r.host_id] ?? null;
      const hostText = `${r.host_id} ${this.hostDisplayName(host, r.host_id)}`;
      const project = r.project_id ? this.projectsById[r.project_id] ?? null : null;
      const projectText = project ? `${project.name} ${project.root_path} ${project.git_remote ?? ""}` : "";
      return `${title} ${summary} ${hostText} ${projectText}`.toLowerCase().includes(q);
    });
  });
  projectGroups = $derived.by(() => buildProjectGroups(
    this.filteredRuns,
    this.projectsById,
    this.hostsById,
    (host, hostId) => this.hostDisplayName(host, hostId),
  ));
  runGroups = $derived.by(() => {
    const map = new Map<string, RunRow[]>();
    for (const r of this.filteredRuns) {
      const arr = map.get(r.host_id) ?? [];
      arr.push(r);
      map.set(r.host_id, arr);
    }
    const groups = Array.from(map.entries()).map(([hostId, items]) => {
      const h = this.hostsById[hostId] ?? null;
      items.sort((a, b) => compareTsDesc(a.last_active_at ?? a.started_at, b.last_active_at ?? b.started_at));
      return { host_id: hostId, host: h, display_name: this.hostDisplayName(h, hostId), online: Boolean(h?.online), last_seen_at: h?.last_seen_at ?? null, sessions: items };
    });
    groups.sort((a, b) => {
      if (a.online !== b.online) return a.online ? -1 : 1;
      return a.display_name.localeCompare(b.display_name);
    });
    return groups;
  });

  #ws: WebSocket | null = null;
  #wsQueue: WsEnvelope[] = [];
  #wsQueuePos = 0;
  #wsFlushScheduled = false;
  #wsSubscribedRunId = "";
  #pendingRpc = new Map<string, (msg: WsEnvelope) => void>();
  #toastTimer: ReturnType<typeof setTimeout> | null = null;
  #todoSuggestionsTimer: ReturnType<typeof setTimeout> | null = null;
  #lastSeenApprovalRequest: Record<string, string> = {};
  #lastSeenPromptRequest: Record<string, string> = {};
  #approvalDraftKey = "";
  #awaitingDraftKey = "";
  #runsIndex: Map<string, number> | null = null;
  #lastSeenAwaitingKey = "";
  #stdinBuf = "";
  #stdinBufRunId = "";
  #stdinBufTimer: ReturnType<typeof setTimeout> | null = null;
  #mobileTabResetRunId = "";
  #lastStartToolsForceRefreshKey = "";
  #lastSuggestedStartCwd = "";
  // Phase D2 (paseo-absorb-v1): highest seen host seq per run, for reconnect gap-fill.
  // Tracked by ID (seq), never by content matching.
  #maxSeqByRun: Record<string, number> = {};
  #backfillInFlightByRun: Record<string, boolean> = {};

  constructor() {
    try {
      const savedBaseUrl = localStorage.getItem("relay.baseUrl") ?? "";
      const savedUseCustom = localStorage.getItem("relay.useCustomServer") === "1";
      this.customBaseUrl = savedBaseUrl;
      this.useCustomServer = savedUseCustom || Boolean(savedBaseUrl);

      const parsed = this.#loadPersistedAuth();
      if (parsed) {
        if (typeof parsed.keepSignedIn === "boolean") this.keepSignedIn = parsed.keepSignedIn;
        if (typeof parsed.rememberPassword === "boolean") this.rememberPassword = parsed.rememberPassword;
        if (typeof parsed.username === "string" && parsed.username.trim()) this.username = parsed.username;
        if (typeof parsed.token === "string" && parsed.token.trim() && this.keepSignedIn) this.token = parsed.token;
        if (typeof parsed.password === "string" && this.rememberPassword) this.password = parsed.password;
      }

      const hgc = localStorage.getItem("relay.hostGroupCollapsed.v1");
      if (hgc) { try { this.hostGroupCollapsed = JSON.parse(hgc) as Record<string, boolean>; } catch {} }
      const pc = localStorage.getItem(PROJECT_COLLAPSED_STORAGE_KEY);
      if (pc) { try { this.projectCollapsed = JSON.parse(pc) as Record<string, boolean>; } catch {} }

      const ss = localStorage.getItem("relay.sidebarSide");
      if (ss === "right") this.sidebarSide = "right";

      const cwdRaw = localStorage.getItem(START_CWD_STORAGE_KEY);
      if (cwdRaw) { try { this.startCwdByHost = JSON.parse(cwdRaw) as Record<string, string>; } catch {} }
    } catch (e) {
      console.warn("RelayStore constructor (non-fatal):", e);
    }
  }

  #loadPersistedAuth(): Record<string, unknown> | null {
    try {
      const raw = localStorage.getItem("relay.auth.v1");
      if (!raw) return null;
      const parsed = JSON.parse(raw) as unknown;
      if (parsed && typeof parsed === "object") return parsed as Record<string, unknown>;
    } catch {}
    return null;
  }

  setCustomBaseUrl(url: string) { this.customBaseUrl = url; this.useCustomServer = true; }
  clearCustomBaseUrl() { this.customBaseUrl = ""; this.useCustomServer = false; }
  setCredentials(user: string, pass: string) { this.username = user; this.password = pass; }
  navigate(v: string) { this.view = v; }

  toggleSidebarSide() {
    this.sidebarSide = this.sidebarSide === "left" ? "right" : "left";
    try { localStorage.setItem("relay.sidebarSide", this.sidebarSide); } catch {}
  }

  persistServerPrefs() {
    try {
      localStorage.setItem("relay.useCustomServer", this.useCustomServer ? "1" : "0");
      if (this.customBaseUrl.trim()) localStorage.setItem("relay.baseUrl", this.customBaseUrl.trim());
      else localStorage.removeItem("relay.baseUrl");
    } catch {}
  }

  persistAuthPrefs() {
    try {
      localStorage.setItem("relay.auth.v1", JSON.stringify({
        username: this.username.trim(), keepSignedIn: this.keepSignedIn,
        rememberPassword: this.rememberPassword,
        ...(this.keepSignedIn && this.token ? { token: this.token } : {}),
        ...(this.rememberPassword && this.password ? { password: this.password } : {}),
      }));
    } catch {}
  }

  setToast(text: string) {
    this.toastText = text;
    if (this.#toastTimer) clearTimeout(this.#toastTimer);
    this.#toastTimer = setTimeout(() => { this.toastText = ""; this.#toastTimer = null; }, 1500);
  }

  #resetWsState() {
    this.events = []; this.outputByRun = {}; this.runReadyByRun = {};
    this.#wsSubscribedRunId = ""; this.awaitingByRun = {}; this.hosts = [];
    this.connectionIssue = null;
    if (this.#ws) { try { this.#ws.close(); } catch {} this.#ws = null; }
  }

  #openAppWebSocket(nextToken: string) {
    this.status = "connecting";
    const nextWs = new WebSocket(`${toWsBase(this.apiBaseUrl)}/ws/app?token=${encodeURIComponent(nextToken)}`);
    this.#ws = nextWs;
    nextWs.onopen = () => {
      if (this.#ws === nextWs) {
        this.status = "connected";
        this.connectionIssue = null;
        if (this.#wsSubscribedRunId || this.selectedRunId) {
          const runId = this.#wsSubscribedRunId || this.selectedRunId;
          this.#subscribeToRun(runId);
          void this.backfillAfterReconnect(runId);
        }
      }
    };
    nextWs.onclose = (ev) => {
      if (this.#ws !== nextWs) return;
      this.status = "disconnected";
      const issue = connectionIssueFor(ev.code, ev.reason);
      this.connectionIssue = issue;
      if (issue) this.setToast(connectionIssueLabel(issue));
    };
    nextWs.onerror = () => { if (this.#ws === nextWs) this.status = "error"; };
    nextWs.onmessage = (ev) => {
      try {
        if (this.#ws !== nextWs) return;
        const msg = JSON.parse(ev.data) as WsEnvelope;
        if (msg.type === "run.output") { if (!this.selectedRunId || msg.run_id !== this.selectedRunId) return; }
        const last = this.#wsQueue.length > 0 ? this.#wsQueue[this.#wsQueue.length - 1] : null;
        if (msg.type === "run.output" && last && last.type === "run.output" && last.run_id === msg.run_id && isRecord(last.data) && typeof last.data["text"] === "string") {
          last.data["text"] = `${String(last.data["text"])}${dataString(msg, "text") ?? ""}`;
          this.#scheduleWsFlush(); return;
        }
        this.#wsQueue.push(msg);
        this.#scheduleWsFlush();
      } catch {}
    };
  }

  #ensureRunsIndex() {
    if (this.#runsIndex) return this.#runsIndex;
    this.#runsIndex = new Map();
    for (let i = 0; i < this.runs.length; i++) { const r = this.runs[i]; if (r?.id) this.#runsIndex.set(r.id, i); }
    return this.#runsIndex;
  }

  #scheduleWsFlush() {
    if (this.#wsFlushScheduled) return;
    this.#wsFlushScheduled = true;
    requestAnimationFrame(() => this.#flushWsQueue());
  }

  #flushWsQueue() {
    this.#wsFlushScheduled = false;
    if (this.#wsQueue.length === 0) { this.#wsQueuePos = 0; return; }
    if (this.#wsQueuePos > 1000) { this.#wsQueue = this.#wsQueue.slice(this.#wsQueuePos); this.#wsQueuePos = 0; }
    const started = performance.now();
    const selectedId = this.selectedRunId;
    let nextRuns = this.runs; this.#runsIndex = null;
    let runsChanged = false;
    let nextAwaiting = this.awaitingByRun; let awaitingChanged = false;
    let nextOutputByRun = this.outputByRun; let outputChanged = false;
    let nextRunReadyByRun = this.runReadyByRun; let readyChanged = false;
    const newMessages: ChatMessage[] = [];

    while (this.#wsQueuePos < this.#wsQueue.length) {
      const msg = this.#wsQueue[this.#wsQueuePos]!; this.#wsQueuePos++;
      if (msg.type === "rpc.response") {
        const reqId = dataString(msg, "request_id");
        if (reqId) { const cb = this.#pendingRpc.get(reqId); if (cb) { this.#pendingRpc.delete(reqId); cb(msg); } }
      }
      if (msg.run_id && msg.type === "run.ready") {
        if (!readyChanged) { nextRunReadyByRun = { ...nextRunReadyByRun }; readyChanged = true; }
        nextRunReadyByRun[msg.run_id] = true;
      }
      if (msg.run_id && msg.type === "run.output") {
        const runId = msg.run_id;
        const raw = dataString(msg, "text") ?? "";
        if (raw && runId === selectedId) {
          if (!outputChanged) { nextOutputByRun = { ...nextOutputByRun }; outputChanged = true; }
          const cur = nextOutputByRun[selectedId] ?? "";
          nextOutputByRun[selectedId] = truncateTail(appendTerminalChunk(cur, raw), 200_000);
        }
      }
      if (msg.run_id) {
        const last_active_at = msg.ts;
        const opencodeSessionId = dataString(msg, "opencode_session_id");
        if (msg.type === "run.host_offline") {
          const hostId = msg.host_id ?? dataString(msg, "host_id") ?? "";
          if (hostId) this.hosts = this.hosts.map((h) => (h.id === hostId ? { ...h, online: false } : h));
          if (!runsChanged) { nextRuns = [...nextRuns]; runsChanged = true; }
          this.#runsUpdateInPlace(nextRuns, msg.run_id, (cur) => ({ ...cur, host_offline: true }));
        } else if (msg.type === "run.started") {
          const startedProjectId = dataString(msg, "project_id")?.trim() ?? "";
          const rawStartedProject = isRecord(msg.data) ? msg.data["project"] : undefined;
          let startedProject: ProjectRow | null = null;
          if (isRecord(rawStartedProject)) {
            startedProject = this.#projectRowFromRaw(rawStartedProject, msg.host_id ?? "unknown", startedProjectId);
            if (startedProject) this.#replaceProjectRow(startedProject);
          } else if (startedProjectId) {
            startedProject = this.projects.find((p) => p.id === startedProjectId) ?? null;
          }
          const runProjectId = startedProjectId || startedProject?.id || null;
          if (runProjectId && !this.projects.some((p) => p.id === runProjectId)) void this.refreshProjects();
          if (!runsChanged) { nextRuns = [...nextRuns]; runsChanged = true; }
          nextRuns.unshift({
            id: msg.run_id, host_id: msg.host_id ?? "unknown", project_id: runProjectId, tool: dataString(msg, "tool") ?? "unknown",
            opencode_session_id: opencodeSessionId, cwd: dataString(msg, "cwd") ?? ".", status: "running",
            started_at: msg.ts, last_active_at: msg.ts,
          });
          if (!readyChanged) { nextRunReadyByRun = { ...nextRunReadyByRun }; readyChanged = true; }
          nextRunReadyByRun[msg.run_id] = false;
        } else if (msg.type === "run.exited") {
          if (!readyChanged) { nextRunReadyByRun = { ...nextRunReadyByRun }; readyChanged = true; }
          nextRunReadyByRun[msg.run_id] = false;
          const exit_code = isRecord(msg.data) && typeof msg.data["exit_code"] === "number" ? msg.data["exit_code"] : undefined;
          this.#runsUpdateInPlace(nextRuns, msg.run_id, (cur) => ({ ...cur, last_active_at, status: "exited", ended_at: msg.ts, exit_code: typeof exit_code === "number" ? exit_code : cur.exit_code }));
        } else if (msg.type === "run.awaiting_input" || msg.type === "run.permission_requested") {
          if (!awaitingChanged) { nextAwaiting = { ...nextAwaiting }; awaitingChanged = true; }
          nextAwaiting[msg.run_id] = {
            reason: dataString(msg, "reason"), prompt: dataString(msg, "prompt"),
            request_id: dataString(msg, "request_id"), op_tool: dataString(msg, "op_tool"),
            op_args: dataAny(msg, "op_args"), op_args_summary: dataString(msg, "op_args_summary"),
            approve_text: dataString(msg, "approve_text"), deny_text: dataString(msg, "deny_text"),
            questions: dataAny(msg, "questions"),
            actions: Array.isArray(isRecord(msg.data) ? (msg.data as Record<string, unknown>)["actions"] : undefined)
              ? ((msg.data as Record<string, unknown>)["actions"] as Array<{ id: string; label: string; behavior?: string }>)
              : undefined,
            suggestions: Array.isArray(isRecord(msg.data) ? (msg.data as Record<string, unknown>)["suggestions"] : undefined)
              ? ((msg.data as Record<string, unknown>)["suggestions"] as Array<{ id?: string; label: string; text?: string }>)
              : undefined,
          };
        } else if (msg.type === "run.input") {
          this.#runsUpdateInPlace(nextRuns, msg.run_id, (cur) => ({ ...cur, last_active_at, status: "running" }));
          if (!awaitingChanged) { nextAwaiting = { ...nextAwaiting }; awaitingChanged = true; }
          nextAwaiting[msg.run_id] = undefined;
        }
        if (opencodeSessionId) this.#runsUpdateInPlace(nextRuns, msg.run_id, (cur) => ({ ...cur, opencode_session_id: opencodeSessionId }));
      }
      if (this.selectedRunId && msg.run_id === this.selectedRunId && this.view === "sessions") {
        const m = this.#envToMessage(msg);
        if (m) newMessages.push(m);
      }
      if (performance.now() - started > 10) break;
    }
    if (outputChanged) this.outputByRun = nextOutputByRun;
    if (awaitingChanged) this.awaitingByRun = nextAwaiting;
    if (runsChanged) this.runs = nextRuns;
    if (readyChanged) this.runReadyByRun = nextRunReadyByRun;
    if (newMessages.length > 0 && selectedId) {
      const existing = this.messagesByRun[selectedId] ?? [];
      const seenSeq = new Set<number>();
      for (const m of existing) { if (typeof m.seq === "number") seenSeq.add(m.seq); }
      const fresh = newMessages.filter((m) => typeof m.seq !== "number" || !seenSeq.has(m.seq));
      if (fresh.length > 0) {
        for (const m of fresh) { if (typeof m.seq === "number") seenSeq.add(m.seq); }
        this.messagesByRun = { ...this.messagesByRun, [selectedId]: truncateHead([...existing, ...fresh], MAX_LOADED_MESSAGES_PER_RUN) };
      }
    }
    if (this.#wsQueuePos >= this.#wsQueue.length) { this.#wsQueue = []; this.#wsQueuePos = 0; return; }
    this.#scheduleWsFlush();
  }

  #runsUpdateInPlace(nextRuns: any, runId: string, updater: any) {
    const idx = this.#ensureRunsIndex().get(runId);
    if (idx !== undefined) nextRuns[idx] = updater(nextRuns[idx]!);
  }

  #envToMessage(env: any): ChatMessage | null {
    if (!env.run_id) return null;
    const seq = typeof env.seq === "number" && Number.isFinite(env.seq) ? (env.seq as number) : null;
    if (seq !== null) {
      const cur = this.#maxSeqByRun[env.run_id] ?? -1;
      if (seq > cur) this.#maxSeqByRun[env.run_id] = seq;
    }
    if (env.type === "run.output") {
      return { key: `${env.ts}:run.output:${env.seq ?? uid()}`, ts: env.ts, role: "assistant", kind: env.type, actor: dataString(env, "actor"), seq, text: appendTerminalChunk("", dataString(env, "text") ?? ""), data: env.data };
    }
    if (env.type === "run.input") {
      return { key: `${env.ts}:run.input:${dataString(env, "input_id") ?? uid()}`, ts: env.ts, role: "user", kind: env.type, actor: dataString(env, "actor"), seq, text: dataString(env, "text_redacted") ?? "", data: env.data };
    }
    if (env.type === "run.permission_requested") {
      return { key: `${env.ts}:run.permission_requested:${dataString(env, "request_id") ?? uid()}`, ts: env.ts, role: "system", kind: env.type, request_id: dataString(env, "request_id"), seq, text: dataString(env, "prompt") ?? "", data: env.data };
    }
    if (env.type === "run.started" || env.type === "run.exited") {
      return { key: `${env.ts}:${env.type}:${env.seq ?? uid()}`, ts: env.ts, role: "system", kind: env.type, seq, text: env.type === "run.started" ? "run started" : "run exited", data: env.data };
    }
    return null;
  }

  #sendWs(env: any) {
    if (this.#ws && this.#ws.readyState === WebSocket.OPEN) this.#ws.send(JSON.stringify(env));
  }

  #subscribeToRun(runId: string) {
    this.#wsSubscribedRunId = runId;
    if (!runId) return;
    this.#sendWs({ type: "run.subscribe", ts: new Date().toISOString(), run_id: runId, data: { replace: true, include_output: true } });
  }

  subscribeToRun(runId: string) { this.#subscribeToRun(runId); }

  async #rpcCall(rpcType: string, data: any, opts?: { hostLevel?: boolean }): Promise<any> {
    if (!this.#ws || this.#ws.readyState !== WebSocket.OPEN) throw new Error("ws not connected");
    const requestId = uid();
    const msg: any = { type: rpcType, ts: new Date().toISOString(), data: { ...data, request_id: requestId } };
    if (!opts?.hostLevel && this.selectedRunId) msg.run_id = this.selectedRunId;
    const p = new Promise<any>((resolve) => { this.#pendingRpc.set(requestId, resolve); });
    this.#sendWs(msg);
    return await p;
  }

  async connect() {
    this.lastError = ""; this.loginBusy = true;
    try {
      this.#resetWsState(); this.status = "checking";
      this.apiBaseUrl = (this.useCustomServer && this.customBaseUrl.trim()) ? this.customBaseUrl.trim() : this.defaultApiBaseUrl;
      const h = await fetchWithTimeout(`${this.apiBaseUrl.replace(/\/$/, "")}/health`, {}, 10_000);
      if (!h.ok) { const b = await h.text().catch(() => ""); throw new Error(`health failed: ${h.status} ${b}`.trim()); }
      this.health = (await h.json()) as Health;
      const l = await fetchWithTimeout(`${this.apiBaseUrl.replace(/\/$/, "")}/auth/login`, {
        method: "POST", headers: { "content-type": "application/json" },
        body: JSON.stringify({ username: this.username, password: this.password }),
      }, 15_000);
      if (!l.ok) {
        const b = await l.text().catch(() => "");
        const hint = b.includes("bad password hash") || l.status === 500 ? "（服务端 ADMIN_PASSWORD_HASH 配置无效）" : "";
        throw new Error(`login failed: ${l.status} ${b} ${hint}`.trim());
      }
      const login = (await l.json()) as LoginResponse;
      this.token = login.access_token; this.view = "sessions";
      this.persistServerPrefs(); this.persistAuthPrefs();
      this.#openAppWebSocket(this.token);
      void Promise.all([this.refreshHosts(), this.refreshRuns(), this.refreshProjects()]);
    } catch (e) {
      this.lastError = `${e instanceof Error ? e.message : String(e)}\nserver=${this.apiBaseUrl}`.trim();
      this.status = "error";
    } finally { this.loginBusy = false; }
  }

  async resumeFromStoredToken() {
    if (!this.token) return; this.lastError = "";
    const savedToken = this.token;
    try {
      this.#resetWsState();
      const h = await fetchWithTimeout(`${this.apiBaseUrl.replace(/\/$/, "")}/health`, {}, 10_000);
      if (!h.ok) { const b = await h.text().catch(() => ""); throw new Error(`health failed: ${h.status} ${b}`.trim()); }
      this.health = (await h.json()) as Health; this.view = "sessions";
      this.#openAppWebSocket(savedToken);
      void Promise.all([this.refreshHosts(), this.refreshRuns(), this.refreshProjects()]);
    } catch (e) {
      this.lastError = `${e instanceof Error ? e.message : String(e)}\nserver=${this.apiBaseUrl}`.trim();
      this.status = "error";
    }
  }

  disconnect() {
    if (this.#ws) { this.#ws.close(); this.#ws = null; }
    this.token = ""; this.status = "disconnected"; this.connectionIssue = null; this.persistAuthPrefs();
  }

  async refreshHosts() {
    if (!this.token) return;
    try {
      const r = await fetchWithTimeout(`${this.apiBaseUrl.replace(/\/$/, "")}/hosts`, { headers: { Authorization: `Bearer ${this.token}` } }, 20_000);
      if (r.status === 401) { this.setToast("登录已过期"); this.disconnect(); return; }
      if (r.ok) {
        this.hosts = (await r.json()) as HostInfo[];
        const onlineIds = new Set(this.hosts.filter((h) => h.online).map((h) => h.id));
        if (this.runs.some((r) => r.host_offline && onlineIds.has(r.host_id))) {
          this.runs = this.runs.map((r) => (r.host_offline && onlineIds.has(r.host_id) ? { ...r, host_offline: false } : r));
          this.#runsIndex = null;
        }
        const online = this.hosts.filter((h) => h.online);
        if (online.length > 0 && !online.some((h) => h.id === this.startHostId)) this.startHostId = online[0].id;
      }
    } catch (e) { console.warn("refreshHosts failed", e); }
  }

  async refreshRuns() {
    if (!this.token) return;
    try {
      const r = await fetchWithTimeout(`${this.apiBaseUrl.replace(/\/$/, "")}/sessions/recent?limit=${DEFAULT_SESSION_LIMIT}`, { headers: { Authorization: `Bearer ${this.token}` } }, 20_000);
      if (r.status === 401) { this.setToast("登录已过期"); this.disconnect(); return; }
      if (r.ok) {
        this.runs = (await r.json()) as RunRow[];
        if (this.selectedRunId && !this.runs.some((x) => x.id === this.selectedRunId)) this.selectedRunId = "";
      }
    } catch (e) { console.warn("refreshRuns failed", e); }
  }

  async refreshProjects() {
    if (!this.token || this.#projectsRefreshInFlight) return;
    this.#projectsRefreshInFlight = true;
    this.projectsLoading = true;
    this.projectsError = "";
    try {
      const base = this.apiBaseUrl.replace(/\/$/, "");
      const r = await fetchWithTimeout(`${base}/projects?include_archived=true&limit=500`, { headers: { Authorization: `Bearer ${this.token}` } }, 20_000);
      if (r.status === 401) { this.setToast("登录已过期"); this.disconnect(); return; }
      if (!r.ok) throw new Error(`projects failed: ${r.status}`);
      const raw = (await r.json()) as unknown;
      if (!Array.isArray(raw)) throw new Error("bad projects response");
      const rows: ProjectRow[] = [];
      for (const item of raw) {
        const row = this.#projectRowFromRaw(item, "");
        if (row) rows.push(row);
      }
      this.projects = rows;
      if (this.selectedProjectId && !this.projects.some((p) => p.id === this.selectedProjectId)) this.selectedProjectId = "";
      if (this.startProjectId && !this.projects.some((p) => p.id === this.startProjectId)) this.startProjectId = "";
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      this.projectsError = message;
      console.warn("refreshProjects failed", e);
    } finally {
      this.#projectsRefreshInFlight = false;
      this.projectsLoading = false;
    }
  }

  #projectRowFromRaw(raw: unknown, fallbackHostId: string, fallbackId = ""): ProjectRow | null {
    if (!isRecord(raw)) return null;
    const rawId = typeof raw["id"] === "string" ? raw["id"].trim() : "";
    const id = rawId || fallbackId.trim();
    if (!id) return null;
    const existing = this.projects.find((p) => p.id === id) ?? null;
    const rawHostId = typeof raw["host_id"] === "string" ? raw["host_id"].trim() : "";
    const hostId = rawHostId || fallbackHostId.trim() || existing?.host_id || "";
    if (!hostId) return null;
    const text = (key: string, fallback = "") => (typeof raw[key] === "string" ? (raw[key] as string) : fallback);
    const nullableText = (key: string, fallback: string | null) => (raw[key] === null ? null : typeof raw[key] === "string" ? (raw[key] as string) : fallback);
    const countsRaw = isRecord(raw["counts"]) ? raw["counts"] : null;
    const countNumber = (key: string, fallback: number) => (countsRaw && typeof countsRaw[key] === "number" ? (countsRaw[key] as number) : fallback);
    const counts = countsRaw ? {
      total_runs: countNumber("total_runs", 0),
      active_runs: countNumber("active_runs", 0),
      awaiting_runs: countNumber("awaiting_runs", 0),
    } : existing?.counts;
    return {
      id,
      host_id: hostId,
      root_path: text("root_path", existing?.root_path ?? ""),
      name: text("name", existing?.name ?? id),
      kind: text("kind", existing?.kind ?? "folder"),
      git_remote: nullableText("git_remote", existing?.git_remote ?? null),
      default_branch: nullableText("default_branch", existing?.default_branch ?? null),
      created_at: text("created_at", existing?.created_at ?? ""),
      last_active_at: nullableText("last_active_at", existing?.last_active_at ?? null),
      archived_at: nullableText("archived_at", existing?.archived_at ?? null),
      ...(counts ? { counts } : {}),
    };
  }

  #replaceProjectRow(row: ProjectRow) {
    const exists = this.projects.some((p) => p.id === row.id);
    this.projects = exists
      ? this.projects.map((p) => (p.id === row.id ? { ...p, ...row, counts: row.counts ?? p.counts } : p))
      : [row, ...this.projects];
  }

  async ensureProject(hostId: string, path: string): Promise<ProjectRow> {
    const h = hostId.trim();
    const target = path.trim();
    if (!h) throw new Error("缺少 host_id");
    if (!target) throw new Error("缺少项目路径");
    const resp = await this.#rpcCall("rpc.projects.ensure", { host_id: h, path: target }, { hostLevel: true });
    const ok = dataBool(resp, "ok");
    if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
    const result = dataAny(resp, "result");
    if (!isRecord(result)) throw new Error("项目解析响应无效");
    const rawProject = result["project"];
    const projectId = typeof result["project_id"] === "string" ? result["project_id"].trim() : "";
    const row = isRecord(rawProject) ? this.#projectRowFromRaw(rawProject, h, projectId) : null;
    if (!row) throw new Error("项目解析响应缺少 project");
    this.#replaceProjectRow(row);
    return row;
  }

  async renameProject(projectId: string, name: string): Promise<{ ok: boolean; error?: string }> {
    const id = projectId.trim();
    const wanted = name.trim();
    if (!id) return { ok: false, error: "缺少项目" };
    if (!wanted) return { ok: false, error: "项目名称不能为空" };
    if (this.status !== "connected") return { ok: false, error: "连接已断开" };
    this.projectBusyById = { ...this.projectBusyById, [id]: true };
    this.projectErrorById = { ...this.projectErrorById, [id]: undefined };
    try {
      const resp = await this.#rpcCall("rpc.projects.rename", { project_id: id, name: wanted }, { hostLevel: true });
      const ok = dataBool(resp, "ok");
      if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
      const result = dataAny(resp, "result");
      const rawProject = isRecord(result) ? result["project"] : undefined;
      const row = isRecord(rawProject) ? this.#projectRowFromRaw(rawProject, "", id) : null;
      if (!row) throw new Error("项目响应无效");
      this.#replaceProjectRow(row);
      this.setToast(`项目已重命名：${row.name}`);
      return { ok: true };
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      this.projectErrorById = { ...this.projectErrorById, [id]: message };
      this.setToast(`项目重命名失败：${message}`);
      return { ok: false, error: message };
    } finally {
      this.projectBusyById = { ...this.projectBusyById, [id]: false };
    }
  }

  async archiveProject(projectId: string, archived = true): Promise<{ ok: boolean; error?: string }> {
    const id = projectId.trim();
    if (!id) return { ok: false, error: "缺少项目" };
    if (this.status !== "connected") return { ok: false, error: "连接已断开" };
    this.projectBusyById = { ...this.projectBusyById, [id]: true };
    this.projectErrorById = { ...this.projectErrorById, [id]: undefined };
    try {
      const resp = await this.#rpcCall("rpc.projects.archive", { project_id: id, archived }, { hostLevel: true });
      const ok = dataBool(resp, "ok");
      if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
      const result = dataAny(resp, "result");
      const rawProject = isRecord(result) ? result["project"] : undefined;
      const row = isRecord(rawProject) ? this.#projectRowFromRaw(rawProject, "", id) : null;
      if (!row) throw new Error("项目响应无效");
      this.#replaceProjectRow(row);
      this.setToast(archived ? `项目已归档：${row.name}` : `已取消归档：${row.name}`);
      return { ok: true };
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      this.projectErrorById = { ...this.projectErrorById, [id]: message };
      this.setToast(`${archived ? "项目归档失败" : "取消归档失败"}：${message}`);
      return { ok: false, error: message };
    } finally {
      this.projectBusyById = { ...this.projectBusyById, [id]: false };
    }
  }

  selectProjectFilter(projectId: string) {
    const id = projectId.trim();
    if (!id) return;
    this.selectedProjectId = this.selectedProjectId === id ? "" : id;
  }

  clearProjectFilter() { this.selectedProjectId = ""; }

  toggleProjectGroup(projectId: string) {
    const id = projectId.trim();
    if (!id) return;
    this.projectCollapsed = { ...this.projectCollapsed, [id]: !this.projectCollapsed[id] };
    try { localStorage.setItem(PROJECT_COLLAPSED_STORAGE_KEY, JSON.stringify(this.projectCollapsed)); } catch {}
  }

  prepareNewSessionInProject(projectId: string) {
    const project = this.projects.find((p) => p.id === projectId);
    if (!project) { this.setToast("项目不存在"); return; }
    if (project.archived_at) { this.setToast("项目已归档，无法新建会话"); return; }
    this.startHostId = project.host_id;
    this.startCwd = project.root_path;
    this.startProjectId = project.id;
    this.startOpencodeSessionId = "";
    this.startError = "";
    this.view = "start";
    void this.ensureStartHostTools(project.host_id);
  }

  clearStartProjectBinding() { this.startProjectId = ""; }

  #chatMessageFromApi(m: ChatMessageApi): ChatMessage {
    return {
      key: String(m.id),
      api_id: typeof m.id === "number" ? m.id : undefined,
      ts: m.ts,
      role: m.role === "assistant" || m.role === "user" ? m.role : "system",
      kind: m.kind,
      actor: m.actor,
      request_id: m.request_id,
      seq: typeof m.seq === "number" ? m.seq : null,
      text: m.kind === "run.output" ? appendTerminalChunk("", m.text) : m.text,
      data: m.data,
    };
  }

  async loadMessages(runId: string) {
    if (!this.token) return;
    try {
      const r = await fetchWithTimeout(`${this.apiBaseUrl.replace(/\/$/, "")}/sessions/${encodeURIComponent(runId)}/messages?limit=${MESSAGE_PAGE_SIZE}`, { headers: { Authorization: `Bearer ${this.token}` } }, 20_000);
      if (r.status === 401) { this.disconnect(); return; }
      if (!r.ok) return;
      const msgs = (await r.json()) as ChatMessageApi[];
      const mapped = msgs.map((m) => this.#chatMessageFromApi(m));
      for (const m of mapped) {
        if (typeof m.seq === "number") {
          const cur = this.#maxSeqByRun[runId] ?? -1;
          if (m.seq > cur) this.#maxSeqByRun[runId] = m.seq;
        }
      }
      this.messagesByRun = { ...this.messagesByRun, [runId]: mapped };
      this.hasOlderMessagesByRun = { ...this.hasOlderMessagesByRun, [runId]: msgs.length >= MESSAGE_PAGE_SIZE };
    } catch (e) { console.warn("loadMessages failed", e); }
  }

  async loadEarlierMessages(runId: string): Promise<boolean> {
    if (!runId || !this.token || this.loadingEarlierByRun[runId]) return false;
    const existing = this.messagesByRun[runId] ?? [];
    const apiIds = existing
      .map((m) => m.api_id)
      .filter((id): id is number => typeof id === "number" && Number.isFinite(id));
    if (apiIds.length === 0 || this.hasOlderMessagesByRun[runId] === false) return false;
    const beforeId = Math.min(...apiIds);
    this.loadingEarlierByRun = { ...this.loadingEarlierByRun, [runId]: true };
    try {
      const r = await fetchWithTimeout(
        `${this.apiBaseUrl.replace(/\/$/, "")}/sessions/${encodeURIComponent(runId)}/messages?limit=${MESSAGE_PAGE_SIZE}&before_id=${beforeId}`,
        { headers: { Authorization: `Bearer ${this.token}` } },
        20_000,
      );
      if (r.status === 401) { this.disconnect(); return false; }
      if (!r.ok) return false;
      const rows = (await r.json()) as ChatMessageApi[];
      if (!Array.isArray(rows) || rows.length === 0) {
        this.hasOlderMessagesByRun = { ...this.hasOlderMessagesByRun, [runId]: false };
        return false;
      }
      const mapped = rows.map((m) => this.#chatMessageFromApi(m));
      const current = this.messagesByRun[runId] ?? existing;
      const seen = new Set(current.map((m) => m.key));
      const fresh = mapped.filter((m) => !seen.has(m.key));
      if (fresh.length === 0) {
        this.hasOlderMessagesByRun = { ...this.hasOlderMessagesByRun, [runId]: false };
        return false;
      }
      this.messagesByRun = { ...this.messagesByRun, [runId]: [...fresh, ...current] };
      this.hasOlderMessagesByRun = { ...this.hasOlderMessagesByRun, [runId]: rows.length >= MESSAGE_PAGE_SIZE };
      return true;
    } catch (e) {
      console.warn("loadEarlierMessages failed", e);
      return false;
    } finally {
      this.loadingEarlierByRun = { ...this.loadingEarlierByRun, [runId]: false };
    }
  }

  async backfillAfterReconnect(runId: string) {
    if (!runId || !this.token) return;
    if (this.#backfillInFlightByRun[runId]) return;
    const highest = this.#maxSeqByRun[runId];
    if (highest === undefined) return;
    this.#backfillInFlightByRun[runId] = true;
    try {
      const r = await fetchWithTimeout(
        `${this.apiBaseUrl.replace(/\/$/, "")}/sessions/${encodeURIComponent(runId)}/messages?limit=200&after_seq=${highest}`,
        { headers: { Authorization: `Bearer ${this.token}` } }, 20_000);
      if (r.status === 401) { this.disconnect(); return; }
      if (!r.ok) return;
      const msgs = (await r.json()) as ChatMessageApi[];
      if (!Array.isArray(msgs) || msgs.length === 0) return;
      const existing = this.messagesByRun[runId] ?? [];
      const seenSeq = new Set<number>();
      for (const m of existing) { if (typeof m.seq === "number") seenSeq.add(m.seq); }
      const fresh: ChatMessage[] = [];
      for (const m of msgs) {
        const seq = typeof m.seq === "number" ? m.seq : null;
        if (seq !== null) {
          if (seenSeq.has(seq)) continue;
          seenSeq.add(seq);
          const cur = this.#maxSeqByRun[runId] ?? -1;
          if (seq > cur) this.#maxSeqByRun[runId] = seq;
        }
        fresh.push(this.#chatMessageFromApi(m));
      }
      if (fresh.length > 0) {
        this.messagesByRun = { ...this.messagesByRun, [runId]: truncateHead([...existing, ...fresh], MAX_LOADED_MESSAGES_PER_RUN) };
        this.#hydrateAwaitingFromMessages(runId);
      }
    } catch (e) { console.warn("backfillAfterReconnect failed", e); }
    finally { this.#backfillInFlightByRun[runId] = false; }
  }

  async selectSession(runId: string) {
    this.selectedRunId = runId; this.#subscribeToRun(runId);
    this.staleConfirmOpen = false; this.pendingStaleText = "";
    this.sessionDetailTab = "messages"; this.outputAutoScroll = true;
    const hostId = this.runs.find((r) => r.id === runId)?.host_id ?? "";
    if (hostId) void this.ensureStartHostTools(hostId);
    if (!this.messagesByRun[runId]) await this.loadMessages(runId);
    this.#hydrateAwaitingFromMessages(runId);
  }

  #hydrateAwaitingFromMessages(runId: string) {
    if (this.awaitingByRun[runId]) return;
    const msgs = this.messagesByRun[runId] ?? [];
    for (let i = msgs.length - 1; i >= 0; i--) {
      const m = msgs[i]!;
      if (m.kind === "run.permission_requested" && m.request_id) {
        const d = (m.data ?? {}) as Record<string, unknown>;
        this.awaitingByRun = {
          ...this.awaitingByRun,
          [runId]: {
            reason: typeof d["reason"] === "string" ? d["reason"] : undefined,
            prompt: typeof m.text === "string" ? m.text : undefined,
            request_id: m.request_id,
            op_tool: typeof d["op_tool"] === "string" ? d["op_tool"] : undefined,
            op_args: d["op_args"],
            op_args_summary: typeof d["op_args_summary"] === "string" ? d["op_args_summary"] : undefined,
            approve_text: typeof d["approve_text"] === "string" ? d["approve_text"] : undefined,
            deny_text: typeof d["deny_text"] === "string" ? d["deny_text"] : undefined,
            questions: d["questions"],
            actions: Array.isArray(d["actions"]) ? d["actions"] : undefined,
            suggestions: Array.isArray(d["suggestions"]) ? d["suggestions"] : undefined,
          },
        };
        return;
      }
    }
  }

  runToolFor(runId: string): string { return this.runs.find((x) => x.id === runId)?.tool ?? ""; }

  sendChatInput(raw?: string) {
    if (!this.selectedRunId || this.status !== "connected") return;
    const text = (raw ?? this.chatInputText).trim();
    if (!text) return;
    if (!this.ensureRunAliveForSend()) { this.pendingStaleText = text; return; }
    this.chatInputText = "";
    const a = this.selectedAwaiting;
    if (a) {
      if (a.request_id || a.op_tool) {
        if (text.toLowerCase() === "y" || text.toLowerCase() === "yes" || text.toLowerCase() === "approve") { this.sendDecision("approve"); return; }
        if (text.toLowerCase() === "n" || text.toLowerCase() === "no" || text.toLowerCase() === "deny") { this.sendDecision("deny"); return; }
      }
      if (a.reason === "prompt" && !a.request_id && !a.op_tool) {
        this.#sendInput(text + "\n"); return;
      }
    }
    this.#sendInput(text + "\n");
  }

  #sendInput(text: string) {
    if (!this.selectedRunId) return;
    void this.postRunInput(this.selectedRunId, text);
  }

  deadReasonText(reason: "unknown_run" | "stale_run"): string {
    return reason === "unknown_run" ? "会话不存在" : "会话已结束";
  }

  async postRunInput(runId: string, text: string): Promise<boolean> {
    if (!runId || !this.token) return false;
    const url = `${this.apiBaseUrl.replace(/\/$/, "")}/runs/${encodeURIComponent(runId)}/input`;
    let resp: Response;
    try {
      resp = await fetchWithTimeout(url, {
        method: "POST",
        headers: { "content-type": "application/json", Authorization: `Bearer ${this.token}` },
        body: JSON.stringify({ input_id: uid(), actor: "web", text: text.replace(/\r\n/g, "\r").replace(/\n/g, "\r") }),
      }, 20_000);
    } catch {
      this.setToast("发送失败（网络错误）");
      return false;
    }
    if (resp.status === 410) {
      let reason: "unknown_run" | "stale_run" = "stale_run";
      try {
        const body = (await resp.json()) as { reason?: string };
        if (body?.reason === "unknown_run") reason = "unknown_run";
      } catch {}
      const hostId = this.runs.find((r) => r.id === runId)?.host_id ?? this.startHostId;
      this.deadSessionByRun = { ...this.deadSessionByRun, [runId]: { reason, hostId } };
      return false;
    }
    if (resp.status === 401) {
      this.setToast("登录已过期");
      this.disconnect();
      return false;
    }
    if (!resp.ok) {
      this.setToast(`发送失败（${resp.status}）`);
      return false;
    }
    return true;
  }

  ensureRunAliveForSend(): boolean {
    if (!this.isSelectedRunStale) return true;
    this.staleConfirmOpen = true;
    return false;
  }

  async confirmSendDespiteStale() {
    const runId = this.selectedRunId;
    const text = this.pendingStaleText.trim();
    this.staleConfirmOpen = false;
    this.pendingStaleText = "";
    if (!runId || !text) return;
    this.chatInputText = "";
    await this.postRunInput(runId, text + "\n");
  }

  async recreateDeadSession() {
    const runId = this.selectedRunId;
    const dead = runId ? this.deadSessionByRun[runId] : undefined;
    const run = this.selectedRun;
    if (this.deadRecreating) return;
    this.deadRecreating = true;
    try {
      this.startHostId = dead?.hostId || run?.host_id || this.startHostId;
      if (run?.cwd?.trim()) this.startCwd = run.cwd.trim();
      this.startProjectId = run?.project_id?.trim() ?? "";
      if (run?.tool) this.startTool = run.tool;
      this.startOpencodeSessionId = "";
      void this.ensureStartHostTools(this.startHostId);
      await this.startRun();
      if (runId) {
        const next = { ...this.deadSessionByRun };
        delete next[runId];
        this.deadSessionByRun = next;
      }
      this.staleConfirmOpen = false;
      this.pendingStaleText = "";
    } finally {
      this.deadRecreating = false;
    }
  }
  sendDecision(decision: string, selectedActionId?: string) {
    if (!this.selectedRunId) return;
    const a = this.selectedAwaiting; const reqId = a?.request_id;
    if (!reqId) { this.#sendInput(decision === "approve" ? "y\n" : "n\n"); return; }
    const data: Record<string, unknown> = { request_id: reqId, actor: "web" };
    if (decision === "approve" && this.approvalForSession) data["decision"] = "approve_for_session";
    if (selectedActionId) data["selected_action_id"] = selectedActionId;
    this.#sendWs({ type: decision === "approve" ? "run.permission.approve" : "run.permission.deny", ts: new Date().toISOString(), run_id: this.selectedRunId, data });
  }

  sendActionDecision(actionId: string) {
    if (!this.selectedRunId) return;
    const a = this.selectedAwaiting;
    const actions = Array.isArray(a?.actions) ? a.actions : [];
    const action = actions.find((x: { id: string }) => x.id === actionId);
    const behavior = String(action?.behavior ?? "").toLowerCase();
    const decision = behavior === "deny" || behavior === "abort" ? "deny" : "approve";
    this.sendDecision(decision, actionId);
  }

  sendStop(signal = "term") {
    if (!this.selectedRunId) return;
    this.#sendWs({ type: "run.stop", ts: new Date().toISOString(), run_id: this.selectedRunId, data: { signal } });
  }

  hostDisplayName(h: any, hostId: string): string { return (h?.name ?? "").trim() || hostId; }

  toggleHostGroup(hostId: string) {
    this.hostGroupCollapsed = { ...this.hostGroupCollapsed, [hostId]: !this.hostGroupCollapsed[hostId] };
    localStorage.setItem("relay.hostGroupCollapsed.v1", JSON.stringify(this.hostGroupCollapsed));
  }

  suggestedStartCwdForHost(hostId: string): string {
    const saved = this.startCwdByHost[hostId]?.trim();
    if (saved) return saved;
    const recent = this.runs.find((run) => run.host_id === hostId && run.cwd?.trim());
    return recent?.cwd?.trim() ?? "";
  }

  applySuggestedStartCwd(force = false) {
    const suggested = this.suggestedStartCwdForHost(this.startHostId);
    if (force || !this.startCwd.trim() || this.startCwd === this.#lastSuggestedStartCwd) {
      if (this.startCwd !== suggested) this.startProjectId = "";
      this.startCwd = suggested;
    }
    this.#lastSuggestedStartCwd = suggested;
  }

  #rememberStartCwd(hostId: string, cwd: string) {
    const normalized = cwd.trim();
    if (!hostId.trim() || !normalized) return;
    this.startCwdByHost = { ...this.startCwdByHost, [hostId.trim()]: normalized };
    localStorage.setItem(START_CWD_STORAGE_KEY, JSON.stringify(this.startCwdByHost));
  }

  currentOpencodeToolStatus(): any {
    const statuses = this.startHostToolsById[this.startHostId] ?? null;
    return statuses?.find((item: any) => item.tool === "opencode") ?? null;
  }

  dynamicStartToolOptions(): Array<{ value: string; label: string }> {
    const statuses = this.startHostToolsById[this.startHostId];
    if (!statuses) return [{ value: "opencode", label: "opencode" }];
    return statuses.filter((item: any) => item.ok).map((item: any) => ({ value: item.tool, label: item.tool }));
  }

  async ensureStartHostTools(hostId: string, force = false) {
    const normalized = hostId.trim();
    if (!normalized || !this.token || this.status !== "connected") return;
    if (!force && normalized in this.startHostToolsById) return;
    this.startHostToolsLoadingById = { ...this.startHostToolsLoadingById, [normalized]: true };
    try {
      const resp = await this.#rpcCall("rpc.host.info", { host_id: normalized });
      const ok = dataBool(resp, "ok");
      if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
      const result = dataAny(resp, "result");
      const tools = parseHostToolStatuses(isRecord(result) ? result["tools"] : []);
      this.startHostToolsById = { ...this.startHostToolsById, [normalized]: tools };
    } catch { if (!(normalized in this.startHostToolsById)) this.startHostToolsById = { ...this.startHostToolsById, [normalized]: [] };
    } finally { this.startHostToolsLoadingById = { ...this.startHostToolsLoadingById, [normalized]: false }; }
  }

  async setHostDefaultModel(hostId: string, model: string) {
    const h = hostId.trim(); const wanted = model.trim();
    if (!h || !wanted || this.status !== "connected") return;
    if (this.hostModelsSwitchingById[h]) return;
    this.hostModelSwitchErrorByHost = { ...this.hostModelSwitchErrorByHost, [h]: undefined };
    this.hostModelsSwitchingById = { ...this.hostModelsSwitchingById, [h]: true };
    try {
      const resp = await this.#rpcCall("rpc.host.set_default_model", { host_id: h, new_default_model: wanted });
      const ok = dataBool(resp, "ok");
      if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
      const result = dataAny(resp, "result");
      const newModel = isRecord(result) && typeof result["new_default_model"] === "string" ? result["new_default_model"].trim() : wanted;
      const previousModel = isRecord(result) && typeof result["previous_default_model"] === "string" ? result["previous_default_model"] : "";
      const prevStatuses = this.startHostToolsById[h] ?? [];
      const nextStatuses = prevStatuses.map((item) => item.tool === "opencode" ? { ...item, default_model: newModel } : item);
      this.startHostToolsById = { ...this.startHostToolsById, [h]: nextStatuses };
      this.setToast(previousModel ? `默认模型：${previousModel} → ${newModel}` : `默认模型已切换：${newModel}`);
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      this.hostModelSwitchErrorByHost = { ...this.hostModelSwitchErrorByHost, [h]: message };
      this.setToast(`模型切换失败：${message || "未知错误"}`);
    } finally {
      this.hostModelsSwitchingById = { ...this.hostModelsSwitchingById, [h]: false };
    }
  }

  async startRun() {
    this.startError = "";
    try {
      const hostId = this.startHostId.trim();
      const tool = this.startTool.trim();
      const cwdInput = this.startCwd.trim();
      if (!hostId) throw new Error("缺少主机");
      let project: ProjectRow | null = null;
      if (this.startProjectId) {
        const candidate = this.projects.find((p) => p.id === this.startProjectId) ?? null;
        if (candidate && candidate.host_id === hostId && candidate.root_path === cwdInput) project = candidate;
      }
      if (!project && cwdInput) project = await this.ensureProject(hostId, cwdInput);
      if (project?.archived_at) throw new Error("项目已归档，无法新建会话");
      const data: Record<string, unknown> = { host_id: hostId, tool, cmd: this.startCmd.trim(), cwd: cwdInput || null };
      if (project?.id) data.project_id = project.id;
      if (this.startTool === "opencode" && this.startOpencodeModel.trim()) data.model = this.startOpencodeModel.trim();
      if (this.startTool === "opencode" && this.startOpencodeSessionId.trim()) data.opencode_session_id = this.startOpencodeSessionId.trim();
      const resp = await this.#rpcCall("rpc.run.start", data, { hostLevel: true });
      const ok = dataBool(resp, "ok");
      if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
      if (this.startCwd.trim()) this.#rememberStartCwd(this.startHostId, this.startCwd);
      this.selectedProjectId = "";
      await Promise.all([this.refreshRuns(), this.refreshProjects()]);
      this.view = "sessions";
      const result = dataAny(resp, "result");
      const newRunId = resp.run_id ?? (isRecord(result) && typeof result["run_id"] === "string" ? result["run_id"] : "");
      await this.selectSession(newRunId);
      this.setToast(`已启动 ${this.startTool}`);
    } catch (e) { this.startError = e instanceof Error ? e.message : String(e); }
  }

  async fetchFile() {
    this.fileError = ""; this.fileContent = "";
    try {
      const resp = await this.#rpcCall("rpc.fs.read", { path: this.filePath });
      const ok = dataBool(resp, "ok");
      if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
      const result = dataAny(resp, "result");
      this.fileContent = String(isRecord(result) ? (result.content ?? "") : "");
    } catch (e) { this.fileError = e instanceof Error ? e.message : String(e); }
  }

  async searchFiles() {
    this.searchError = ""; this.searchMatches = []; this.searchTruncated = false;
    try {
      const resp = await this.#rpcCall("rpc.fs.search", { q: this.searchQuery });
      const ok = dataBool(resp, "ok");
      if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
      const result = dataAny(resp, "result");
      if (!isRecord(result)) throw new Error("bad rpc result");
      const matches = result.matches;
      if (!Array.isArray(matches)) throw new Error("bad rpc matches");
      this.searchMatches = matches.filter((m: any): m is SearchMatch => isRecord(m) && Boolean(m.path));
    } catch (e) { this.searchError = e instanceof Error ? e.message : String(e); }
  }

  async fetchGitStatus() { this.gitError = ""; this.gitStatus = "";
    try {
      const resp = await this.#rpcCall("rpc.git.status", {});
      const ok = dataBool(resp, "ok"); if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
      const result = dataAny(resp, "result");
      this.gitStatus = String(isRecord(result) ? (result.stdout ?? "") : "");
    } catch (e) { this.gitError = e instanceof Error ? e.message : String(e); }
  }

  async fetchGitDiff() { this.gitError = ""; this.gitDiff = "";
    try {
      const data: Record<string, unknown> = {};
      if (this.gitDiffPath.trim()) data.path = this.gitDiffPath.trim();
      const resp = await this.#rpcCall("rpc.git.diff", data);
      const ok = dataBool(resp, "ok"); if (!ok) throw new Error(dataString(resp, "error") ?? "rpc failed");
      const result = dataAny(resp, "result");
      this.gitDiff = String(isRecord(result) ? (result.stdout ?? "") : "");
    } catch (e) { this.gitError = e instanceof Error ? e.message : String(e); }
  }

  queueStdin(text: string) {
    const runId = this.selectedRunId; if (!runId) return;
    if (this.#stdinBufRunId && this.#stdinBufRunId !== runId) { this.#stdinBuf = ""; if (this.#stdinBufTimer) { clearTimeout(this.#stdinBufTimer); this.#stdinBufTimer = null; } }
    this.#stdinBufRunId = runId; this.#stdinBuf += text ?? "";
    if (this.#stdinBuf.length >= 4096) { this.#flushStdinBuf(); return; }
    if (!this.#stdinBufTimer) this.#stdinBufTimer = setTimeout(() => this.#flushStdinBuf(), 20);
  }

  #flushStdinBuf() {
    if (this.#stdinBufTimer) { clearTimeout(this.#stdinBufTimer); this.#stdinBufTimer = null; }
    const runId = this.#stdinBufRunId; const chunk = this.#stdinBuf;
    this.#stdinBufRunId = ""; this.#stdinBuf = "";
    if (!chunk || !runId || runId !== this.selectedRunId) return;
    this.#sendWs({ type: "run.send_stdin", ts: new Date().toISOString(), run_id: runId, data: { actor: "web", text: chunk.replace(/\r\n/g, "\r").replace(/\n/g, "\r") } });
  }

  handleChatInputKeydown(ev: KeyboardEvent) { ev.preventDefault(); this.sendChatInput(); }
  handleOutputScroll() {}
  async refreshSelectedSession() { await Promise.all([this.refreshHosts(), this.refreshRuns(), this.refreshProjects()]); if (this.selectedRunId) await this.loadMessages(this.selectedRunId); }
  openInputModal(prefill = "") { this.inputModalText = prefill; this.inputModalOpen = true; }
  closeInputModal() { this.inputModalOpen = false; this.inputModalText = ""; }
  sendQuickInput(text: string) {
    if (!this.ensureRunAliveForSend()) { this.closeInputModal(); return; }
    this.#sendInput(text); this.closeInputModal();
  }
  runOutputSearch() { this.outputSearchActive = this.outputSearchText.trim(); this.outputSearchCursor = 0; }
  nextOutputMatch() { if (this.outputSearchMatches.length) this.outputSearchCursor = (this.outputSearchCursor + 1) % this.outputSearchMatches.length; }
  prevOutputMatch() { if (this.outputSearchMatches.length) this.outputSearchCursor = (this.outputSearchCursor - 1 + this.outputSearchMatches.length) % this.outputSearchMatches.length; }
  clearOutputSearch() { this.outputSearchText = ""; this.outputSearchActive = ""; this.outputSearchCursor = 0; }
  toggleOutputAutoScroll() { this.outputAutoScroll = !this.outputAutoScroll; }
  jumpToLatest() { this.outputAutoScroll = true; }
  resumeOutputAutoScroll() { this.outputAutoScroll = true; }
  focusOutputSearch() { this.outputSearchInputEl?.focus(); }
  handleOutputSearchKeydown(ev: KeyboardEvent) {
    if (ev.key === "Enter") { ev.preventDefault(); this.runOutputSearch(); }
    else if (ev.key === "ArrowDown") { ev.preventDefault(); this.nextOutputMatch(); }
    else if (ev.key === "ArrowUp") { ev.preventDefault(); this.prevOutputMatch(); }
  }
  async copyOutput() { try { await navigator.clipboard.writeText(this.selectedOutput || ""); this.setToast("已复制"); } catch { this.setToast("复制失败"); } }

  sendInputModalText() {
    if (!this.ensureRunAliveForSend()) { this.closeInputModal(); return; }
    let t = this.inputModalText;
    if (t && !t.includes("\n") && !t.endsWith("\r")) t += "\n";
    this.#sendInput(t); this.closeInputModal();
  }

  includeOutputInMessages(runId: string): boolean { return true; }

  async fetchHostInfo() {
    try {
      const resp = await this.#rpcCall("rpc.host.info", { host_id: this.hostDiagHostId });
      this.hostInfo = dataBool(resp, "ok") ? JSON.stringify(dataAny(resp, "result") ?? null, null, 2) : "";
    } catch (e: any) { this.hostDiagError = e.message; }
  }
  async fetchHostDoctor() {
    try {
      const resp = await this.#rpcCall("rpc.host.doctor", { host_id: this.hostDiagHostId });
      this.hostDoctor = dataBool(resp, "ok") ? JSON.stringify(dataAny(resp, "result") ?? null, null, 2) : "";
    } catch (e: any) { this.hostDiagError = e.message; }
  }
  async fetchHostCapabilities() {
    try {
      const resp = await this.#rpcCall("rpc.host.capabilities", { host_id: this.hostDiagHostId });
      this.hostCapabilities = dataBool(resp, "ok") ? JSON.stringify(dataAny(resp, "result") ?? null, null, 2) : "";
    } catch (e: any) { this.hostDiagError = e.message; }
  }
  async fetchHostLogs() {
    try {
      const resp = await this.#rpcCall("rpc.host.logs.tail", { host_id: this.hostDiagHostId, lines: 200, max_bytes: 200000 });
      this.hostLogs = dataBool(resp, "ok") ? JSON.stringify(dataAny(resp, "result") ?? null, null, 2) : "";
    } catch (e: any) { this.hostDiagError = e.message; }
  }
  async fetchServerLogs() {
    this.serverLogsError = ""; if (!this.token) return;
    try {
      const r = await fetchWithTimeout(`${this.apiBaseUrl.replace(/\/$/, "")}/server/logs/tail?lines=200&max_bytes=200000`, { headers: { Authorization: `Bearer ${this.token}` } }, 20_000);
      if (r.status === 401) { this.disconnect(); return; }
      if (!r.ok) throw new Error(`server.logs.tail failed: ${r.status}`);
      const p = JSON.parse(await r.text());
      this.serverLogsPath = typeof p.path === "string" ? p.path : "";
      this.serverLogs = typeof p.text === "string" ? p.text : "";
      this.serverLogsTruncated = Boolean(p.truncated);
    } catch (e: any) { this.serverLogsError = e.message; }
  }

  sessionTitle(r: any): string {
    const s = (r.cwd || "").trim();
    if (!s || s === "." || s === "/") return "";
    return s.split(/[\\/]+/g).filter(Boolean).slice(-1)[0] ?? "";
  }
  sessionSummary(r: any): string { const s = (r.cwd || "").trim(); return (!s || s === ".") ? "" : s; }
  cwdShort(r: any): string { const s = (r.cwd || "").trim(); if (!s || s === ".") return ""; return s.length > 60 ? `${s.slice(0, 60)}…` : s; }

  formatRelativeTime(ts?: string | null): string {
    if (!ts) return "";
    const t = Date.parse(ts);
    if (!Number.isFinite(t)) return "";
    const sec = Math.floor(Math.max(0, Date.now() - t) / 1000);
    if (sec < 10) return "刚刚";
    if (sec < 60) return `${sec}秒前`;
    const min = Math.floor(sec / 60);
    if (min < 60) return `${min}分钟前`;
    const hr = Math.floor(min / 60);
    if (hr < 24) return `${hr}小时前`;
    const day = Math.floor(hr / 24);
    return day < 7 ? `${day}天前` : new Date(t).toLocaleDateString();
  }

  formatAbsTime = (ts: string): string => {
    const t = Date.parse(ts);
    if (!Number.isFinite(t)) return ts;
    const d = new Date(t);
    const p = (n: number) => (n < 10 ? `0${n}` : `${n}`);
    return `${d.getFullYear()}/${d.getMonth() + 1}/${d.getDate()} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
  };
  renderMarkdownBasic = (src: string): string => {
    const parts = (src ?? "").split("```");
    let out = "";
    for (let i = 0; i < parts.length; i++) {
      const chunk = parts[i] ?? "";
      if (i % 2 === 1) {
        const body = chunk.includes("\n") ? chunk.slice(chunk.indexOf("\n") + 1) : chunk;
        out += `<pre>${this.#escapeHtml(body.trimEnd())}</pre>`;
      } else out += this.#renderMarkdownTextBlock(chunk);
    }
    return out;
  }
  #escapeHtml(s: string): string { return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;"); }
  #renderMarkdownTextBlock(raw: string): string {
    const lines = raw.split("\n"); const blocks: string[] = [];
    for (let i = 0; i < lines.length; i++) {
      const t = lines[i]?.trim(); if (!t) continue;
      const h = t.match(/^(#{1,6})\s+(.*)$/);
      if (h) { blocks.push(`<h${h[1]!.length}>${h[2]}</h${h[1]!.length}>`); continue; }
      blocks.push(`<p>${this.#escapeHtml(t)}</p>`);
    }
    return blocks.join("");
  }

  statusLabel(r: any): { label: string; kind: string; state: string } {
    if (r.host_offline) return { label: "主机离线", kind: "done", state: "offline" };
    if (r.status === "stale") return { label: "已结束", kind: "done", state: "ended" };
    if (r.status === "awaiting_approval") {
      const reason = (r.pending_reason ?? "").trim().toLowerCase();
      if (reason === "prompt") return { label: "等待输入", kind: "warning", state: "awaiting_input" };
      return { label: "待审批", kind: "warning", state: "awaiting_approval" };
    }
    if (r.status === "awaiting_input") return { label: "等待输入", kind: "warning", state: "awaiting_input" };
    if (r.status === "running") return { label: "运行中", kind: "running", state: "running" };
    if (r.status === "exited") {
      const failed = typeof r.exit_code === "number" && r.exit_code !== 0;
      return failed ? { label: "错误", kind: "error", state: "error" } : { label: "已结束", kind: "done", state: "ended" };
    }
    return { label: r.status, kind: "done", state: "ended" };
  }

  tailLines(text: string, maxLines: number): string {
    if (!text) return "";
    let idx = text.length; let lines = 0;
    while (idx > 0) { const n = text.lastIndexOf("\n", idx - 1); if (n === -1) break; lines++; if (lines >= maxLines) return text.slice(n + 1); idx = n; }
    return text;
  }

  copyText = (text: string) => {
    if (!text) return;
    try {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      document.execCommand("copy");
      document.body.removeChild(ta);
      this.setToast("已复制");
    } catch {
      this.setToast("复制失败");
    }
  };
  riskForOpTool(name?: string | null): any {
    const t = (name ?? "").trim().toLowerCase();
    if (!t) return null;
    if (t.startsWith("fs.read")) return { kind: "read", label: "读取" };
    if (t.startsWith("fs.write")) return { kind: "write", label: "写入" };
    if (t === "bash" || t.endsWith(".bash")) return { kind: "exec", label: "执行" };
    return { kind: "other", label: "其他" };
  }

  awaitingIsApproval(a: any): boolean { if (!a) return false; return Boolean(a.request_id || a.op_tool); }
  awaitingIsPrompt(a: any): boolean { if (!a) return false; return (a.reason ?? "") === "prompt" && !a.request_id && !a.op_tool; }
  awaitingWantsYesNo(a: any): boolean {
    if (!a || a.op_tool) return false;
    const p = (a.prompt ?? "").trim().toLowerCase();
    return p.includes("proceed?") || p.includes("continue?") || p.includes("confirm") || p.includes("(y/n)");
  }

  addTodo(text: string) {
    if (!this.selectedRunId) return;
    const t = text.trim(); if (!t) return;
    this.todos = [{ id: uid(), text: t, done: false, created_at: new Date().toISOString() }, ...this.todos];
    this.#saveTodos(this.selectedRunId, this.todos);
  }
  toggleTodo(id: string) { if (!this.selectedRunId) return; this.todos = this.todos.map((t) => t.id === id ? { ...t, done: !t.done } : t); this.#saveTodos(this.selectedRunId, this.todos); }
  removeTodo(id: string) { if (!this.selectedRunId) return; this.todos = this.todos.filter((t) => t.id !== id); this.#saveTodos(this.selectedRunId, this.todos); }
  #saveTodos(runId: string, items: TodoItem[]) { localStorage.setItem(`relay.todo.${runId}`, JSON.stringify(items)); }
}

export const relay = new RelayStore();
