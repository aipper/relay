import { test as base, expect, type Page } from "@playwright/test";
export { expect };

export interface TestFixtures {
  page: Page;
}

export async function resetMockState() {}

export async function setScenario(_baseUrl: string, _scenario: object) {}

export const test = base.extend<TestFixtures>({
  page: async ({ browser }, use) => {
    const context = await browser.newContext({ ignoreHTTPSErrors: true });
    await context.grantPermissions(["notifications"]).catch(() => {});
    const page = await context.newPage();

    await page.addInitScript(async () => {
      const MOCK_TOKEN = "mock-token-abc123";
      const DEFAULT_HOSTS = [
        { id: "host-dev", name: "Development", online: true },
        { id: "host-prod", name: "Production", online: false },
      ];
      const DEFAULT_SESSIONS = [
        { id: "run-001", host_id: "host-dev", project_id: "proj-relay", tool: "opencode", cwd: "/home/ab/projects/relay", status: "running", started_at: new Date(Date.now() - 120_000).toISOString(), last_active_at: new Date(Date.now() - 30_000).toISOString() },
        { id: "run-002", host_id: "host-dev", project_id: "proj-web", tool: "opencode", cwd: "/home/ab/projects/web", status: "exited", exit_code: 0, started_at: new Date(Date.now() - 600_000).toISOString(), last_active_at: new Date(Date.now() - 580_000).toISOString() },
        { id: "run-003", host_id: "host-dev", project_id: "proj-tmp", tool: "opencode", cwd: "/tmp", status: "awaiting_approval", pending_request_id: "req-001", pending_reason: "tool", pending_op_tool: "fs.write", pending_op_args_summary: '{"path":"/etc/passwd"}', started_at: new Date(Date.now() - 90_000).toISOString(), last_active_at: new Date(Date.now() - 5_000).toISOString() },
      ];
      const DEFAULT_MESSAGES = [
        { id: 1, seq: 1, ts: new Date(Date.now() - 100_000).toISOString(), role: "assistant", kind: "run.started", text: "run started" },
        { id: 2, seq: 2, ts: new Date(Date.now() - 95_000).toISOString(), role: "assistant", kind: "run.output", text: "Hello! I'm ready to help.\n" },
        { id: 3, seq: 3, ts: new Date(Date.now() - 80_000).toISOString(), role: "assistant", kind: "tool.call", text: 'tool.call fs.read {"path":"package.json"}' },
        { id: 4, ts: new Date(Date.now() - 75_000).toISOString(), role: "assistant", kind: "tool.result", text: 'tool.result fs.read ok=true duration_ms=12 {"name":"relay"}' },
        { id: 5, seq: 5, ts: new Date(Date.now() - 50_000).toISOString(), role: "assistant", kind: "run.output", text: "Found the project. Let me continue working on this.\n" },
        { id: 6, seq: 6, ts: new Date(Date.now() - 40_000).toISOString(), role: "user", kind: "run.input", text: "Please inspect the project" },
      ];
      const seedParams = new URLSearchParams(window.location.search);
      const seedPerf = seedParams.get("e2e_perf") === "1";
      const seedPaged = seedParams.get("e2e_paged") === "1";
      const seedStates = seedParams.get("e2e_states") === "1";
      const seedContext = seedParams.get("e2e_context") ?? "";
      const seedOutput = seedParams.get("e2e_output") === "long";
      const seedError = seedParams.get("e2e_error") === "1";
      const seedTodo = seedParams.get("e2e_todo") ?? "";
      if (seedTodo === "1" || seedTodo === "empty") {
        const todoRun = (DEFAULT_SESSIONS as any[]).find((r) => r.id === "run-001");
        if (todoRun) {
          todoRun.session_todos = seedTodo === "1"
            ? [
                { content: "梳理任务范围", status: "completed", priority: "high" },
                { content: "实现待办面板", status: "in_progress", priority: "high" },
                { content: "补充回归测试", status: "pending", priority: "medium" },
              ]
            : [];
        }
      }
      const LONG_OUTPUT_TEXT = Array.from({ length: 240 }, (_, idx) =>
        `line ${idx + 1}: relay output streaming sample for autoscroll verification`,
      ).join("\n") + "\n";
      const PERF_MESSAGES = (() => {
        if (!seedPerf) return DEFAULT_MESSAGES;
        const base = Date.now() - 1_500_000;
        const out: any[] = [];
        for (let i = 1; i <= 1500; i++) {
          const ts = new Date(base + i * 1000).toISOString();
          const mod = i % 10;
          if (mod === 0 || mod === 5) {
            out.push({ id: i, seq: i, ts, role: "user", kind: "run.input", text: `消息 #${i}: 请检查模块 ${i} 的状态并说明下一步修改。` });
          } else if (mod === 2 || mod === 6) {
            out.push({ id: i, seq: i, ts, role: "assistant", kind: "tool.call", request_id: `perf-req-${i}`, text: `tool.call fs.read {"path":"src/module-${i}.ts"}`, data: { tool: "fs.read", args: { path: `src/module-${i}.ts` } } });
          } else if (mod === 3 || mod === 7) {
            out.push({ id: i, seq: i, ts, role: "assistant", kind: "tool.result", request_id: `perf-req-${i - 1}`, text: `tool.result fs.read ok=true duration_ms=12 {"bytes":${i * 10}}`, data: { ok: true, result: { bytes: i * 10 } } });
          } else {
            out.push({ id: i, seq: i, ts, role: "assistant", kind: "run.output", text: `分析步骤 #${i}: 正在检查工作区文件并整理结果，确认配置与测试覆盖情况。\n` });
          }
        }
        return out;
      })();
      const PAGED_MESSAGES = (() => {
        if (!seedPaged) return DEFAULT_MESSAGES;
        const base = Date.now() - 400_000;
        return Array.from({ length: 380 }, (_, idx) => {
          const i = idx + 1;
          const ts = new Date(base + i * 1000).toISOString();
          return i % 2 === 0
            ? { id: i, seq: i, ts, role: "assistant", kind: "run.output", text: `较早回复 #${i}` }
            : { id: i, seq: i, ts, role: "user", kind: "run.input", text: `较早提问 #${i}` };
        });
      })();
      const WS_STREAM: Record<string, object[]> = {
        "run-001": [{ type: "run.output", ts: new Date(Date.now() - 20_000).toISOString(), run_id: "run-001", seq: 10, data: { text: seedOutput ? LONG_OUTPUT_TEXT : "[mock] real-time update from WebSocket\n" } }],
        "run-003": [{ type: "run.permission_requested", ts: new Date(Date.now() - 5_000).toISOString(), run_id: "run-003", data: { request_id: "req-001", reason: "tool", op_tool: "fs.write", op_args_summary: '{"path":"/etc/passwd"}', op_args: { path: "/etc/passwd", mode: "append" }, approve_text: "同意", deny_text: "拒绝", prompt: "Tool fs.write wants to write to /etc/passwd. Allow?" } }],
      };
      if (seedError) {
        WS_STREAM["run-001"] = [
          ...WS_STREAM["run-001"],
          { type: "run.output", ts: new Date(Date.now() - 15_000).toISOString(), run_id: "run-001", seq: 11, data: { stream: "stderr", text: "live-boom\n" } },
          { type: "tool.result", ts: new Date(Date.now() - 12_000).toISOString(), run_id: "run-001", seq: 12, data: { request_id: "req-live-1", tool: "fs.read", ok: false, error: "permission denied" } },
          { type: "run.exited", ts: new Date(Date.now() - 10_000).toISOString(), run_id: "run-001", seq: 13, data: { exit_code: 7 } },
        ];
        const now = Date.now();
        DEFAULT_SESSIONS.push({
          id: "run-err",
          host_id: "host-dev",
          project_id: "proj-relay",
          tool: "opencode",
          cwd: "/home/ab/projects/relay",
          status: "exited",
          exit_code: 2,
          has_tool_error: true,
          last_stderr: "prefix-" + "x".repeat(230) + "-TAIL_ERR",
          started_at: new Date(now - 500_000).toISOString(),
          last_active_at: new Date(now - 480_000).toISOString(),
        });
      }
      if (seedStates) {
        WS_STREAM["run-004"] = [{
          type: "run.awaiting_input",
          ts: new Date(Date.now() - 3_000).toISOString(),
          run_id: "run-004",
          data: { reason: "prompt", prompt: "需要你确认下一步：继续部署到灰度环境吗？" },
        }];
      }
      const DEFAULT_PROJECTS: any[] = [
        { id: "proj-relay", host_id: "host-dev", root_path: "/home/ab/projects/relay", name: "relay", kind: "git", git_remote: "https://github.com/example/relay.git", default_branch: "main", created_at: new Date(Date.now() - 1_000_000).toISOString(), last_active_at: new Date(Date.now() - 30_000).toISOString(), archived_at: null },
        { id: "proj-web", host_id: "host-dev", root_path: "/home/ab/projects/web", name: "web", kind: "folder", git_remote: null, default_branch: null, created_at: new Date(Date.now() - 1_000_000).toISOString(), last_active_at: new Date(Date.now() - 580_000).toISOString(), archived_at: null },
        { id: "proj-tmp", host_id: "host-dev", root_path: "/tmp", name: "tmp", kind: "folder", git_remote: null, default_branch: null, created_at: new Date(Date.now() - 1_000_000).toISOString(), last_active_at: new Date(Date.now() - 5_000).toISOString(), archived_at: null },
      ];
      const seedMany = new URLSearchParams(window.location.search).get("e2e_many") === "1";
      if (seedMany) {
        const now = Date.now();
        for (let i = 0; i < 14; i++) {
          const project = i < 5 ? DEFAULT_PROJECTS[2] : i < 10 ? DEFAULT_PROJECTS[0] : DEFAULT_PROJECTS[1];
          const mod = i % 4;
          const status = mod === 0 ? "awaiting_approval" : mod === 1 ? "awaiting_input" : mod === 2 ? "running" : "exited";
          DEFAULT_SESSIONS.push({
            id: `run-seed-${i + 1}`,
            host_id: "host-dev",
            project_id: project.id,
            tool: "opencode",
            cwd: `${project.root_path}/seed-${i + 1}`,
            status,
            exit_code: status === "exited" ? 0 : undefined,
            started_at: new Date(now - 300_000 - i * 60_000).toISOString(),
            last_active_at: new Date(now - 120_000 - i * 60_000).toISOString(),
          });
        }
      }
      if (seedStates) {
        const now = Date.now();
        DEFAULT_SESSIONS.push({
          id: "run-004",
          host_id: "host-dev",
          project_id: "proj-relay",
          tool: "opencode",
          cwd: "/home/ab/projects/relay",
          status: "awaiting_input",
          pending_reason: "prompt",
          pending_prompt: "需要你确认下一步：继续部署到灰度环境吗？",
          started_at: new Date(now - 150_000).toISOString(),
          last_active_at: new Date(now - 10_000).toISOString(),
        });
      }
      const normalizeProject = (project: any) => {
        const runs = DEFAULT_SESSIONS.filter((r) => r.project_id === project.id);
        return {
          ...project,
          counts: {
            total_runs: runs.length,
            active_runs: runs.filter((r) => r.status === "running").length,
            awaiting_runs: runs.filter((r) => r.status === "awaiting_approval" || r.status === "awaiting_input").length,
          },
        };
      };
      const projectDescriptor = (project: any) => ({
        root_path: project.root_path,
        name: project.name,
        kind: project.kind,
        git_remote: project.git_remote,
        default_branch: project.default_branch,
      });
      const resolveProjectForStart = (hostId: string, projectId: string, cwd: string) => {
        let project = projectId ? DEFAULT_PROJECTS.find((p) => p.id === projectId && p.host_id === hostId) : undefined;
        if (!project && cwd) {
          project = DEFAULT_PROJECTS.find((p) => p.host_id === hostId && (cwd === p.root_path || cwd.startsWith(p.root_path + "/")));
        }
        if (!project) {
          const path = cwd || "/tmp";
          project = {
            id: "proj-" + Date.now(),
            host_id: hostId,
            root_path: path,
            name: path.split("/").filter(Boolean).slice(-1)[0] || "project",
            kind: "folder",
            git_remote: null,
            default_branch: null,
            created_at: new Date().toISOString(),
            last_active_at: new Date().toISOString(),
            archived_at: null,
          };
          DEFAULT_PROJECTS.push(project);
        }
        return project;
      };

      // ---- Thread / Run / Provider Session test model ----
      for (const run of DEFAULT_SESSIONS as any[]) {
        if (!run.thread_id) {
          run.thread_id = run.id === "run-001" ? "thr-001" : run.id === "run-002" ? "thr-002" : run.id === "run-003" ? "thr-003" : `thr-${run.id.replace(/^run-/, "")}`;
        }
        if (!run.provider_session_id) run.provider_session_id = `ps-${run.id}`;
      }
      const THREAD_TITLES: Record<string, string> = { "thr-001": "relay", "thr-002": "web", "thr-003": "tmp", "thr-err": "error-demo" };
      const THREAD_MESSAGES: Record<string, any[]> = {};
      let nextMessageId = 10000;
      let nextThreadSeq = 100;
      const nowIso = () => new Date().toISOString();
      const baseName = (p: string) => p.split("/").filter(Boolean).slice(-1)[0] || p || "thread";
      const isActiveRunStatus = (status: string) => status === "running" || status === "awaiting_approval" || status === "awaiting_input";
      const runsForThread = (threadId: string) => (DEFAULT_SESSIONS as any[]).filter((r) => r.thread_id === threadId);
      const sortedRunsForThread = (threadId: string) => runsForThread(threadId).slice().sort((a, b) => String(a.started_at).localeCompare(String(b.started_at)));
      const latestRunForThread = (threadId: string) => runsForThread(threadId).find((r) => isActiveRunStatus(r.status)) ?? runsForThread(threadId)[runsForThread(threadId).length - 1] ?? null;
      const latestChronologicalRun = (threadId: string) => {
        const runs = sortedRunsForThread(threadId);
        return runs[runs.length - 1] ?? null;
      };
      const summarizeThread = (threadId: string) => {
        const runs = runsForThread(threadId);
        const chronological = sortedRunsForThread(threadId);
        const active = runs.find((r) => isActiveRunStatus(r.status)) ?? null;
        const latest = chronological[chronological.length - 1] ?? runs[0] ?? null;
        const current = active ?? latest;
        const first = chronological[0] ?? current;
        return {
          id: threadId,
          project_id: current?.project_id ?? null,
          host_id: current?.host_id ?? null,
          title: THREAD_TITLES[threadId] ?? baseName(current?.cwd ?? ""),
          created_at: first?.started_at ?? nowIso(),
          last_active_at: current?.last_active_at ?? current?.started_at ?? first?.started_at ?? nowIso(),
          active_run_id: active?.id ?? null,
          latest_run_id: latest?.id ?? null,
          run_count: runs.length,
          current_run: current,
        };
      };
      const listThreads = () => {
        const seen: string[] = [];
        for (const run of DEFAULT_SESSIONS as any[]) {
          if (!seen.includes(run.thread_id)) seen.push(run.thread_id);
        }
        return seen.map((tid) => summarizeThread(tid));
      };
      const threadDetail = (threadId: string) => ({
        ...summarizeThread(threadId),
        runs: sortedRunsForThread(threadId).map((r) => ({ ...r, thread_id: threadId })),
      });
      const baseMessagesFor = (threadId: string, runId: string) => {
        let rows: any[] = DEFAULT_MESSAGES;
        if (seedPerf && threadId === "thr-001") rows = PERF_MESSAGES;
        else if (seedPaged && threadId === "thr-001") rows = PAGED_MESSAGES;
        const out = rows.map((m) => ({ ...m, run_id: m.run_id ?? runId }));
        if (threadId === "thr-001" && (seedTodo === "1" || seedTodo === "empty" || seedTodo === "fallback")) {
          out.push({
            id: nextMessageId++,
            ts: nowIso(),
            role: "assistant",
            kind: "run.output",
            run_id: runId,
            text: "TODO: 文本建议项\n- [ ] 清单建议项\n",
          });
        }
        return out;
      };
      const seedContextEvents = (threadId: string, msgs: any[]) => {
        if (threadId !== "thr-001" || !seedContext) return;
        const runId = "run-001";
        const ts = nowIso();
        const push = (kind: string, data: unknown, seq: number) => {
          msgs.push({ id: nextMessageId++, ts, role: "system", kind, run_id: runId, seq, text: kind, data });
        };
        const baseReport = () => push("run.context", {
          state: "report", captured_at: ts, model: "openai/gpt-5", used_tokens: 12300, window_tokens: 128000,
          auto_compact_at_tokens: 100000,
          categories: [{ name: "system", tokens: 300 }, { name: "messages", tokens: 12000, deferred: true }],
          categories_omitted: 2,
        }, 10);
        if (seedContext === "report") {
          baseReport();
        } else if (seedContext === "estimate") {
          push("run.context", { state: "estimate", captured_at: ts, used_tokens: 12300, window_tokens: 128000 }, 10);
        } else if (seedContext === "estimate_nowindow") {
          push("run.context", { state: "estimate", captured_at: ts, used_tokens: 12300 }, 10);
        } else if (seedContext === "percentage") {
          push("run.context", { state: "percentage", captured_at: ts, percent: 128.5 }, 10);
        } else if (seedContext === "unknown_unsupported") {
          push("run.context", { state: "unknown", captured_at: ts, reason: "unsupported" }, 10);
        } else if (seedContext === "model_changed") {
          baseReport();
          push("run.context", { state: "unknown", captured_at: ts, reason: "model_changed" }, 11);
        } else if (seedContext === "compaction") {
          baseReport();
          push("run.compaction", {
            trigger: "auto", tokens_before: 12000, tokens_after: 2000, turns_covered: 3,
          }, 11);
          push("run.context", { state: "unknown", captured_at: ts, reason: "after_compaction" }, 12);
        } else if (seedContext === "compaction_min") {
          baseReport();
          push("run.compaction", { trigger: "provider_command" }, 11);
          push("run.context", { state: "unknown", captured_at: ts, reason: "after_compaction" }, 12);
        }
      };
      const ensureThreadMessages = (threadId: string) => {
        if (!THREAD_MESSAGES[threadId]) {
          const run = latestRunForThread(threadId) ?? latestChronologicalRun(threadId);
          THREAD_MESSAGES[threadId] = baseMessagesFor(threadId, run?.id ?? "");
          seedContextEvents(threadId, THREAD_MESSAGES[threadId]);
        }
        return THREAD_MESSAGES[threadId];
      };
      const appendThreadMessage = (threadId: string, runId: string, kind: string, role: string, text: string, data?: unknown, seq?: number) => {
        const msgs = ensureThreadMessages(threadId);
        const row = { id: nextMessageId++, ts: nowIso(), role, kind, run_id: runId, seq, text, ...(data !== undefined ? { data } : {}) };
        msgs.push(row);
        return row;
      };
      const emitAppEvent = (payload: Record<string, unknown>) => {
        const w = window as unknown as Record<string, any>;
        for (const sock of (w.__e2eWsSockets ?? []) as any[]) {
          try { sock.dispatchEvent(new MessageEvent("message", { data: JSON.stringify(payload) })); } catch { /* ignore */ }
        }
      };
      const providerCandidates = () => [
        {
          provider: "opencode", native_session_id: "ses-unbound-1", locator_kind: "provider_api", locator: "ses-unbound-1",
          resumable: true, title: "登录修复", cwd: "/home/ab/projects/relay", updated_at: nowIso(),
          project: projectDescriptor(DEFAULT_PROJECTS[0]), bound: false, unbound: true, thread_id: null, thread_title: null, project_id: null, archived: false,
        },
        {
          provider: "opencode", native_session_id: "ses-bound-1", locator_kind: "provider_api", locator: "ses-bound-1",
          resumable: true, title: "已绑定任务", cwd: "/home/ab/projects/web", updated_at: nowIso(),
          project: projectDescriptor(DEFAULT_PROJECTS[1]), bound: true, unbound: false, provider_session_id: "ps-run-002", thread_id: "thr-002", thread_title: THREAD_TITLES["thr-002"], project_id: "proj-web", archived: false,
        },
        {
          provider: "opencode", native_session_id: "ses-unavailable-1", locator_kind: "provider_api", locator: "ses-unavailable-1",
          resumable: false, unavailable_reason: "not_found", title: "丢失会话", cwd: "/home/ab/projects/relay", updated_at: nowIso(),
          project: projectDescriptor(DEFAULT_PROJECTS[0]), bound: false, unbound: true, thread_id: null, archived: false,
        },
      ];
      const currentThreadIdForRun = (runId: string) => (DEFAULT_SESSIONS as any[]).find((r) => r.id === runId)?.thread_id ?? "";

      const originalFetch = window.fetch.bind(window);
      const originalJson = Response.prototype.json;
      Response.prototype.json = async function (this: Response, ...args: any[]) {
        const isMessages = this.headers.get("X-E2E-Messages") === "1";
        const t0 = performance.now();
        const data = await originalJson.apply(this, args as []);
        if (isMessages) {
          const w = window as unknown as Record<string, any>;
          const t1 = performance.now();
          w.__e2ePerf = { ...(w.__e2ePerf || {}), parseStart: t0, parseEnd: t1, parseMs: t1 - t0 };
        }
        return data;
      } as typeof Response.prototype.json;
      (window as unknown as Record<string, unknown>).__e2eInputGone = null;
      (window as unknown as Record<string, unknown>).__e2eLastRunStart = null;
      (window as unknown as Record<string, unknown>).WebSocket = class extends EventTarget {
        static CONNECTING = 0;
        static OPEN = 1;
        static CLOSING = 2;
        static CLOSED = 3;
        url: string;
        readyState: number = 0;
        CONNECTING = 0;
        OPEN = 1;
        CLOSING = 2;
        CLOSED = 3;
        private _timeoutId: ReturnType<typeof setTimeout> | null = null;

        constructor(url: string, _protocols?: string | string[]) {
          super();
          this.url = url;
          const e2eWindow = window as unknown as Record<string, any>;
          if (!Array.isArray(e2eWindow.__e2eWsSockets)) e2eWindow.__e2eWsSockets = [];
          e2eWindow.__e2eWsSockets.push(this);
          const path = (() => { try { return new URL(url, "http://localhost").pathname; } catch { return url; } })();
          if (path.startsWith("/ws/")) {
            this.readyState = 1;
            this._timeoutId = setTimeout(() => {
              this.dispatchEvent(new Event("open"));
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "connected", ts: new Date().toISOString() }) }));
            }, 10);
          } else {
            this.readyState = 1;
            this._timeoutId = setTimeout(() => { this.dispatchEvent(new Event("open")); }, 10);
          }
        }

        set onopen(fn: ((this: unknown, ev: Event) => void) | null) { if (fn) this.addEventListener("open", fn as EventListener); }
        set onmessage(fn: ((this: unknown, ev: MessageEvent) => void) | null) { if (fn) this.addEventListener("message", fn as EventListener); }
        set onclose(fn: ((this: unknown, ev: CloseEvent) => void) | null) { if (fn) this.addEventListener("close", fn as EventListener); }
        set onerror(fn: ((this: unknown, ev: Event) => void) | null) { if (fn) this.addEventListener("error", fn as EventListener); }

        send(data: string) {
          if (this.readyState !== 1) return;
          try {
            const msg = JSON.parse(data);
            if (msg.type === "run.subscribe" && msg.run_id) {
              const stream = WS_STREAM[msg.run_id] ?? [];
              stream.forEach((event, i) => { setTimeout(() => this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify(event) })), 50 + i * 50); });
              setTimeout(() => this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "run.ready", ts: new Date().toISOString(), run_id: msg.run_id, data: {} }) })), 100);
            }
            if (msg.type === "run.permission.approve") {
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "run.input", ts: new Date().toISOString(), run_id: msg.run_id, data: { actor: "web", text: "" } }) }));
            }
            if (msg.type === "run.permission.deny") {
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "run.input", ts: new Date().toISOString(), run_id: msg.run_id, data: { actor: "web", text: "" } }) }));
              setTimeout(() => this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "run.exited", ts: new Date().toISOString(), run_id: msg.run_id, data: { exit_code: 1 } }) })), 100);
            }
            if (msg.type === "run.send_input") {
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "run.input", ts: new Date().toISOString(), run_id: msg.run_id, data: { input_id: msg.data?.input_id ?? "i1", actor: "web", text: msg.data?.text ?? "" } }) }));
            }
            if (msg.type === "rpc.run.start") {
              const runId = "run-" + Date.now();
              const threadId = "thr-" + Date.now();
              const hostId = msg.data?.host_id ?? "host-dev";
              const cwd = msg.data?.cwd || "/tmp/web-076-recreated";
              const project = resolveProjectForStart(hostId, msg.data?.project_id ?? "", cwd);
              project.last_active_at = new Date().toISOString();
              (window as unknown as Record<string, unknown>).__e2eLastRunStart = msg.data;
              (DEFAULT_SESSIONS as any[]).unshift({ id: runId, thread_id: threadId, provider_session_id: "ps-" + runId, host_id: hostId, project_id: project.id, tool: msg.data?.tool ?? "opencode", cwd, status: "running", started_at: new Date().toISOString(), last_active_at: new Date().toISOString() });
              THREAD_TITLES[threadId] = baseName(cwd);
              THREAD_MESSAGES[threadId] = [{ id: nextMessageId++, seq: 1, ts: nowIso(), role: "system", kind: "run.started", run_id: runId, text: "run started", data: { tool: msg.data?.tool ?? "opencode", thread_id: threadId } }];
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: new Date().toISOString(), data: { request_id: msg.data?.request_id, ok: true, result: { run_id: runId, thread_id: threadId } } }) }));
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "run.started", ts: new Date().toISOString(), run_id: runId, host_id: hostId, data: { tool: msg.data?.tool ?? "opencode", cwd, project_id: project.id, project: projectDescriptor(project), thread_id: threadId } }) }));
            }
            if (msg.type === "rpc.threads.clear") {
              const threadId = String(msg.data?.thread_id ?? "");
              const w = window as unknown as Record<string, any>;
              const runs = runsForThread(threadId);
              if (runs.length === 0) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: "thread_not_found" } }) }));
              } else if (w.__e2eThreadClearFail) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: String(w.__e2eThreadClearFail) } }) }));
              } else {
                const prev = latestChronologicalRun(threadId);
                for (const r of runs) if (isActiveRunStatus(r.status)) { r.status = "exited"; r.exit_code = 0; r.last_active_at = nowIso(); }
                const runId = "run-cleared-" + Date.now();
                const newRun = {
                  id: runId, thread_id: threadId, host_id: prev?.host_id ?? "host-dev", project_id: prev?.project_id ?? "proj-relay",
                  provider_session_id: "ps-" + runId, tool: prev?.tool ?? "opencode", cwd: prev?.cwd ?? "/tmp",
                  status: "running", started_at: nowIso(), last_active_at: nowIso(),
                };
                (DEFAULT_SESSIONS as any[]).push(newRun);
                appendThreadMessage(threadId, runId, "run.context_cleared", "system", "context cleared", { previous_run_id: prev?.id ?? null, previous_provider_session_id: prev?.provider_session_id ?? null }, 1);
                appendThreadMessage(threadId, runId, "run.started", "system", "run started", { tool: newRun.tool, thread_id: threadId, provider_session_id: newRun.provider_session_id }, 2);
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: true, result: { thread_id: threadId, run_id: runId, provider_session_id: newRun.provider_session_id, previous_run_id: prev?.id ?? null, previous_provider_session_id: prev?.provider_session_id ?? null } } }) }));
              }
            }
            if (msg.type === "rpc.threads.fork") {
              const threadId = String(msg.data?.thread_id ?? "");
              const w = window as unknown as Record<string, any>;
              const runs = runsForThread(threadId);
              if (runs.length === 0) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: "thread_not_found" } }) }));
              } else if (w.__e2eThreadForkFail) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: String(w.__e2eThreadForkFail) } }) }));
              } else {
                const prev = latestChronologicalRun(threadId);
                const newThreadId = "thr-fork-" + Date.now();
                const newRunId = "run-fork-" + Date.now();
                const newRun = {
                  id: newRunId, thread_id: newThreadId, host_id: prev?.host_id ?? "host-dev", project_id: prev?.project_id ?? "proj-relay",
                  provider_session_id: "ps-" + newRunId, tool: prev?.tool ?? "opencode", cwd: prev?.cwd ?? "/tmp",
                  status: "running", started_at: nowIso(), last_active_at: nowIso(),
                };
                (DEFAULT_SESSIONS as any[]).unshift(newRun);
                THREAD_TITLES[newThreadId] = `${THREAD_TITLES[threadId] ?? baseName(prev?.cwd ?? "")} (Fork)`;
                THREAD_MESSAGES[newThreadId] = [{ id: nextMessageId++, seq: 1, ts: nowIso(), role: "system", kind: "run.started", run_id: newRunId, text: "run started", data: { tool: newRun.tool, thread_id: newThreadId, provider_session_id: newRun.provider_session_id } }];
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: true, result: { thread_id: newThreadId, source_thread_id: threadId, run_id: newRunId, provider_session_id: newRun.provider_session_id, handoff_snapshot_id: "hs-" + Date.now(), handoff_snapshot_path: "/tmp/relay-handoffs/snapshot.md" } } }) }));
              }
            }
            if (msg.type === "rpc.provider_sessions.list" || msg.type === "rpc.provider_sessions.search") {
              const w = window as unknown as Record<string, any>;
              if (w.__e2eProviderListFail) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: String(w.__e2eProviderListFail) } }) }));
              } else {
                let rows = providerCandidates();
                if (msg.type === "rpc.provider_sessions.search") {
                  const q = String(msg.data?.query ?? "").trim().toLowerCase();
                  rows = rows.filter((c: any) => `${c.title} ${c.native_session_id} ${c.cwd}`.toLowerCase().includes(q));
                }
                const limit = Number(msg.data?.limit ?? 50);
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: true, result: { provider_sessions: rows.slice(0, limit), truncated: rows.length > limit } } }) }));
              }
            }
            if (msg.type === "rpc.provider_sessions.resume") {
              const w = window as unknown as Record<string, any>;
              const nativeId = String(msg.data?.native_session_id ?? "");
              const candidate = providerCandidates().find((c: any) => c.native_session_id === nativeId);
              if (w.__e2eProviderResumeFail) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: String(w.__e2eProviderResumeFail) } }) }));
              } else if (!candidate) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: "provider_session_not_found" } }) }));
              } else if (!candidate.resumable) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: candidate.unavailable_reason ?? "provider_session_unavailable" } }) }));
              } else if (candidate.bound && candidate.thread_id) {
                const t = summarizeThread(candidate.thread_id);
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: true, result: { thread_id: t.id, provider_session_id: candidate.provider_session_id ?? "ps-bound", run_id: t.active_run_id ?? t.latest_run_id, active_run_id: t.active_run_id ?? t.latest_run_id, latest_run_id: t.latest_run_id, created_thread: false, created_run: false } } }) }));
              } else {
                const projectId = String(msg.data?.project_id ?? "").trim();
                if (!projectId) {
                  this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: "project_id is required" } }) }));
                } else {
                  const project = DEFAULT_PROJECTS.find((p) => p.id === projectId && p.host_id === (msg.data?.host_id ?? "host-dev"));
                  if (!project) {
                    this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: "unknown_project" } }) }));
                  } else if (project.archived_at) {
                    this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: false, error: "archived_project" } }) }));
                  } else {
                    const threadId = "thr-resume-" + Date.now();
                    const runId = "run-resumed-" + Date.now();
                    const psId = "ps-resumed-" + Date.now();
                    (DEFAULT_SESSIONS as any[]).unshift({ id: runId, thread_id: threadId, host_id: msg.data?.host_id ?? "host-dev", project_id: projectId, provider_session_id: psId, tool: "opencode", cwd: candidate.cwd, status: "running", started_at: nowIso(), last_active_at: nowIso() });
                    THREAD_TITLES[threadId] = candidate.title ?? nativeId;
                    THREAD_MESSAGES[threadId] = [{ id: nextMessageId++, seq: 1, ts: nowIso(), role: "system", kind: "run.started", run_id: runId, text: "run started", data: { tool: "opencode", thread_id: threadId, provider_session_id: psId } }];
                    this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: nowIso(), data: { request_id: msg.data?.request_id, ok: true, result: { thread_id: threadId, provider_session_id: psId, run_id: runId, active_run_id: runId, latest_run_id: runId, created_thread: true, created_run: true } } }) }));
                  }
                }
              }
            }
            if (msg.type === "rpc.projects.ensure") {
              const hostId = msg.data?.host_id ?? "host-dev";
              const target = String(msg.data?.path ?? "").trim();
              let project = DEFAULT_PROJECTS.find((p) => p.host_id === hostId && (target === p.root_path || target.startsWith(p.root_path + "/")));
              if (!project) {
                project = {
                  id: "proj-" + Date.now(),
                  host_id: hostId,
                  root_path: target || "/tmp",
                  name: (target || "/tmp").split("/").filter(Boolean).slice(-1)[0] || "project",
                  kind: "folder",
                  git_remote: null,
                  default_branch: null,
                  created_at: new Date().toISOString(),
                  last_active_at: new Date().toISOString(),
                  archived_at: null,
                };
                DEFAULT_PROJECTS.push(project);
              }
              const normalized = normalizeProject(project);
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: new Date().toISOString(), data: { request_id: msg.data?.request_id, ok: true, rpc_type: "rpc.projects.ensure", result: { ...projectDescriptor(normalized), project_id: normalized.id, project: normalized } } }) }));
            }
            if (msg.type === "rpc.projects.rename") {
              const project = DEFAULT_PROJECTS.find((p) => p.id === msg.data?.project_id);
              const name = String(msg.data?.name ?? "").trim();
              if (!project || !name) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: new Date().toISOString(), data: { request_id: msg.data?.request_id, ok: false, rpc_type: "rpc.projects.rename", error: !project ? "unknown project_id" : "name is required" } }) }));
              } else {
                project.name = name;
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: new Date().toISOString(), data: { request_id: msg.data?.request_id, ok: true, rpc_type: "rpc.projects.rename", result: { project: normalizeProject(project) } } }) }));
              }
            }
            if (msg.type === "rpc.projects.archive") {
              const project = DEFAULT_PROJECTS.find((p) => p.id === msg.data?.project_id);
              if (!project) {
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: new Date().toISOString(), data: { request_id: msg.data?.request_id, ok: false, rpc_type: "rpc.projects.archive", error: "unknown project_id" } }) }));
              } else {
                const archived = msg.data?.archived !== false;
                if (archived) { if (!project.archived_at) project.archived_at = new Date().toISOString(); }
                else project.archived_at = null;
                this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: new Date().toISOString(), data: { request_id: msg.data?.request_id, ok: true, rpc_type: "rpc.projects.archive", result: { project: normalizeProject(project) } } }) }));
              }
            }
            if (msg.type === "rpc.host.info") {
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: new Date().toISOString(), data: { request_id: msg.data?.request_id ?? "req", ok: true, result: { tools: [{ tool: "opencode", bin: "opencode", ok: true, models: ["gpt-4o", "claude-3-5-sonnet"], default_model: "gpt-4o" }] } } }) }));
            }
            if (msg.type === "rpc.host.set_default_model") {
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: new Date().toISOString(), data: { request_id: msg.data?.request_id ?? "req", ok: true, rpc_type: "rpc.host.set_default_model", result: { previous_default_model: "gpt-4o", new_default_model: msg.data?.new_default_model ?? "gpt-4o", backup_file: "opencode.json.bak-test", serve_restarted: false, serve_restart_error: null } } }) }));
            }
          } catch { /* ignore */ }
        }

        close() {
          this.readyState = 3;
          if (this._timeoutId) clearTimeout(this._timeoutId);
          this.dispatchEvent(new CloseEvent("close", { code: 1000, reason: "normal", wasClean: true }));
        }
      } as unknown as typeof WebSocket;
      const e2eWin = window as unknown as Record<string, any>;
      e2eWin.__e2eCloseAppSocket = (code: number, reason: string) => {
        const sockets = (e2eWin.__e2eWsSockets ?? []) as any[];
        for (const sock of sockets) {
          try {
            sock.readyState = 3;
            sock.dispatchEvent(new CloseEvent("close", { code, reason, wasClean: false }));
          } catch { /* ignore */ }
        }
      };
      e2eWin.__e2eEmitAppMessage = (payload: unknown) => {
        const sockets = (e2eWin.__e2eWsSockets ?? []) as any[];
        for (const sock of sockets) {
          try {
            sock.dispatchEvent(new MessageEvent("message", { data: JSON.stringify(payload) }));
          } catch { /* ignore */ }
        }
      };

      const pushMode = new URLSearchParams(window.location.search).get("e2e_push") === "1";
      if (pushMode) {
        try {
          Object.defineProperty(Notification, "permission", { get: () => "granted", configurable: true });
        } catch { /* ignore */ }
        let currentSubscription: any = null;
        const calls: any[] = [];
        (window as any).__e2ePushCalls = calls;
        (window as any).__e2ePushSubscribes = [];
        const makeSubscription = () => ({
          endpoint: "https://push.test/e2e-sub",
          keys: {
            p256dh: "BGa4N1PI79lboMR_YrwCiCsgp35DRvedt7opHcf0yM3iOBTSoQYqQLwWxAfRKE6tsDnReWmhsImkhDF_DBdkNSU",
            auth: "EvcWjEgzr4rbvhfi3yds0A",
          },
          toJSON() {
            return { endpoint: this.endpoint, keys: this.keys };
          },
          async unsubscribe() {
            currentSubscription = null;
            return true;
          },
        });
        if (new URLSearchParams(window.location.search).get("e2e_push_existing") === "1") {
          currentSubscription = makeSubscription();
        }
        const registration = {
          pushManager: {
            async getSubscription() {
              return currentSubscription;
            },
            subscribe(options: any) {
              const key = options?.applicationServerKey;
              const keyBytes = key && typeof key.length === "number" ? key.length : 0;
              calls.push({
                userVisibleOnly: options?.userVisibleOnly === true,
                keyType: keyBytes ? "bytes" : typeof key,
                keyLen: keyBytes,
                syncActive: (navigator as any).userActivation?.isActive ?? null,
              });
              currentSubscription = makeSubscription();
              return Promise.resolve(currentSubscription);
            },
          },
        };
        try {
          Object.defineProperty(navigator, "serviceWorker", {
            value: { getRegistration: async () => registration, ready: Promise.resolve(registration) },
            configurable: true,
          });
        } catch {
          try {
            Object.defineProperty(Object.getPrototypeOf(navigator), "serviceWorker", {
              value: { getRegistration: async () => registration, ready: Promise.resolve(registration) },
              configurable: true,
            });
          } catch {
            // ignore
          }
        }
        (window as any).__e2ePushRegistration = registration;
      }

      window.fetch = async function(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
        const url = typeof input === "string" ? input : input instanceof URL ? input.href : (input as Request).url;
        const method = init?.method ?? "GET";
        const path = (() => { try { return new URL(url, "http://localhost").pathname; } catch { return url; } })();
        const headers = init?.headers as Record<string, string> | undefined;
        const bearer = headers?.["Authorization"] ?? "";
        const readBody = async (): Promise<Record<string, any>> => {
          try {
            if (!init?.body || typeof init.body !== "string") return {};
            return JSON.parse(init.body);
          } catch {
            return {};
          }
        };
        const json = (obj: unknown, status = 200, extra: Record<string, string> = {}) =>
          new Response(JSON.stringify(obj), { status, headers: { "Content-Type": "application/json", ...extra } });
        const sessionActive = () => document.cookie.split(";").some((part) => part.trim().startsWith("relay_session="));
        const setSession = () => { document.cookie = "relay_session=mock-session; path=/; SameSite=Lax"; };
        const clearSession = () => { document.cookie = "relay_session=; path=/; SameSite=Lax; max-age=0"; };

        if (path === "/health" && method === "GET") {
          return json({ name: "relay", version: "0.1.0-mock" });
        }
        if (path === "/auth/session" && method === "GET") {
          if (!sessionActive()) return json({ authenticated: false }, 401);
          return json({ authenticated: true, username: "admin", expires_at: new Date(Date.now() + 2592000000).toISOString() });
        }
        if (path === "/auth/login" && method === "POST") {
          const body = await readBody();
          if (body.username === "admin" && body.password === "password") {
            setSession();
            return json({ access_token: MOCK_TOKEN, expires_at: new Date(Date.now() + 2592000000).toISOString() });
          }
          return new Response("invalid credentials", { status: 401, headers: { "Content-Type": "text/plain" } });
        }
        if (path === "/auth/logout" && method === "POST") {
          clearSession();
          return new Response(null, { status: 204 });
        }
        if (path === "/pair/complete" && method === "POST") {
          const body = await readBody();
          if (body.code === "mock-pair-code" || (typeof body.code === "string" && body.code.startsWith("pair-"))) {
            setSession();
            return json({ username: "admin", expires_at: new Date(Date.now() + 2592000000).toISOString() });
          }
          return new Response("invalid or expired pairing code", { status: 401, headers: { "Content-Type": "text/plain" } });
        }
        if (path === "/push/config" && method === "GET") {
          return json({
            enabled: true,
            public_key: "BMjQIp55pdbU8pfCBKyXcZjlmER_mXt5LqNrN1hrXbdBS5EnhIbMu3Au-RV53iIpztzNXkGI56BFB1udQ8Bq_H4",
            subject: "mailto:test@example.com",
          });
        }
        if (!sessionActive() && !bearer.startsWith("Bearer ") && !bearer.startsWith("bearer ")) {
          return new Response("unauthorized", { status: 401, headers: { "Content-Type": "text/plain" } });
        }
        if (path === "/pair/start" && method === "POST") {
          const code = "mock-pair-code";
          return json({
            code,
            url: `${window.location.origin}/#/pair?code=${code}`,
            qr_svg: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" shape-rendering="crispEdges"><rect width="8" height="8" fill="transparent"/><path fill="currentColor" d="M0 0h2v2H0zM3 0h1v1H3zM5 0h3v3H5zM0 3h1v1H0zM2 3h2v2H2zM6 4h2v1H6zM0 5h2v1H0zM3 6h2v2H3zM6 6h2v2H6z"/></svg>',
            expires_at: new Date(Date.now() + 300000).toISOString(),
          });
        }
        if (path === "/push/subscribe" && method === "POST") {
          const body = await readBody();
          const w = window as any;
          w.__e2ePushSubscribes = [...(w.__e2ePushSubscribes || []), body];
          return json({ ok: true });
        }
        if (path === "/push/unsubscribe" && method === "POST") {
          const body = await readBody();
          const w = window as any;
          w.__e2ePushUnsubscribes = [...(w.__e2ePushUnsubscribes || []), body];
          return json({ ok: true, deleted: true });
        }
        if (path === "/hosts" && method === "GET") {
          return json(DEFAULT_HOSTS);
        }
        if (path === "/projects" && method === "GET") {
          const includeArchived = new URL(url, "http://localhost").searchParams.get("include_archived") === "true";
          const projects = DEFAULT_PROJECTS.filter((p) => includeArchived || !p.archived_at).map(normalizeProject);
          return json(projects);
        }
        if (path.startsWith("/sessions")) {
          return json({ error: "not_found" }, 404);
        }
        if ((path === "/threads" || path === "/threads/recent") && method === "GET") {
          return json(listThreads());
        }
        const threadDetailMatch = path.match(/^\/threads\/([^/]+)$/);
        if (threadDetailMatch && method === "GET") {
          const tid = decodeURIComponent(threadDetailMatch[1]);
          if (runsForThread(tid).length === 0) return json({ error: "thread_not_found" }, 404);
          return json(threadDetail(tid));
        }
        const msgMatch = path.match(/^\/threads\/([^/]+)\/messages$/);
        if (msgMatch && method === "GET") {
          const threadId = decodeURIComponent(msgMatch[1]);
          if (runsForThread(threadId).length === 0) return json({ error: "thread_not_found" }, 404);
          const params = new URL(url, "http://localhost").searchParams;
          const limit = Number(params.get("limit") ?? 200);
          const beforeId = params.get("before_id") !== null ? Number(params.get("before_id")) : null;
          const afterId = params.get("after_id") !== null ? Number(params.get("after_id")) : null;
          let rows: any[] = ensureThreadMessages(threadId).slice().sort((a, b) => Number(a.id) - Number(b.id));
          if (seedPerf && threadId === "thr-001" && afterId === null) {
            rows = beforeId !== null ? [] : rows;
          } else {
            if (beforeId !== null) rows = rows.filter((m) => Number(m.id) < beforeId);
            if (afterId !== null) rows = rows.filter((m) => Number(m.id) > afterId);
            rows = rows.slice(-Math.max(0, limit));
          }
          const w = window as unknown as Record<string, any>;
          w.__e2eMessageRequests = [...(w.__e2eMessageRequests || []), String(url)];
          w.__e2ePerf = { ...(w.__e2ePerf || {}), fetchStart: performance.now(), rows: rows.length, before_id: beforeId, limit };
          return json(rows, 200, { "X-E2E-Messages": "1" });
        }
        const threadInputMatch = path.match(/^\/threads\/([^/]+)\/input$/);
        if (threadInputMatch && method === "POST") {
          const threadId = decodeURIComponent(threadInputMatch[1]);
          const body = await readBody();
          const runs = runsForThread(threadId);
          if (runs.length === 0) return json({ error: "unknown_thread" }, 404);
          const w = window as unknown as Record<string, any>;
          const inputId = String(body.input_id ?? "input-" + Date.now());
          const text = String(body.text ?? "");
          const active = runs.find((r) => isActiveRunStatus(r.status));
          if (active) {
            appendThreadMessage(threadId, active.id, "run.input", "user", text, { input_id: inputId, actor: body.actor ?? "web" }, 99);
            setTimeout(() => emitAppEvent({ type: "run.input", ts: nowIso(), run_id: active.id, data: { input_id: inputId, actor: body.actor ?? "web", text_redacted: text } }), 20);
            return json({ thread_id: threadId, run_id: active.id, resumed: false, created_run: false }, 202);
          }
          if (w.__e2eThreadInputResumeFail) {
            return json({ error: "provider_session_resume_failed", message: String(w.__e2eThreadInputResumeFail), thread_id: threadId }, 409);
          }
          const latest = latestChronologicalRun(threadId);
          if (!latest || !latest.provider_session_id) {
            return json({ error: "no_resumable_provider_session", thread_id: threadId }, 409);
          }
          const newRunId = "run-resume-" + Date.now();
          const newRun = {
            id: newRunId, thread_id: threadId, host_id: latest.host_id, project_id: latest.project_id,
            provider_session_id: latest.provider_session_id, tool: latest.tool, cwd: latest.cwd,
            status: "running", started_at: nowIso(), last_active_at: nowIso(),
          };
          (DEFAULT_SESSIONS as any[]).push(newRun);
          appendThreadMessage(threadId, newRunId, "run.started", "system", "run started", { tool: newRun.tool, thread_id: threadId, provider_session_id: newRun.provider_session_id }, 1);
          appendThreadMessage(threadId, newRunId, "run.input", "user", text, { input_id: inputId, actor: body.actor ?? "web" }, 2);
          setTimeout(() => emitAppEvent({ type: "run.input", ts: nowIso(), run_id: newRunId, data: { input_id: inputId, actor: body.actor ?? "web", text_redacted: text } }), 40);
          return json({ thread_id: threadId, run_id: newRunId, resumed: true, created_run: true }, 202);
        }
        return originalFetch(input, init);
      } as typeof fetch;

      window.dispatchEvent(new CustomEvent("e2e-mock-ready"));
    });

    await page.goto("/");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(500);
    await use(page);
    await context.close();
  },
});
