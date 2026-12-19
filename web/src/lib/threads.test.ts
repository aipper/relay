import { describe, expect, it } from "vitest";
import {
  buildThreadProjectGroups, canResumeProviderSession, hasActiveRun, normalizeThreadMessage,
  providerSessionDisplayTitle, providerSessionReason, threadIdForRun, threadResumeState, threadRowFromSummary,
} from "./threads";
import type { HostInfo, ProjectRow, ThreadSummary } from "./stores/types";

const projects: Record<string, ProjectRow> = {
  p1: { id: "p1", host_id: "h1", root_path: "/repo", name: "repo", kind: "git", created_at: "2026-01-01T00:00:00Z" },
};
const hosts: Record<string, HostInfo> = { h1: { id: "h1", name: "Dev", online: true } };
const mk = (id: string, active: string | null, ps?: string | null): ThreadSummary => ({
  id, project_id: "p1", host_id: "h1", title: id, created_at: "2026-01-01T00:00:00Z",
  last_active_at: "2026-01-02T00:00:00Z", active_run_id: active,
  latest_run_id: active ?? "r-old", run_count: 1,
  current_run: {
    id: active ?? "r-old", host_id: "h1", project_id: "p1", tool: "opencode", cwd: "/repo",
    status: active ? "running" : "exited", started_at: "2026-01-02T00:00:00Z",
    last_active_at: "2026-01-02T00:00:00Z", provider_session_id: ps ?? null,
  },
});

describe("thread model helpers", () => {
  it("maps thread summary to one row and deduplicates runs via thread id", () => {
    const t = mk("thr_1", "r1");
    const row = threadRowFromSummary(t);
    expect(row.id).toBe("thr_1");
    expect(row.current_run_id).toBe("r1");
    expect(row.status).toBe("running");
    expect(threadIdForRun([t], "r1")).toBe("thr_1");
  });

  it("groups threads by project and counts only latest thread state", () => {
    const rows = [threadRowFromSummary(mk("thr_b", "r2")), threadRowFromSummary(mk("thr_a", null, "ps_a"))];
    const groups = buildThreadProjectGroups(rows, projects, hosts, () => "Dev");
    expect(groups).toHaveLength(1);
    expect(groups[0]!.sessions.map((r) => r.id)).toEqual(["thr_a", "thr_b"]);
    expect(groups[0]!.counts.running).toBe(1);
  });

  it("derives resume state from active run and latest provider session", () => {
    expect(threadResumeState(mk("t1", "r1"))).toBe("active");
    expect(hasActiveRun(mk("t1", "r1"))).toBe(true);
    expect(threadResumeState(mk("t2", null, "ps_1"))).toBe("resumable");
    expect(threadResumeState(mk("t3", null, null))).toBe("unavailable");
  });

  it("normalizes thread messages keeping run and global id cursor", () => {
    const m = normalizeThreadMessage({ id: 42, ts: "2026-01-01T00:00:00Z", role: "user", kind: "run.input", text: "hi" }, "run-9");
    expect(m.api_id).toBe(42);
    expect(m.run_id).toBe("run-9");
    expect(m.key).toBe("42");
  });

  it("validates provider session resume and projects explicit requirement", () => {
    expect(canResumeProviderSession(null, "")).toEqual({ ok: false, reason: "请选择会话" });
    expect(canResumeProviderSession({ bound: false, unbound: true, resumable: true }, "")).toEqual({ ok: false, reason: "请选择项目" });
    expect(canResumeProviderSession({ bound: true, resumable: true }, "")).toEqual({ ok: true, reason: "" });
    expect(canResumeProviderSession({ bound: false, unbound: true, resumable: false, unavailable_reason: "not_found" }, "p1").ok).toBe(false);
    expect(providerSessionReason("not_found")).toContain("不存在");
    expect(providerSessionDisplayTitle({ native_session_id: "ses_1", title: "" })).toBe("ses_1");
  });
});
