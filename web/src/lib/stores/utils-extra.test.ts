import { describe, expect, it } from "vitest";
import {
  buildProjectGroups,
  codexStructuredEventText,
  connLabel,
  connectionIssueFor,
  connectionIssueLabel,
  statusLabel,
  dataAny,
  formatAbsTime,
  formatRelativeTime,
  isLikelyTuiToolName,
  isRecord,
  looksLikeTuiAnsi,
  renderOutputHtml,
  normalizePermissionActions,
  sessionSummary,
  sessionTitle,
  uid,
  parseHashRoute,
  approvalDeepLink,
  base64UrlToUint8Array,
  pushSubscriptionBody,
  isIosBrowserTab,
  pushEnvironmentState,
  pairingRemainingSeconds,
  formatPairingCountdown,
} from "./utils";
import type { HostInfo, ProjectRow, RunRow, WsEnvelope } from "./types";

function runRow(over: Partial<RunRow> = {}): RunRow {
  return {
    id: "r1",
    host_id: "h1",
    tool: "opencode",
    cwd: "/tmp/proj",
    status: "running",
    started_at: "2026-01-01T00:00:00Z",
    ...over,
  };
}

function env(data: unknown): WsEnvelope {
  return { type: "run.output", ts: "2026-01-01T00:00:00Z", data };
}

describe("uid", () => {
  it("返回非空字符串", () => {
    expect(typeof uid()).toBe("string");
    expect(uid().length).toBeGreaterThan(0);
  });
  it("多次调用唯一", () => {
    const a = uid();
    const b = uid();
    expect(a).not.toBe(b);
  });
});

describe("dataAny", () => {
  it("正常取值", () => {
    expect(dataAny(env({ k: "v" }), "k")).toBe("v");
    expect(dataAny(env({ k: { a: 1 } }), "k")).toEqual({ a: 1 });
  });
  it("缺 key 返回 undefined", () => {
    expect(dataAny(env({ a: 1 }), "missing")).toBeUndefined();
    expect(dataAny(env(null), "k")).toBeUndefined();
  });
});

describe("isRecord", () => {
  it("普通对象返回 true", () => {
    expect(isRecord({})).toBe(true);
    expect(isRecord({ a: 1 })).toBe(true);
  });
  it("null/原始值返回 false", () => {
    expect(isRecord(null)).toBe(false);
    expect(isRecord(undefined)).toBe(false);
    expect(isRecord(42)).toBe(false);
    expect(isRecord("str")).toBe(false);
  });
});

describe("formatRelativeTime", () => {
  it("空/非法返回空串", () => {
    expect(formatRelativeTime("")).toBe("");
    expect(formatRelativeTime(null)).toBe("");
    expect(formatRelativeTime("not-a-time")).toBe("");
  });
  it("5秒前返回刚刚", () => {
    expect(formatRelativeTime(new Date(Date.now() - 5000).toISOString())).toBe("刚刚");
  });
  it("90秒前返回分钟前后缀", () => {
    expect(formatRelativeTime(new Date(Date.now() - 90_000).toISOString())).toMatch(/分钟前$/);
  });
  it("昨天返回天前后缀", () => {
    expect(formatRelativeTime(new Date(Date.now() - 25 * 3600_000).toISOString())).toMatch(/天前$/);
  });
});

describe("formatAbsTime", () => {
  it("合法时间返回非空且不等于原串", () => {
    const out = formatAbsTime("2026-01-01T00:00:00Z");
    expect(out.length).toBeGreaterThan(0);
    expect(out).not.toBe("2026-01-01T00:00:00Z");
  });
  it("非法串原样返回", () => {
    expect(formatAbsTime("not-a-time")).toBe("not-a-time");
  });
});

describe("connLabel", () => {
  it("全映射", () => {
    expect(connLabel("connected")).toBe("已连接");
    expect(connLabel("checking")).toBe("检查中");
    expect(connLabel("connecting")).toBe("连接中");
    expect(connLabel("disconnected")).toBe("未连接");
    expect(connLabel("error")).toBe("错误");
  });
  it("未知串原样", () => {
    expect(connLabel("weird-state")).toBe("weird-state");
  });
});

describe("sessionTitle", () => {
  it("取 cwd 最后一段", () => {
    expect(sessionTitle(runRow({ cwd: "/a/b/proj" }))).toBe("proj");
  });
  it("空 cwd 返回空", () => {
    expect(sessionTitle(runRow({ cwd: "" }))).toBe("");
  });
});

describe("sessionSummary", () => {
  it("短串原样", () => {
    expect(sessionSummary(runRow({ cwd: "/tmp/proj" }))).toBe("/tmp/proj");
  });
  it("超 60 字符截断加省略号", () => {
    const long = `/tmp/${"a".repeat(70)}`;
    const out = sessionSummary(runRow({ cwd: long }));
    expect(out.endsWith("…")).toBe(true);
    expect(out.length).toBe(61);
  });
});

describe("looksLikeTuiAnsi", () => {
  it("空串返回 false", () => {
    expect(looksLikeTuiAnsi("")).toBe(false);
  });
  it("无 ESC 返回 false", () => {
    expect(looksLikeTuiAnsi("plain text")).toBe(false);
  });
  it("含清屏序列返回 true", () => {
    expect(looksLikeTuiAnsi("\x1b[2Jhello")).toBe(true);
  });
});

describe("isLikelyTuiToolName", () => {
  it("codex/gemini 返回 true", () => {
    expect(isLikelyTuiToolName("codex")).toBe(true);
    expect(isLikelyTuiToolName("gemini")).toBe(true);
  });
  it("其他返回 false", () => {
    expect(isLikelyTuiToolName("opencode")).toBe(false);
    expect(isLikelyTuiToolName("")).toBe(false);
  });
});

describe("codexStructuredEventText", () => {
  it("合法 codex/event 返回含标记且换行结尾", () => {
    const raw = JSON.stringify({
      method: "codex/event",
      params: { msg: { type: "agent_message", message: "hello" } },
    });
    const out = codexStructuredEventText(raw);
    expect(out).toContain("[codex:agent_message]");
    expect(out!.endsWith("\n")).toBe(true);
  });
  it("非 JSON 返回 null", () => {
    expect(codexStructuredEventText("not json")).toBeNull();
  });
  it("非法 method 返回 null", () => {
    expect(codexStructuredEventText(JSON.stringify({ method: "other", params: {} }))).toBeNull();
  });
});

describe("renderOutputHtml", () => {
  it("无 match 时转义尖括号", () => {
    const out = renderOutputHtml(["<div>hi</div>"], [], 0);
    expect(out).toContain("&lt;div&gt;");
    expect(out).not.toContain("<div>");
  });
  it("有 match 时含高亮且原文转义", () => {
    const out = renderOutputHtml(["<a>foo</a>"], [{ id: "out-match-r1-0", line: 0, start: 3, end: 6 }], 0);
    expect(out).toContain("<mark");
    expect(out).toContain("&lt;");
  });
});

describe("normalizePermissionActions", () => {
  it("默认 approve/deny 标签中文化", () => {
    const out = normalizePermissionActions([
      { id: "approve", label: "Approve", behavior: "approve" },
      { id: "deny", label: "Deny", behavior: "deny" },
    ]);
    expect(out).toEqual([
      { id: "approve", label: "同意", behavior: "approve" },
      { id: "deny", label: "拒绝", behavior: "deny" },
    ]);
  });
  it("未知 behavior 降级为 custom 且保留自定义标签", () => {
    const out = normalizePermissionActions([{ id: "run_tests", label: "Run tests", behavior: "teleport" }]);
    expect(out).toEqual([{ id: "run_tests", label: "Run tests", behavior: "custom" }]);
  });
  it("缺省 behavior 按 id 推断 abort", () => {
    const out = normalizePermissionActions([{ id: "abort", label: "Abort" }]);
    expect(out[0]).toEqual({ id: "abort", label: "中止运行", behavior: "abort" });
  });
  it("非数组或空项返回空列表", () => {
    expect(normalizePermissionActions(undefined)).toEqual([]);
    expect(normalizePermissionActions([null, { label: "x" }])).toEqual([]);
  });
});


describe("buildProjectGroups", () => {
  const hosts: Record<string, HostInfo> = {
    h1: { id: "h1", name: "Development", online: true },
    h2: { id: "h2", name: "", online: false },
  };
  const label = (host: HostInfo | null, hostId: string) => (host?.name ?? "").trim() || hostId;
  const project = (over: Partial<ProjectRow> = {}): ProjectRow => ({
    id: "p1",
    host_id: "h1",
    root_path: "/work/repo",
    name: "repo",
    kind: "git",
    created_at: "2026-01-01T00:00:00Z",
    last_active_at: "2026-01-01T00:00:00Z",
    archived_at: null,
    ...over,
  });

  it("按显式 project_id 分组并按最近活动降序排序，带 host 标签与 count", () => {
    const projectsById = {
      p1: project({ last_active_at: "2026-01-02T00:00:00Z" }),
      p2: project({ id: "p2", host_id: "h2", name: "other", root_path: "/work/other", archived_at: "2026-01-03T00:00:00Z" }),
    };
    const runs: RunRow[] = [
      runRow({ id: "r1", project_id: "p1", status: "running", last_active_at: "2026-01-02T00:00:00Z" }),
      runRow({ id: "r2", project_id: "p2", host_id: "h2", status: "awaiting_approval", last_active_at: "2026-01-04T00:00:00Z" }),
      runRow({ id: "r3", project_id: "p2", host_id: "h2", status: "exited", last_active_at: "2026-01-01T00:00:00Z" }),
    ];
    const groups = buildProjectGroups(runs, projectsById, hosts, label);
    expect(groups.map((g) => g.project_id)).toEqual(["p2", "p1"]);
    expect(groups[0]?.name).toBe("other");
    expect(groups[0]?.host_label).toBe("h2");
    expect(groups[0]?.archived).toBe(true);
    expect(groups[0]?.counts).toEqual({ running: 0, pending: 1 });
    expect(groups[0]?.sessions.map((r) => r.id)).toEqual(["r2", "r3"]);
    expect(groups[1]?.host_label).toBe("Development");
    expect(groups[1]?.counts).toEqual({ running: 1, pending: 0 });
  });

  it("绝不根据 cwd 字符串猜测项目归属", () => {
    const projectsById = { p1: project({ root_path: "/tmp/proj" }) };
    const runs: RunRow[] = [runRow({ id: "r1", cwd: "/tmp/proj", project_id: undefined })];
    const groups = buildProjectGroups(runs, projectsById, hosts, label);
    expect(groups).toHaveLength(1);
    expect(groups[0]?.project_id).toBe("unassigned:h1");
    expect(groups[0]?.project).toBeNull();
    expect(groups[0]?.name).toBe("未归属项目");
    expect(groups[0]?.host_label).toBe("Development");
  });
});

describe("connectionIssueFor / connectionIssueLabel（P2 close 三态）", () => {
  it("认证失效（4401 / auth_*）", () => {
    expect(connectionIssueFor(4401, "auth_failed")).toBe("auth");
    expect(connectionIssueFor(1000, "auth_expired")).toBe("auth");
    expect(connectionIssueLabel("auth")).toBe("认证失效，请重新登录");
  });

  it("主机离线（4404 / host_offline）", () => {
    expect(connectionIssueFor(4404, "host_offline")).toBe("host_offline");
    expect(connectionIssueFor(1000, "host_offline")).toBe("host_offline");
    expect(connectionIssueLabel("host_offline")).toBe("主机离线，等待重连");
  });

  it("连接受限/慢客户端（4408/4429 与 reason token）", () => {
    expect(connectionIssueFor(4408, "slow_client")).toBe("limited");
    expect(connectionIssueFor(4408, "first_frame_timeout")).toBe("limited");
    expect(connectionIssueFor(4408, "idle_timeout")).toBe("limited");
    expect(connectionIssueFor(4429, "connection_limit")).toBe("limited");
    expect(connectionIssueFor(1000, "rate_limited")).toBe("limited");
    expect(connectionIssueLabel("limited")).toBe("连接受限，稍后重试");
  });

  it("普通关闭无 issue，label 回退未连接", () => {
    expect(connectionIssueFor(1000, "normal")).toBeNull();
    expect(connectionIssueFor(1006, "")).toBeNull();
    expect(connectionIssueLabel(null)).toBe("未连接");
  });

  it("host_offline 运行行 statusLabel 为 offline / 主机离线", () => {
    expect(statusLabel(runRow({ status: "running", host_offline: true }))).toEqual({
      label: "主机离线",
      kind: "done",
      state: "offline",
    });
  });
});

describe("P4 路由/配对/推送 helper", () => {
  it("parseHashRoute 解析首页/配对/深链路由", () => {
    expect(parseHashRoute("")).toEqual({ name: "home" });
    expect(parseHashRoute("#/")).toEqual({ name: "home" });
    expect(parseHashRoute("#/pair?code=abc123")).toEqual({ name: "pair", code: "abc123" });
    expect(parseHashRoute("#/pair")).toEqual({ name: "home" });
    expect(parseHashRoute("#/r/run-003?focus=approval&req=req-001&seq=7")).toEqual({
      name: "run",
      runId: "run-003",
      focus: "approval",
      req: "req-001",
      seq: "7",
    });
    expect(parseHashRoute("#/r/%E0%A4%A")).toEqual({ name: "home" });
    expect(parseHashRoute("#/unknown")).toEqual({ name: "home" });
  });

  it("approvalDeepLink 构造带编码的审批深链", () => {
    expect(approvalDeepLink("https://relay.example.com/", "run-1", "req 1")).toBe(
      "https://relay.example.com/#/r/run-1?focus=approval&req=req%201",
    );
  });

  it("base64UrlToUint8Array 解码无 padding 的 VAPID 公钥", () => {
    expect(Array.from(base64UrlToUint8Array("AQID"))).toEqual([1, 2, 3]);
    expect(Array.from(base64UrlToUint8Array("-_8"))).toEqual([251, 255]);
  });

  it("pushSubscriptionBody 规范化订阅 JSON", () => {
    const body = pushSubscriptionBody({
      toJSON: () => ({
        endpoint: "https://push.test/sub",
        keys: { p256dh: "p", auth: "a" },
      }),
    });
    expect(body).toEqual({ endpoint: "https://push.test/sub", keys: { p256dh: "p", auth: "a" } });
    expect(pushSubscriptionBody({})).toEqual({ endpoint: "", keys: { p256dh: "", auth: "" } });
  });

  it("isIosBrowserTab 区分 iOS 标签页与已安装 HSWA", () => {
    const iphone = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_4 like Mac OS X) AppleWebKit/605.1.15";
    expect(isIosBrowserTab(iphone, false, 5, "iPhone")).toBe(true);
    expect(isIosBrowserTab(iphone, true, 5, "iPhone")).toBe(false);
    expect(isIosBrowserTab("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", false, 5, "MacIntel")).toBe(true);
    expect(isIosBrowserTab("Mozilla/5.0 (X11; Linux x86_64)", false, 0, "Linux x86_64")).toBe(false);
  });

  it("pushEnvironmentState 优先级与状态", () => {
    expect(pushEnvironmentState({ supported: false, enabled: true, iosTab: false })).toBe("unsupported");
    expect(pushEnvironmentState({ supported: true, enabled: false, iosTab: true })).toBe("disabled");
    expect(pushEnvironmentState({ supported: true, enabled: true, iosTab: true })).toBe("install");
    expect(pushEnvironmentState({ supported: true, enabled: true, iosTab: false })).toBe("ready");
  });

  it("配对倒计时格式化与过期", () => {
    const now = Date.parse("2026-12-17T00:00:00Z");
    const expires = "2026-12-17T00:02:05Z";
    expect(pairingRemainingSeconds(expires, now)).toBe(125);
    expect(pairingRemainingSeconds(expires, now + 300_000)).toBe(0);
    expect(pairingRemainingSeconds("not-a-date", now)).toBe(0);
    expect(formatPairingCountdown(125)).toBe("2:05");
    expect(formatPairingCountdown(0)).toBe("0:00");
  });
});
