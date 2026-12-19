import type { ChatMessage, ChatMessageApi, HostInfo, ProjectRow, RunRow, ThreadSummary } from "./stores/types";

export type ResumeState = "active" | "resumable" | "unavailable";

export type ThreadRow = RunRow & {
  thread_id: string;
  title?: string | null;
  active_run_id?: string | null;
  latest_run_id?: string | null;
  run_count?: number;
  current_run_id: string;
  thread_created_at: string;
  thread_last_active_at?: string | null;
};

export type ProjectThreadGroup = {
  project_id: string;
  project: ProjectRow | null;
  name: string;
  host_id: string;
  host: HostInfo | null;
  host_label: string;
  online: boolean;
  archived: boolean;
  sessions: ThreadRow[];
  counts: { running: number; pending: number };
  latest_at: string;
};

export function threadRowFromSummary(t: ThreadSummary): ThreadRow {
  const cur = t.current_run ?? null;
  const base: RunRow = cur
    ? { ...cur }
    : {
        id: "",
        host_id: t.host_id,
        project_id: t.project_id,
        tool: "opencode",
        cwd: "",
        status: "exited",
        started_at: t.created_at,
        last_active_at: t.last_active_at ?? t.created_at,
      };
  return {
    ...base,
    id: t.id,
    thread_id: t.id,
    title: t.title,
    project_id: t.project_id ?? base.project_id ?? null,
    host_id: t.host_id || base.host_id,
    active_run_id: t.active_run_id ?? null,
    latest_run_id: t.latest_run_id ?? null,
    run_count: t.run_count ?? (cur ? 1 : 0),
    current_run_id: cur?.id ?? "",
    thread_created_at: t.created_at,
    thread_last_active_at: t.last_active_at ?? null,
    last_active_at: t.last_active_at ?? base.last_active_at ?? base.started_at,
  };
}

export function visibilityForThread(hidden: HostInfo[], row: ThreadRow): ThreadRow {
  const host = hidden.find((h) => h.id === row.host_id);
  if (host && !host.online) return { ...row, host_offline: true };
  return row;
}

export function threadResumeState(thread: ThreadSummary | null | undefined, detailRuns: RunRow[] = []): ResumeState {
  if (!thread) return "unavailable";
  if (thread.active_run_id) return "active";
  const latestId = thread.latest_run_id;
  const latest = latestId ? detailRuns.find((r) => r.id === latestId) : detailRuns[detailRuns.length - 1];
  if (latest?.provider_session_id) return "resumable";
  if (thread.current_run?.provider_session_id) return "resumable";
  return "unavailable";
}

export function hasActiveRun(thread: ThreadSummary | null | undefined): boolean {
  return Boolean(thread?.active_run_id);
}

export function threadIdForRun(threads: ThreadSummary[], runId: string): string {
  for (const t of threads) {
    if (t.active_run_id === runId || t.latest_run_id === runId || t.current_run?.id === runId) return t.id;
  }
  return "";
}

export function threadRowMatches(row: ThreadRow, query: string, hostLabel: string, project: ProjectRow | null): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  const projectText = project ? `${project.name} ${project.root_path} ${project.git_remote ?? ""}` : "";
  return `${row.title ?? ""} ${row.cwd ?? ""} ${row.host_id ?? ""} ${hostLabel} ${projectText} ${row.tool ?? ""}`.toLowerCase().includes(q);
}

export function buildThreadProjectGroups(
  rows: ThreadRow[],
  projectsById: Record<string, ProjectRow>,
  hostsById: Record<string, HostInfo>,
  hostLabel: (host: HostInfo | null, hostId: string) => string,
): ProjectThreadGroup[] {
  const groups = new Map<string, ProjectThreadGroup>();
  for (const row of rows) {
    const projectId = (row.project_id ?? "").trim();
    const project = projectId ? projectsById[projectId] ?? null : null;
    const key = projectId || `unassigned:${row.host_id}`;
    const hostId = project?.host_id || row.host_id;
    const host = hostsById[hostId] ?? null;
    let group = groups.get(key);
    if (!group) {
      group = {
        project_id: key,
        project,
        name: project ? (project.name || project.root_path || project.id) : "未归属项目",
        host_id: hostId,
        host,
        host_label: hostLabel(host, hostId),
        online: Boolean(host?.online),
        archived: Boolean(project?.archived_at),
        sessions: [],
        counts: { running: 0, pending: 0 },
        latest_at: project?.last_active_at ?? project?.created_at ?? "",
      };
      groups.set(key, group);
    }
    group.sessions.push(row);
    const ts = row.last_active_at ?? row.started_at ?? "";
    if (ts > group.latest_at) group.latest_at = ts;
    const status = row.host_offline ? "exited" : row.status;
    if (status === "running") group.counts.running += 1;
    if (status === "awaiting_approval" || status === "awaiting_input") group.counts.pending += 1;
  }
  const result = Array.from(groups.values());
  for (const group of result) {
    group.sessions.sort((a, b) => {
      const ta = `${a.last_active_at ?? a.started_at ?? ""}`;
      const tb = `${b.last_active_at ?? b.started_at ?? ""}`;
      const cmp = tb.localeCompare(ta);
      return cmp !== 0 ? cmp : a.thread_id.localeCompare(b.thread_id);
    });
  }
  result.sort((a, b) => {
    if (a.latest_at !== b.latest_at) return a.latest_at < b.latest_at ? 1 : -1;
    const byName = a.name.localeCompare(b.name);
    if (byName !== 0) return byName;
    return a.project_id.localeCompare(b.project_id);
  });
  return result;
}

export function normalizeThreadMessage(m: ChatMessageApi & { run_id?: string | null }, fallbackRunId = ""): ChatMessage {
  return {
    key: String(m.id),
    api_id: typeof m.id === "number" ? m.id : undefined,
    ts: m.ts,
    role: m.role === "assistant" || m.role === "user" ? m.role : "system",
    kind: m.kind,
    actor: m.actor,
    request_id: m.request_id,
    run_id: m.run_id ?? fallbackRunId ?? null,
    seq: typeof m.seq === "number" ? m.seq : null,
    text: m.text,
    data: m.data,
  };
}

export function providerSessionReason(code?: string | null): string {
  switch ((code ?? "").trim()) {
    case "not_found": return "Provider 会话不存在";
    case "provider_unavailable": return "Provider 当前不可用";
    case "unsupported_locator": return "该会话定位方式不支持恢复";
    case "unreadable_locator": return "会话记录不可读";
    case "archived_project": return "所属项目已归档";
    default: return code ? `不可恢复（${code}）` : "不可恢复";
  }
}

export function providerSessionDisplayTitle(c: { title?: string | null; native_session_id: string }): string {
  const title = (c.title ?? "").trim();
  return title || c.native_session_id;
}

export function canResumeProviderSession(
  c: { bound?: boolean; unbound?: boolean; resumable?: boolean; unavailable_reason?: string | null; archived?: boolean } | null | undefined,
  projectId: string,
): { ok: boolean; reason: string } {
  if (!c) return { ok: false, reason: "请选择会话" };
  if (!c.resumable) return { ok: false, reason: providerSessionReason(c.unavailable_reason) };
  if (c.archived) return { ok: false, reason: "所属项目已归档" };
  if (c.bound === false || c.unbound) {
    if (!projectId.trim()) return { ok: false, reason: "请选择项目" };
  }
  return { ok: true, reason: "" };
}
