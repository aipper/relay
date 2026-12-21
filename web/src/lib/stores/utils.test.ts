import { describe, expect, it, vi, afterEach } from "vitest";
import {
  applyTerminalEdits,
  basename,
  compareTsDesc,
  computeOutputMatches,
  dataBool,
  dataString,
  inferDefaultApiBaseUrl,
  isProbablyInsecureUrl,
  parseHostToolStatuses,
  sanitizeTerminalOutput,
  isRunError,
  runErrorSummary,
  statusLabel,
  truncateCharsTail,
  toWsBase,
  truncateHead,
  truncateTail,
  normalizeSessionTodos,
  todoStatusState,
  todoStatusLabel,
  sessionTodoProgress,
  extractTodoSuggestions,
} from "./utils";
import type { RunRow, WsEnvelope } from "./types";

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

describe("truncateTail", () => {
  it("短串原样返回", () => {
    expect(truncateTail("abc", 10)).toBe("abc");
  });
  it("超长保留尾部", () => {
    expect(truncateTail("abcdef", 3)).toBe("def");
  });
});

describe("truncateHead", () => {
  it("超长保留尾部元素（消息截断上限语义）", () => {
    expect(truncateHead([1, 2, 3, 4, 5], 3)).toEqual([3, 4, 5]);
  });
  it("未超限返回原数组", () => {
    const a = [1, 2];
    expect(truncateHead(a, 5)).toBe(a);
  });
});

describe("sanitizeTerminalOutput", () => {
  it("纯文本原样返回", () => {
    expect(sanitizeTerminalOutput("hello")).toBe("hello");
  });
  it("剥离 ANSI SGR 序列", () => {
    expect(sanitizeTerminalOutput("\x1b[31mred\x1b[0m")).toBe("red");
  });
});

describe("applyTerminalEdits", () => {
  it("无控制字符直接追加", () => {
    expect(applyTerminalEdits("ab", "cd")).toBe("abcd");
  });
  it("\\r 回到行首覆盖", () => {
    expect(applyTerminalEdits("hello", "\rbye")).toBe("bye");
  });
});

describe("toWsBase", () => {
  it("http→ws 且去尾斜杠", () => {
    expect(toWsBase("http://127.0.0.1:8787/")).toBe("ws://127.0.0.1:8787");
  });
  it("https→wss", () => {
    expect(toWsBase("https://example.com")).toBe("wss://example.com");
  });
});

describe("isProbablyInsecureUrl", () => {
  it("公网 http 判为不安全", () => {
    expect(isProbablyInsecureUrl("http://example.com")).toBe(true);
  });
  it("本地回环不判不安全", () => {
    expect(isProbablyInsecureUrl("http://127.0.0.1:8787")).toBe(false);
    expect(isProbablyInsecureUrl("http://localhost:8787")).toBe(false);
  });
  it("https 不判不安全", () => {
    expect(isProbablyInsecureUrl("https://example.com")).toBe(false);
  });
});

describe("dataString / dataBool", () => {
  it("data 非 record 返回 undefined", () => {
    expect(dataString(env(null), "text")).toBeUndefined();
    expect(dataBool(env("str"), "ok")).toBeUndefined();
  });
  it("类型不匹配返回 undefined", () => {
    expect(dataString(env({ text: 1 }), "text")).toBeUndefined();
    expect(dataBool(env({ ok: "yes" }), "ok")).toBeUndefined();
  });
  it("正常取值", () => {
    expect(dataString(env({ text: "hi" }), "text")).toBe("hi");
    expect(dataBool(env({ ok: true }), "ok")).toBe(true);
  });
});

describe("parseHostToolStatuses", () => {
  it("非数组返回空", () => {
    expect(parseHostToolStatuses(null)).toEqual([]);
  });
  it("过滤无 tool 项并清洗 models", () => {
    const out = parseHostToolStatuses([
      { tool: "opencode", ok: true, models: ["m1", " ", 1] },
      { ok: true },
    ]);
    expect(out).toHaveLength(1);
    expect(out[0]!.tool).toBe("opencode");
    expect(out[0]!.models).toEqual(["m1"]);
  });
});

describe("compareTsDesc", () => {
  it("新时间排前（返回正数当 a 更旧）", () => {
    expect(compareTsDesc("2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z")).toBeGreaterThan(0);
    expect(compareTsDesc("2026-01-02T00:00:00Z", "2026-01-01T00:00:00Z")).toBeLessThan(0);
  });
});

describe("basename", () => {
  it("取最后一段", () => {
    expect(basename("/a/b/proj")).toBe("proj");
  });
  it("空/点/根返回空", () => {
    expect(basename("")).toBe("");
    expect(basename(".")).toBe("");
    expect(basename("/")).toBe("");
  });
});

describe("statusLabel", () => {
  it("running→运行中", () => {
    expect(statusLabel(runRow({ status: "running" }))).toEqual({ label: "运行中", kind: "running", state: "running" });
  });
  it("exited 非零→错误", () => {
    expect(statusLabel(runRow({ status: "exited", exit_code: 1 }))).toEqual({ label: "错误", kind: "error", state: "error" });
  });
  it("awaiting_approval prompt 原因→等待输入", () => {
    expect(statusLabel(runRow({ status: "awaiting_approval", pending_reason: "prompt" }))).toEqual({
      label: "等待输入",
      kind: "warning",
      state: "awaiting_input",
    });
  });
  it("awaiting_approval→待审批", () => {
    expect(statusLabel(runRow({ status: "awaiting_approval" }))).toEqual({
      label: "待审批",
      kind: "warning",
      state: "awaiting_approval",
    });
  });
  it("exited 0→已结束", () => {
    expect(statusLabel(runRow({ status: "exited", exit_code: 0 }))).toEqual({ label: "已结束", kind: "done", state: "ended" });
  });
  it("tool.result ok=false 即使 exit_code=0 也判错误", () => {
    expect(statusLabel(runRow({ status: "exited", exit_code: 0, has_tool_error: true }))).toEqual({
      label: "错误",
      kind: "error",
      state: "error",
    });
  });
  it("运行中出现 tool.result ok=false 立即显示错误态", () => {
    expect(statusLabel(runRow({ status: "running", has_tool_error: true }))).toEqual({
      label: "错误",
      kind: "error",
      state: "error",
    });
  });
});

describe("runErrorSummary / isRunError", () => {
  it("非错误运行返回 null", () => {
    expect(isRunError(runRow({ status: "exited", exit_code: 0 }))).toBe(false);
    expect(runErrorSummary(runRow({ status: "exited", exit_code: 0 }))).toBeNull();
  });
  it("exit_code 非零返回 exitCode 与 stderr 摘要", () => {
    expect(runErrorSummary(runRow({ status: "exited", exit_code: 2, last_stderr: "boom\n" }))).toEqual({
      exitCode: 2,
      stderr: "boom",
      truncated: false,
      hasToolError: false,
    });
  });
  it("tool error 无 stderr 时返回空 stderr 与 hasToolError", () => {
    expect(runErrorSummary(runRow({ status: "exited", exit_code: 0, has_tool_error: true }))).toEqual({
      exitCode: 0,
      stderr: "",
      truncated: false,
      hasToolError: true,
    });
  });
  it("stderr 截断为最后 200 个字符并标记 truncated", () => {
    const raw = "start-" + "é".repeat(220) + "-end";
    const summary = runErrorSummary(runRow({ status: "exited", exit_code: 1, last_stderr: raw }));
    expect(summary).not.toBeNull();
    expect(Array.from(summary!.stderr)).toHaveLength(200);
    expect(summary!.stderr.endsWith("-end")).toBe(true);
    expect(summary!.truncated).toBe(true);
    expect(summary!.stderr).toBe(truncateCharsTail(raw, 200));
  });
});

describe("computeOutputMatches", () => {
  it("空查询返回空", () => {
    expect(computeOutputMatches(["abc"], "  ", "r1")).toEqual([]);
  });
  it("大小写不敏感多处命中", () => {
    const ms = computeOutputMatches(["Foo foo", "bar"], "foo", "r1");
    expect(ms).toHaveLength(2);
    expect(ms[0]).toMatchObject({ line: 0, start: 0, end: 3 });
    expect(ms[1]).toMatchObject({ line: 0, start: 4, end: 7 });
  });
});

describe("inferDefaultApiBaseUrl", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("默认返回页面 origin（任意端口，如 :28080）", () => {
    vi.stubGlobal("window", { location: { origin: "http://192.168.1.10:28080" } });
    expect(inferDefaultApiBaseUrl()).toBe("http://192.168.1.10:28080");
  });

  it("在 :8787 页面也返回同源 origin", () => {
    vi.stubGlobal("window", { location: { origin: "http://127.0.0.1:8787" } });
    expect(inferDefaultApiBaseUrl()).toBe("http://127.0.0.1:8787");
  });

  it("https 页面返回 https origin（wss 由 toWsBase 推导）", () => {
    vi.stubGlobal("window", { location: { origin: "https://example.com" } });
    expect(inferDefaultApiBaseUrl()).toBe("https://example.com");
    expect(toWsBase(inferDefaultApiBaseUrl())).toBe("wss://example.com");
  });

  it("ws 推导跟随同源（http→ws）", () => {
    vi.stubGlobal("window", { location: { origin: "http://192.168.1.10:28080" } });
    expect(toWsBase(inferDefaultApiBaseUrl())).toBe("ws://192.168.1.10:28080");
  });

  it("不读写 localStorage：已自定义的 relay.baseUrl/relay.useCustomServer 不被覆盖", () => {
    const getItem = vi.fn();
    const setItem = vi.fn();
    vi.stubGlobal("window", { location: { origin: "http://10.0.0.5:28080" } });
    vi.stubGlobal("localStorage", { getItem, setItem, removeItem: vi.fn(), clear: vi.fn() });
    expect(inferDefaultApiBaseUrl()).toBe("http://10.0.0.5:28080");
    expect(getItem).not.toHaveBeenCalled();
    expect(setItem).not.toHaveBeenCalled();
  });
});

describe("structured session todo helpers (WEB-074)", () => {
  it("normalizeSessionTodos 非数组返回 null，数组清洗并保留 structured-empty", () => {
    expect(normalizeSessionTodos(null)).toBeNull();
    expect(normalizeSessionTodos({})).toBeNull();
    expect(normalizeSessionTodos([])).toEqual([]);
    expect(normalizeSessionTodos([
      { content: "  任务一 ", status: "COMPLETED", priority: "high" },
      { content: "   ", status: "pending", priority: "low" },
      { content: "任务二", status: "", priority: 3 },
    ])).toEqual([
      { content: "任务一", status: "completed", priority: "high" },
      { content: "任务二", status: "pending", priority: "medium" },
    ]);
    const long = normalizeSessionTodos([{ content: "x".repeat(600), status: "pending", priority: "low" }]);
    expect(Array.from(long![0]!.content)).toHaveLength(500);
  });

  it("状态映射与进度计数", () => {
    expect(todoStatusState("completed")).toBe("completed");
    expect(todoStatusState("in_progress")).toBe("in_progress");
    expect(todoStatusState("cancelled")).toBe("cancelled");
    expect(todoStatusState("weird")).toBe("pending");
    expect(todoStatusLabel("completed")).toBe("已完成");
    expect(todoStatusLabel("in_progress")).toBe("进行中");
    expect(todoStatusLabel("pending")).toBe("待办");
    expect(sessionTodoProgress([
      { content: "a", status: "completed" },
      { content: "b", status: "in_progress" },
      { content: "c", status: "completed" },
    ])).toEqual({ completed: 2, total: 3 });
  });

  it("extractTodoSuggestions 解析 TODO: 与 - [ ] 并去重限 10 条", () => {
    const text = [
      "前言",
      "TODO: 补充测试",
      "- [ ] 更新文档",
      "* [ ] 更新文档",
      "TODO： 发布",
      "- [x] 已完成项不计入",
      "  TODO: 补充测试",
      "普通行 TODO: 不在行首不算",
    ].join("\n");
    expect(extractTodoSuggestions(text)).toEqual(["补充测试", "更新文档", "发布"]);
    expect(extractTodoSuggestions("")).toEqual([]);
    const many = Array.from({ length: 15 }, (_, i) => `- [ ] task ${i}`).join("\n");
    expect(extractTodoSuggestions(many)).toHaveLength(10);
  });
});
