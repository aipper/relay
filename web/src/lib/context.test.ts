import { describe, expect, it } from "vitest";
import {
  compactionTriggerLabel,
  contextSummaryLine,
  contextSeverity,
  contextUnknownMeta,
  formatCompactTokens,
  formatPercent,
  parseCompactionData,
  parseContextSnapshot,
  resolveThreadContext,
  snapshotPercent,
} from "./context";

const TS = "2026-12-20T12:00:00Z";

describe("context helpers", () => {
  it("parses all four states", () => {
    const report = parseContextSnapshot({
      state: "report",
      captured_at: TS,
      model: "openai/gpt-5",
      used_tokens: 12300,
      window_tokens: 128000,
      auto_compact_at_tokens: 100000,
      categories: [
        { name: "system", tokens: 300 },
        { name: "tools", tokens: 12000, deferred: false },
      ],
      categories_omitted: 2,
    });
    expect(report?.used_tokens).toBe(12300);
    expect(report?.categories).toHaveLength(2);
    expect(report?.categories_omitted).toBe(2);
    expect(parseContextSnapshot({ state: "estimate", captured_at: TS, used_tokens: 12, window_tokens: 100 })?.used_tokens).toBe(12);
    expect(parseContextSnapshot({ state: "percentage", captured_at: TS, percent: 128 })?.percent).toBe(128);
    expect(parseContextSnapshot({ state: "unknown", captured_at: TS, reason: "after_compaction" })?.reason).toBe("after_compaction");
    expect(parseContextSnapshot({ state: "unknown", captured_at: TS, reason: "bogus" })).toBeNull();
    expect(parseContextSnapshot({ state: "report", captured_at: TS, used_tokens: 1 })).toBeNull();
    expect(parseContextSnapshot({ state: "unknown", captured_at: TS, reason: "new_run", used_tokens: 1 })?.used_tokens).toBeUndefined();
  });

  it("formats compact tokens and faithful percentages", () => {
    expect(formatCompactTokens(999)).toBe("999");
    expect(formatCompactTokens(12300)).toBe("12.3k");
    expect(formatCompactTokens(128000)).toBe("128k");
    expect(formatPercent(128)).toBe("128%");
    expect(formatPercent(72.5)).toBe("72.5%");
    expect(formatPercent(128.5)).toBe("128.5%");
    expect(formatPercent(100)).toBe("100%");
  });

  it("derives percent and severity without clamping percentage text", () => {
    const pct = parseContextSnapshot({ state: "percentage", captured_at: TS, percent: 128 });
    expect(snapshotPercent(pct)).toBe(128);
    expect(contextSeverity(128)).toBe("high");
    expect(contextSeverity(81)).toBe("warn");
    expect(contextSeverity(50)).toBe("ok");
    expect(contextSeverity(null)).toBe("unknown");
    const report = parseContextSnapshot({ state: "report", captured_at: TS, used_tokens: 50, window_tokens: 100 });
    expect(snapshotPercent(report)).toBe(50);
    const estimateNoWindow = parseContextSnapshot({ state: "estimate", captured_at: TS, used_tokens: 50 });
    expect(snapshotPercent(estimateNoWindow)).toBeNull();
  });

  it("maps unknown reasons to pending/unknown labels", () => {
    expect(contextUnknownMeta("new_run")).toEqual({ headline: "待上报", detail: "新 Run 尚无上下文数据" });
    expect(contextUnknownMeta("after_compaction").headline).toBe("待上报");
    expect(contextUnknownMeta("after_clear").headline).toBe("待上报");
    expect(contextUnknownMeta("model_changed").headline).toBe("待上报");
    expect(contextUnknownMeta("unsupported").headline).toBe("未知");
    expect(contextUnknownMeta("extraction_failed").headline).toBe("未知");
  });

  it("resolves thread context with compaction/clear invalidation and no old-run leak", () => {
    const base = { ts: TS, role: "system", text: "" };
    const msgs = [
      { ...base, key: "1", kind: "run.context_cleared", run_id: "run-2" },
      { ...base, key: "2", kind: "run.context", run_id: "run-1", data: { state: "percentage", captured_at: TS, percent: 72 } },
      { ...base, key: "3", kind: "run.context", run_id: "run-2", data: { state: "estimate", captured_at: TS, used_tokens: 42 } },
      { ...base, key: "4", kind: "run.context", run_id: "run-2", data: { state: "estimate", captured_at: TS, used_tokens: 84, window_tokens: 100 } },
    ];
    const resolved = resolveThreadContext(msgs, "run-2");
    expect(resolved.snapshot?.used_tokens).toBe(84);
    const afterCompaction = resolveThreadContext(
      [...msgs, { ...base, key: "5", kind: "run.compaction", run_id: "run-2", data: { trigger: "auto" } }],
      "run-2",
    );
    expect(afterCompaction.snapshot?.state).toBe("unknown");
    expect(afterCompaction.snapshot?.reason).toBe("after_compaction");
    expect(afterCompaction.snapshot?.used_tokens).toBeUndefined();
    const clearedOnly = resolveThreadContext(
      [{ ...base, key: "6", kind: "run.context_cleared", run_id: "run-3" }],
      "run-3",
    );
    expect(clearedOnly.snapshot).toBeNull();
    expect(clearedOnly.fallbackReason).toBe("after_clear");
    const oldOnly = resolveThreadContext(
      [{ ...base, key: "7", kind: "run.context", run_id: "run-1", data: { state: "percentage", captured_at: TS, percent: 72 } }],
      "run-9",
    );
    expect(oldOnly.snapshot).toBeNull();
    expect(oldOnly.fallbackReason).toBe("new_run");
  });

  it("summarizes timeline snapshots and compaction payloads", () => {
    expect(contextSummaryLine(parseContextSnapshot({ state: "percentage", captured_at: TS, percent: 128 }))).toBe("128%");
    expect(contextSummaryLine(parseContextSnapshot({ state: "estimate", captured_at: TS, used_tokens: 12300 }))).toBe("估算 · 已用 12.3k");
    expect(contextSummaryLine(parseContextSnapshot({ state: "report", captured_at: TS, used_tokens: 12300, window_tokens: 128000 }))).toBe("已用 12.3k / 128k (9.6%)");
    expect(contextSummaryLine(null, "after_clear")).toBe("待上报 · 已开启新上下文");
    const c = parseCompactionData({ trigger: "provider_command", tokens_before: 100, turns_covered: 2 });
    expect(c).toEqual({ trigger: "provider_command", tokens_before: 100, turns_covered: 2 });
    expect(parseCompactionData({ trigger: "auto", turns_covered: 0 })).toEqual({ trigger: "auto" });
    expect(parseCompactionData({ trigger: "nope" })).toBeNull();
    expect(compactionTriggerLabel("auto")).toBe("自动");
    expect(compactionTriggerLabel("provider_command")).toBe("provider 命令");
    expect(compactionTriggerLabel("relay_command")).toBe("Relay 命令");
  });
});
