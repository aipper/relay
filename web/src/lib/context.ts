import type { ChatMessageLike } from "./blocks/types";

export type ContextState = "report" | "estimate" | "percentage" | "unknown";
export type ContextUnknownReason =
  | "unsupported"
  | "extraction_failed"
  | "model_changed"
  | "after_compaction"
  | "after_clear"
  | "new_run";

export type ContextCategory = {
  name: string;
  tokens: number;
  deferred?: boolean;
};

export type ContextSnapshot = {
  state: ContextState;
  captured_at: string;
  model?: string;
  used_tokens?: number;
  window_tokens?: number;
  auto_compact_at_tokens?: number;
  categories?: ContextCategory[];
  categories_omitted?: number;
  percent?: number;
  reason?: ContextUnknownReason;
};

export type CompactionTrigger = "auto" | "provider_command" | "relay_command";

export type CompactionData = {
  trigger: CompactionTrigger;
  tokens_before?: number;
  tokens_after?: number;
  turns_covered?: number;
};

const UNKNOWN_REASONS: readonly ContextUnknownReason[] = [
  "unsupported",
  "extraction_failed",
  "model_changed",
  "after_compaction",
  "after_clear",
  "new_run",
];

const COMPACTION_TRIGGERS: readonly CompactionTrigger[] = ["auto", "provider_command", "relay_command"];

function isRecord(v: unknown): v is Record<string, unknown> {
  return Boolean(v) && typeof v === "object" && !Array.isArray(v);
}

function isNonNegInt(v: unknown): v is number {
  return typeof v === "number" && Number.isInteger(v) && v >= 0;
}

function isPosInt(v: unknown): v is number {
  return typeof v === "number" && Number.isInteger(v) && v > 0;
}

function isNonNegFinite(v: unknown): v is number {
  return typeof v === "number" && Number.isFinite(v) && v >= 0;
}

export function parseContextSnapshot(data: unknown): ContextSnapshot | null {
  if (!isRecord(data)) return null;
  const state = data["state"];
  if (state !== "report" && state !== "estimate" && state !== "percentage" && state !== "unknown") return null;
  const captured_at = typeof data["captured_at"] === "string" ? data["captured_at"] : "";
  if (!captured_at) return null;
  const model = typeof data["model"] === "string" ? data["model"] : undefined;
  if (state === "report") {
    if (!isNonNegInt(data["used_tokens"]) || !isPosInt(data["window_tokens"])) return null;
    const snap: ContextSnapshot = {
      state,
      captured_at,
      model,
      used_tokens: data["used_tokens"],
      window_tokens: data["window_tokens"],
    };
    if (isNonNegInt(data["auto_compact_at_tokens"])) snap.auto_compact_at_tokens = data["auto_compact_at_tokens"];
    if (Array.isArray(data["categories"])) {
      snap.categories = data["categories"]
        .filter(isRecord)
        .filter((c) => typeof c["name"] === "string" && c["name"].length > 0 && isNonNegInt(c["tokens"]))
        .map((c) => ({
          name: c["name"] as string,
          tokens: c["tokens"] as number,
          ...(typeof c["deferred"] === "boolean" ? { deferred: c["deferred"] as boolean } : {}),
        }));
    }
    if (isNonNegInt(data["categories_omitted"]) && data["categories_omitted"] > 0) {
      snap.categories_omitted = data["categories_omitted"];
    }
    return snap;
  }
  if (state === "estimate") {
    if (!isNonNegInt(data["used_tokens"])) return null;
    if (data["window_tokens"] !== undefined && !isPosInt(data["window_tokens"])) return null;
    const snap: ContextSnapshot = {
      state,
      captured_at,
      model,
      used_tokens: data["used_tokens"],
    };
    if (isPosInt(data["window_tokens"])) snap.window_tokens = data["window_tokens"];
    return snap;
  }
  if (state === "percentage") {
    if (!isNonNegFinite(data["percent"])) return null;
    return { state, captured_at, model, percent: data["percent"] };
  }
  const reason = data["reason"];
  if (typeof reason !== "string" || !UNKNOWN_REASONS.includes(reason as ContextUnknownReason)) return null;
  return { state: "unknown", captured_at, model, reason: reason as ContextUnknownReason };
}

export function parseCompactionData(data: unknown): CompactionData | null {
  if (!isRecord(data)) return null;
  const trigger = data["trigger"];
  if (typeof trigger !== "string" || !COMPACTION_TRIGGERS.includes(trigger as CompactionTrigger)) return null;
  const out: CompactionData = { trigger: trigger as CompactionTrigger };
  if (isNonNegInt(data["tokens_before"])) out.tokens_before = data["tokens_before"];
  if (isNonNegInt(data["tokens_after"])) out.tokens_after = data["tokens_after"];
  if (isPosInt(data["turns_covered"])) out.turns_covered = data["turns_covered"];
  return out;
}

export function formatCompactTokens(n: number): string {
  if (!Number.isFinite(n) || n < 0) return "—";
  if (n < 1000) return String(Math.round(n));
  const units: Array<[number, string]> = [
    [1_000_000_000_000, "T"],
    [1_000_000_000, "B"],
    [1_000_000, "M"],
    [1_000, "k"],
  ];
  for (const [unit, suffix] of units) {
    if (n >= unit) {
      const v = n / unit;
      const rounded = v >= 100 ? Math.round(v) : Math.round(v * 10) / 10;
      return `${rounded}${suffix}`;
    }
  }
  return String(n);
}

/** Keep the textual percentage faithful (never clamp/round >100 to 100%). */
export function formatDerivedPercent(percent: number): string {
  if (!Number.isFinite(percent) || percent < 0) return "—";
  return formatPercent(Math.round(percent * 10) / 10);
}

export function formatPercent(percent: number): string {
  if (!Number.isFinite(percent) || percent < 0) return "—";
  if (Number.isInteger(percent)) return `${percent}%`;
  const trimmed = Number(percent.toFixed(2));
  return `${trimmed}%`;
}

export function snapshotPercent(snapshot: ContextSnapshot | null): number | null {
  if (!snapshot) return null;
  if (snapshot.state === "percentage") return snapshot.percent ?? null;
  if ((snapshot.state === "report" || snapshot.state === "estimate") && snapshot.window_tokens) {
    return ((snapshot.used_tokens ?? 0) / snapshot.window_tokens) * 100;
  }
  return null;
}

export function contextSeverity(percent: number | null): "ok" | "warn" | "high" | "unknown" {
  if (percent === null) return "unknown";
  if (percent >= 95) return "high";
  if (percent >= 80) return "warn";
  return "ok";
}

export function contextUnknownMeta(reason: ContextUnknownReason): { headline: "待上报" | "未知"; detail: string } {
  switch (reason) {
    case "new_run":
      return { headline: "待上报", detail: "新 Run 尚无上下文数据" };
    case "after_compaction":
      return { headline: "待上报", detail: "上下文压缩后等待新数据" };
    case "after_clear":
      return { headline: "待上报", detail: "已开启新上下文" };
    case "model_changed":
      return { headline: "待上报", detail: "模型切换后等待新数据" };
    case "unsupported":
      return { headline: "未知", detail: "当前提供商不支持上下文上报" };
    case "extraction_failed":
      return { headline: "未知", detail: "无法从提供商提取上下文" };
  }
}

export function compactionTriggerLabel(trigger: CompactionTrigger | string): string {
  switch (trigger) {
    case "auto":
      return "自动";
    case "provider_command":
      return "provider 命令";
    case "relay_command":
      return "Relay 命令";
    default:
      return String(trigger || "未知触发");
  }
}

export type ResolvedThreadContext = {
  runId: string;
  snapshot: ContextSnapshot | null;
  fallbackReason: ContextUnknownReason;
};

/**
 * Resolve the Thread-top context from the active/latest Run's event history.
 * `run.context_cleared` and `run.compaction` immediately invalidate prior
 * values; unknown never inherits an older Run's numbers.
 */
export function resolveThreadContext(messages: ChatMessageLike[], contextRunId: string): ResolvedThreadContext {
  const runId = contextRunId || "";
  let snapshot: ContextSnapshot | null = null;
  let fallbackReason: ContextUnknownReason = "new_run";
  if (!runId) return { runId, snapshot, fallbackReason };
  for (const m of messages) {
    if ((m.run_id ?? "") !== runId) continue;
    if (m.kind === "run.context_cleared") {
      snapshot = null;
      fallbackReason = "after_clear";
      continue;
    }
    if (m.kind === "run.compaction") {
      snapshot = { state: "unknown", captured_at: m.ts, reason: "after_compaction" };
      continue;
    }
    if (m.kind === "run.context") {
      const parsed = parseContextSnapshot(m.data);
      if (parsed) snapshot = parsed;
    }
  }
  if (snapshot && snapshot.state === "unknown" && snapshot.reason === "after_clear") {
    fallbackReason = "after_clear";
  }
  return { runId, snapshot, fallbackReason };
}

export function contextSummaryLine(snapshot: ContextSnapshot | null, fallbackReason: ContextUnknownReason = "new_run"): string {
  if (!snapshot) {
    const meta = contextUnknownMeta(fallbackReason);
    return `${meta.headline} · ${meta.detail}`;
  }
  if (snapshot.state === "report") {
    const pct = snapshotPercent(snapshot);
    return `已用 ${formatCompactTokens(snapshot.used_tokens ?? 0)} / ${formatCompactTokens(snapshot.window_tokens ?? 0)}${pct !== null ? ` (${formatDerivedPercent(pct)})` : ""}`;
  }
  if (snapshot.state === "estimate") {
    const base = `估算 · 已用 ${formatCompactTokens(snapshot.used_tokens ?? 0)}`;
    if (snapshot.window_tokens) {
      const pct = snapshotPercent(snapshot);
      return `${base} / ${formatCompactTokens(snapshot.window_tokens)}${pct !== null ? ` (${formatDerivedPercent(pct)})` : ""}`;
    }
    return base;
  }
  if (snapshot.state === "percentage") {
    return formatPercent(snapshot.percent ?? 0);
  }
  const meta = contextUnknownMeta(snapshot.reason ?? "extraction_failed");
  return `${meta.headline} · ${meta.detail}`;
}
