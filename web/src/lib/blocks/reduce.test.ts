import { describe, expect, it } from "vitest";
import { reduceToBlocks, reduceToBlocksIncremental } from "./reduce";
import type { ChatMessageLike } from "./types";

let seq = 0;
function m(over: Partial<ChatMessageLike> = {}): ChatMessageLike {
  seq += 1;
  return {
    key: `k${seq}`,
    ts: "2026-01-01T00:00:00Z",
    role: "assistant",
    kind: "chat",
    text: "",
    request_id: null,
    actor: null,
    data: undefined,
    ...over,
  };
}

describe("reduceToBlocks tool_pair", () => {
  it("data.ok 布尔决定 ok 三态", () => {
    const msgs = [
      m({ kind: "tool.call", text: "tool.call bash exec", request_id: "r1", data: { tool: "bash", args: { cmd: "ls" } } }),
      m({ kind: "tool.result", text: "tool.result bash done", request_id: "r1", data: { ok: true, result: "out" } }),
    ];
    const out = reduceToBlocks(msgs, { runTool: "codex", pinnedRequestId: null });
    expect(out).toHaveLength(1);
    const b = out[0]!;
    expect(b.type).toBe("tool_pair");
    if (b.type !== "tool_pair") throw new Error("bad type");
    expect(b.id).toBe("tool:r1");
    expect(b.label).toBe("bash");
    expect(b.ok).toBe(true);
    expect(b.call_json).toContain("ls");
    expect(b.result_json).toContain("out");
  });

  it("data.ok=false 取 error 字段", () => {
    const msgs = [
      m({ kind: "tool.call", text: "tool.call bash exec", request_id: "r2", data: { tool: "bash", args: {} } }),
      m({ kind: "tool.result", text: "tool.result bash fail", request_id: "r2", data: { ok: false, error: "boom" } }),
    ];
    const out = reduceToBlocks(msgs, { runTool: "codex", pinnedRequestId: null });
    expect(out[0]!.type).toBe("tool_pair");
    if (out[0]!.type !== "tool_pair") throw new Error("bad type");
    expect(out[0]!.ok).toBe(false);
    expect(out[0]!.result_json).toContain("boom");
  });

  it("文本 ok=true / ok=false / null", () => {
    const t = (text: string) =>
      reduceToBlocks(
        [
          m({ kind: "tool.call", text: "tool.call x", request_id: "rx" }),
          m({ kind: "tool.result", text, request_id: "rx" }),
        ],
        { runTool: "codex", pinnedRequestId: null },
      )[0]!;
    const a = t("tool.result x ok=true done");
    const b = t("tool.result x ok=false fail");
    const c = t("tool.result x pending");
    if (a.type !== "tool_pair" || b.type !== "tool_pair" || c.type !== "tool_pair") throw new Error("bad type");
    expect(a.ok).toBe(true);
    expect(b.ok).toBe(false);
    expect(c.ok).toBeNull();
  });

  it("unpaired tool.call 落 markdown", () => {
    const msgs = [m({ kind: "tool.call", text: "tool.call lone", request_id: "lone", data: { tool: "x" } })];
    const out = reduceToBlocks(msgs, { runTool: "codex", pinnedRequestId: null });
    expect(out).toHaveLength(1);
    expect(out[0]).toMatchObject({ type: "markdown", kind: "tool.call", text: "tool.call lone" });
  });

  it("request_id 不一致不配对", () => {
    const msgs = [
      m({ kind: "tool.call", text: "tool.call a", request_id: "a" }),
      m({ kind: "tool.result", text: "tool.result b", request_id: "b" }),
    ];
    const out = reduceToBlocks(msgs, { runTool: "codex", pinnedRequestId: null });
    expect(out).toHaveLength(2);
    expect(out[0]!.type).toBe("markdown");
    expect(out[1]!.type).toBe("markdown");
  });
});

describe("reduceToBlocks run.output", () => {
  it("tui 模式过滤非重要输出", () => {
    const msgs = [m({ kind: "run.output", text: "hello world", role: "assistant" })];
    const out = reduceToBlocks(msgs, { runTool: "codex", pinnedRequestId: null, outputMode: "tui" });
    expect(out).toHaveLength(0);
  });

  it("tui 模式保留重要输出", () => {
    const msgs = [m({ kind: "run.output", text: "fatal error boom", role: "assistant" })];
    const out = reduceToBlocks(msgs, { runTool: "codex", pinnedRequestId: null, outputMode: "tui" });
    expect(out).toHaveLength(1);
    expect(out[0]).toMatchObject({ type: "markdown", text: "fatal error boom" });
  });

  it("log / opencode 模式保留非重要输出", () => {
    const msgs = [m({ kind: "run.output", text: "hello world", role: "assistant" })];
    const viaLog = reduceToBlocks(msgs, { runTool: "codex", pinnedRequestId: null, outputMode: "log" });
    const viaOpencode = reduceToBlocks(msgs, { runTool: "opencode", pinnedRequestId: null });
    expect(viaLog).toHaveLength(1);
    expect(viaOpencode).toHaveLength(1);
  });

  it("assistant 连续 run.output 合并", () => {
    const msgs = [
      m({ kind: "run.output", text: "hello ", role: "assistant" }),
      m({ kind: "run.output", text: "world", role: "assistant" }),
    ];
    const out = reduceToBlocks(msgs, { runTool: "opencode", pinnedRequestId: null });
    expect(out).toHaveLength(1);
    expect(out[0]).toMatchObject({ type: "markdown", text: "hello world" });
  });

  it("includeOutputInEvents=false 时事件视图隐藏非重要输出（WEB-061）", () => {
    const msgs = [m({ kind: "run.output", text: "hello world", role: "assistant" })];
    const out = reduceToBlocks(msgs, { runTool: "opencode", pinnedRequestId: null, includeOutputInEvents: false });
    expect(out).toHaveLength(0);
  });

  it("includeOutputInEvents=false 仍保留重要输出", () => {
    const msgs = [m({ kind: "run.output", text: "fatal error boom", role: "assistant" })];
    const out = reduceToBlocks(msgs, { runTool: "opencode", pinnedRequestId: null, includeOutputInEvents: false });
    expect(out).toHaveLength(1);
  });

  it("prompt 形态的重要错误帧不得被 strip 丢弃（F-2）", () => {
    const msgs = [m({ kind: "run.output", role: "system", text: "fatal: relay-run-host unreachable ❯" })];
    const out = reduceToBlocks(msgs, { runTool: "opencode", pinnedRequestId: null, includeOutputInEvents: false });
    expect(out).toHaveLength(1);
    expect(out[0]!.type).toBe("markdown");
  });

  it("混合心跳帧合并不吞真实内容", () => {
    const prompt = "relay-run-abc123 in ~/proj ❯";
    const msgs = [
      m({ kind: "run.output", text: "analysis A\n", role: "assistant" }),
      m({ kind: "run.output", text: `${prompt}\nstatus ok\n`, role: "assistant" }),
      m({ kind: "run.output", text: "analysis B", role: "assistant" }),
    ];
    const out = reduceToBlocks(msgs, { runTool: "opencode", pinnedRequestId: null });
    expect(out).toHaveLength(1);
    const text = out[0]!.type === "markdown" ? out[0]!.text : "";
    expect(text).toContain("analysis A");
    expect(text).toContain("status ok");
    expect(text).toContain("analysis B");
    expect(text).not.toContain("❯");
  });

  it("空闲 prompt run.output 被丢弃（PROB-001/WEB-061）", () => {
    const prompt = "relay-run-abc123 in ~/proj on main ❯";
    const onlyPrompt = reduceToBlocks(
      [m({ kind: "run.output", text: prompt, role: "assistant" })],
      { runTool: "opencode", pinnedRequestId: null },
    );
    expect(onlyPrompt).toHaveLength(0);

    const mixed = reduceToBlocks(
      [m({ kind: "run.output", text: `analysis line\n${prompt}\nmore output`, role: "assistant" })],
      { runTool: "opencode", pinnedRequestId: null },
    );
    expect(mixed).toHaveLength(1);
    expect(mixed[0]).toMatchObject({ type: "markdown", text: "analysis line\nmore output" });
  });

  it("prompt 心跳不污染已合并块", () => {
    const prompt = "relay-run-abc123 in ~/proj ❯";
    const msgs = [
      m({ kind: "run.output", text: "analysis line", role: "assistant" }),
      m({ kind: "run.output", text: prompt, role: "assistant" }),
    ];
    const out = reduceToBlocks(msgs, { runTool: "opencode", pinnedRequestId: null });
    expect(out).toHaveLength(1);
    expect(out[0]).toMatchObject({ type: "markdown", text: "analysis line" });
  });
});

describe("reduceToBlocks pinned + label", () => {
  it("pinned request 的 permission_requested/awaiting_input 被跳过", () => {
    const msgs = [
      m({ kind: "run.permission_requested", text: "perm", request_id: "pin-1" }),
      m({ kind: "run.awaiting_input", text: "await", request_id: "pin-1" }),
      m({ kind: "run.permission_requested", text: "other", request_id: "pin-2" }),
    ];
    const out = reduceToBlocks(msgs, { runTool: "opencode", pinnedRequestId: "pin-1" });
    expect(out).toHaveLength(1);
    expect(out[0]).toMatchObject({ kind: "run.permission_requested", text: "other" });
  });

  it("toolMeta label 提取：文本首词 / data.tool 优先 / 回退 kind", () => {
    const pair = (callText: string, callData: unknown) =>
      reduceToBlocks(
        [
          m({ kind: "tool.call", text: callText, request_id: "rl", data: callData }),
          m({ kind: "tool.result", text: "tool.result mytool ok=true", request_id: "rl", data: { ok: true } }),
        ],
        { runTool: "opencode", pinnedRequestId: null },
      )[0]!;
    const fromText = pair("tool.call mytool arg1 arg2", undefined);
    const fromData = pair("tool.call mytool arg1", { tool: "real-tool" });
    const fallback = pair("weird text", undefined);
    if (fromText.type !== "tool_pair" || fromData.type !== "tool_pair" || fallback.type !== "tool_pair")
      throw new Error("bad type");
    expect(fromText.label).toBe("mytool");
    expect(fromData.label).toBe("real-tool");
    expect(fallback.label).toBe("tool.call");
  });
});

describe("reduceToBlocksIncremental", () => {
  const opts = { runTool: "opencode", pinnedRequestId: null };

  it("流式追加只处理尾部并保持旧块引用", () => {
    const m1 = m({ kind: "run.output", role: "assistant", text: "hello\n" });
    const m2 = m({ kind: "run.output", role: "assistant", text: "world\n" });
    const c1 = reduceToBlocksIncremental(null, [m1], opts);
    const c2 = reduceToBlocksIncremental(c1, [m1, m2], opts);
    expect(c2.blocks).toHaveLength(1);
    expect(c2.blocks[0]).toMatchObject({ type: "markdown", text: "hello\nworld" });
    const m3 = m({ kind: "run.input", role: "user", text: "hi" });
    const c3 = reduceToBlocksIncremental(c2, [m1, m2, m3], opts);
    expect(c3.blocks).toHaveLength(2);
    expect(c3.blocks[0]).toBe(c2.blocks[0]);
    expect(c3.blocks[1]).toMatchObject({ kind: "run.input", text: "hi" });
  });

  it("跨边界 tool.call 与追加的 tool.result 配对", () => {
    const call = m({ kind: "tool.call", text: "tool.call bash ls", request_id: "r1", data: { tool: "bash", args: {} } });
    const res = m({ kind: "tool.result", text: "tool.result bash ok=true", request_id: "r1", data: { ok: true, result: "a" } });
    const c1 = reduceToBlocksIncremental(null, [call], opts);
    expect(c1.blocks).toHaveLength(1);
    expect(c1.blocks[0]).toMatchObject({ type: "markdown", kind: "tool.call" });
    const c2 = reduceToBlocksIncremental(c1, [call, res], opts);
    expect(c2.blocks).toHaveLength(1);
    expect(c2.blocks[0]).toMatchObject({ type: "tool_pair", label: "bash", ok: true });
  });

  it("替换前缀或切换选项时回退全量 reduce", () => {
    const a = m({ kind: "run.input", role: "user", text: "a" });
    const b = m({ kind: "run.input", role: "user", text: "b" });
    const c = m({ kind: "run.input", role: "user", text: "c" });
    const c1 = reduceToBlocksIncremental(null, [a, b], opts);
    expect(c1.blocks).toHaveLength(2);
    const shifted = m({ kind: "run.input", role: "user", text: "b2" });
    const c2 = reduceToBlocksIncremental(c1, [shifted, c], opts);
    expect(c2.blocks).toHaveLength(2);
    expect(c2.blocks[0]).toMatchObject({ text: "b2" });
    expect(c2.blocks[1]).toMatchObject({ text: "c" });
    const stream = m({ kind: "run.output", role: "assistant", text: "stream" });
    const co = reduceToBlocksIncremental(null, [stream], opts);
    expect(co.blocks).toHaveLength(1);
    const cc = reduceToBlocksIncremental(co, [stream], { runTool: "codex", pinnedRequestId: null });
    expect(cc.blocks).toHaveLength(0);
  });
});

describe("reduceToBlocks context events", () => {
  it("保留 run.context / run.compaction 的系统块顺序、run_id 与 data", () => {
    const opts = { runTool: "opencode", pinnedRequestId: null };
    const msgs = [
      m({ kind: "run.context_cleared", role: "system", text: "context cleared", run_id: "run-2", data: { previous_run_id: "run-1" } }),
      m({ kind: "run.context", role: "system", text: "context updated", run_id: "run-2", seq: 2, data: { state: "report", captured_at: "2026-12-20T12:00:00Z", used_tokens: 10, window_tokens: 100 } }),
      m({ kind: "run.compaction", role: "system", text: "context compacted", run_id: "run-2", seq: 3, data: { trigger: "auto", tokens_before: 10 } }),
      m({ kind: "run.context", role: "system", text: "context updated", run_id: "run-2", seq: 4, data: { state: "unknown", captured_at: "2026-12-20T12:00:01Z", reason: "after_compaction" } }),
    ];
    const out = reduceToBlocks(msgs, opts);
    expect(out.map((b) => b.kind)).toEqual(["run.context_cleared", "run.context", "run.compaction", "run.context"]);
    expect(out[1]).toMatchObject({ run_id: "run-2", data: { state: "report", used_tokens: 10, window_tokens: 100 } });
    expect(out[2]).toMatchObject({ run_id: "run-2", data: { trigger: "auto", tokens_before: 10 } });
    expect(out[3]).toMatchObject({ data: { state: "unknown", reason: "after_compaction" } });

    // Incremental append keeps old block refs and appends context snapshots/compaction in arrival order.
    const c1 = reduceToBlocksIncremental(null, msgs.slice(0, 2), opts);
    const c2 = reduceToBlocksIncremental(c1, msgs, opts);
    expect(c2.blocks.map((b) => b.kind)).toEqual(["run.context_cleared", "run.context", "run.compaction", "run.context"]);
    expect(c2.blocks[0]).toBe(c1.blocks[0]);
    expect(c2.blocks[1]).toBe(c1.blocks[1]);
  });
});
