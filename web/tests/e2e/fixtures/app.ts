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
        "run-001": [{ type: "run.output", ts: new Date(Date.now() - 20_000).toISOString(), run_id: "run-001", seq: 10, data: { text: "[mock] real-time update from WebSocket\n" } }],
        "run-003": [{ type: "run.permission_requested", ts: new Date(Date.now() - 5_000).toISOString(), run_id: "run-003", data: { request_id: "req-001", reason: "tool", op_tool: "fs.write", op_args_summary: '{"path":"/etc/passwd"}', op_args: { path: "/etc/passwd", mode: "append" }, approve_text: "同意", deny_text: "拒绝", prompt: "Tool fs.write wants to write to /etc/passwd. Allow?" } }],
      };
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
              const hostId = msg.data?.host_id ?? "host-dev";
              const cwd = msg.data?.cwd || "/tmp/web-076-recreated";
              const project = resolveProjectForStart(hostId, msg.data?.project_id ?? "", cwd);
              project.last_active_at = new Date().toISOString();
              (window as unknown as Record<string, unknown>).__e2eLastRunStart = msg.data;
              DEFAULT_SESSIONS.unshift({ id: runId, host_id: hostId, project_id: project.id, tool: msg.data?.tool ?? "opencode", cwd, status: "running", started_at: new Date().toISOString(), last_active_at: new Date().toISOString() });
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "rpc.response", ts: new Date().toISOString(), data: { request_id: msg.data?.request_id, ok: true, result: { run_id: runId } } }) }));
              this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "run.started", ts: new Date().toISOString(), run_id: runId, host_id: hostId, data: { tool: msg.data?.tool ?? "opencode", cwd, project_id: project.id, project: projectDescriptor(project) } }) }));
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
        if (path.startsWith("/sessions/recent") && method === "GET") {
          return json(DEFAULT_SESSIONS);
        }
        if (path === "/sessions" && method === "GET") {
          return json(DEFAULT_SESSIONS);
        }
        const msgMatch = path.match(/^\/sessions\/([^/]+)\/messages$/);
        if (msgMatch && method === "GET") {
          const runId = msgMatch[1];
          const params = new URL(url, "http://localhost").searchParams;
          const limit = Number(params.get("limit") ?? 200);
          const beforeId = params.get("before_id") !== null ? Number(params.get("before_id")) : null;
          const afterSeq = params.get("after_seq") !== null ? Number(params.get("after_seq")) : null;
          let rows: any[] = DEFAULT_MESSAGES;
          if (seedPerf && runId === "run-001") {
            rows = beforeId !== null ? [] : PERF_MESSAGES;
          } else if (seedPaged && runId === "run-001") {
            let filtered = PAGED_MESSAGES;
            if (beforeId !== null) filtered = filtered.filter((m) => m.id < beforeId);
            if (afterSeq !== null) filtered = filtered.filter((m) => m.seq > afterSeq);
            rows = filtered.slice(-Math.max(0, limit));
          }
          const w = window as unknown as Record<string, any>;
          w.__e2eMessageRequests = [...(w.__e2eMessageRequests || []), String(url)];
          w.__e2ePerf = { ...(w.__e2ePerf || {}), fetchStart: performance.now(), rows: rows.length, before_id: beforeId, limit };
          return json(rows, 200, { "X-E2E-Messages": "1" });
        }
        const inputMatch = path.match(/^\/runs\/([^/]+)\/input$/);
        if (inputMatch && method === "POST") {
          const gone = (window as unknown as Record<string, unknown>).__e2eInputGone as Record<string, string> | null;
          const reason = inputMatch[1] ? gone?.[inputMatch[1]] : undefined;
          if (reason === "unknown_run" || reason === "stale_run") {
            return json({ reason, run_id: inputMatch[1], status: "stale" }, 410);
          }
          return new Response(null, { status: 204 });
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
