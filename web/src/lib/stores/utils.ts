import type { WsEnvelope, HostToolStatus, RunRow, ChatMessage, OutputMatch, HostInfo, ProjectRow, ProjectGroup, SessionTodo } from "./types";

let _counter = 0;
export function uid(): string {
  _counter++;
  return `${Date.now().toString(36)}-${_counter.toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

export function inferDefaultApiBaseUrl(): string {
  if (typeof window === "undefined" || !window.location?.origin) return "http://127.0.0.1:8787";
  return window.location.origin;
}

export function toWsBase(url: string) {
  return url.replace(/^http:/, "ws:").replace(/^https:/, "wss:").replace(/\/$/, "");
}

export async function fetchWithTimeout(url: string, init: RequestInit = {}, timeoutMs = 15_000): Promise<Response> {
  if (typeof AbortController === "undefined" || init.signal) return await fetch(url, { credentials: "same-origin", ...init });
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    return await fetch(url, { credentials: "same-origin", ...init, signal: controller.signal });
  } catch (e) {
    const name = e && typeof e === "object" && "name" in e ? String((e as { name?: unknown }).name) : "";
    if (name === "AbortError") {
      throw new Error(`请求超时（${timeoutMs}ms）：${url}`);
    }
    throw e;
  } finally {
    clearTimeout(timer);
  }
}

export function isRecord(v: unknown): v is Record<string, unknown> {
  return Boolean(v) && typeof v === "object";
}

export function dataString(e: WsEnvelope, key: string): string | undefined {
  if (!isRecord(e.data)) return undefined;
  const v = e.data[key];
  return typeof v === "string" ? v : undefined;
}

export function dataBool(e: WsEnvelope, key: string): boolean | undefined {
  if (!isRecord(e.data)) return undefined;
  const v = e.data[key];
  return typeof v === "boolean" ? v : undefined;
}

export function dataAny(e: WsEnvelope, key: string): unknown {
  if (!isRecord(e.data)) return undefined;
  return e.data[key];
}

export function isProbablyInsecureUrl(url: string) {
  if (!/^http:\/\//i.test(url)) return false;
  try {
    const u = new URL(url);
    const host = u.hostname.toLowerCase();
    if (host === "localhost" || host === "127.0.0.1") return false;
    return true;
  } catch {
    return true;
  }
}

export function truncateTail(s: string, maxChars: number) {
  if (s.length <= maxChars) return s;
  return s.slice(s.length - maxChars);
}

export function truncateHead<T>(arr: T[], maxLen: number): T[] {
  if (arr.length <= maxLen) return arr;
  return arr.slice(arr.length - maxLen);
}

export function parseHostToolStatuses(value: unknown): HostToolStatus[] {
  if (!Array.isArray(value)) return [];
  return value
    .map((item) => (isRecord(item) ? item : null))
    .filter(Boolean)
    .map((item) => ({
      tool: typeof item!.tool === "string" ? item!.tool : "",
      bin: typeof item!.bin === "string" ? item!.bin : null,
      ok: Boolean(item!.ok),
      error: typeof item!.error === "string" ? item!.error : null,
      models: Array.isArray(item!.models)
        ? item!.models.filter((v): v is string => typeof v === "string" && Boolean(v.trim()))
        : null,
      default_model: typeof item!.default_model === "string" ? item!.default_model : null,
      models_error: typeof item!.models_error === "string" ? item!.models_error : null,
      models_note: typeof item!.models_note === "string" ? item!.models_note : null,
    }))
    .filter((item) => Boolean(item.tool));
}

export type PermissionActionEntry = {
  id: string;
  label: string;
  behavior: "approve" | "deny" | "abort" | "custom";
};

/** Normalize host-provided approval actions: default English labels -> Chinese,
 *  unknown behaviors fail closed to Custom (protocol contract). */
export function normalizePermissionActions(actions: unknown): PermissionActionEntry[] {
  if (!Array.isArray(actions)) return [];
  const out: PermissionActionEntry[] = [];
  for (const raw of actions) {
    if (!isRecord(raw)) continue;
    const id = typeof raw.id === "string" ? raw.id.trim() : "";
    if (!id) continue;
    const rawBehavior = typeof raw.behavior === "string" ? raw.behavior.toLowerCase() : "";
    let behavior: PermissionActionEntry["behavior"];
    if (rawBehavior === "approve" || rawBehavior === "deny" || rawBehavior === "abort" || rawBehavior === "custom") {
      behavior = rawBehavior;
    } else if (rawBehavior) {
      behavior = "custom";
    } else if (/approve/i.test(id)) {
      behavior = "approve";
    } else if (/deny/i.test(id)) {
      behavior = "deny";
    } else if (/abort/i.test(id)) {
      behavior = "abort";
    } else {
      behavior = "custom";
    }
    const rawLabel = typeof raw.label === "string" ? raw.label.trim() : "";
    let label = rawLabel || id;
    if (behavior === "approve" && (!rawLabel || /^approve$/i.test(rawLabel))) label = "同意";
    else if (behavior === "deny" && (!rawLabel || /^deny$/i.test(rawLabel))) label = "拒绝";
    else if (behavior === "abort" && (!rawLabel || /^abort$/i.test(rawLabel))) label = "中止运行";
    out.push({ id, label, behavior });
  }
  return out;
}

export function sanitizeTerminalOutput(input: string): string {
  const s0 = input ?? "";
  if (!s0) return "";
  if (!s0.includes("\x1b") && !s0.includes("\r")) return s0;
  let s = s0.replace(/\r\n/g, "\n");
  if (s.includes("\x1b")) {
    s = s.replace(/\x1b\[[0-?]*[ -/]*[@-~]/g, "");
    s = s.replace(/\x1b\][^\x07]*(?:\x07|\x1b\\)/g, "");
    s = s.replace(/\x1bP[\s\S]*?\x1b\\/g, "");
    s = s.replace(/\x1b[@-Z\\-_]/g, "");
  }
  s = s.replace(/[\x00-\x07\x0B\x0C\x0E-\x1F\x7F]/g, "");
  return s;
}

export function applyTerminalEdits(existing: string, chunk: string): string {
  if (!chunk) return existing;
  // "\r\n" 是换行（不得清空上一行）；孤立 "\r" 才是本行重绘。
  // 先归一化 CRLF，保留孤立 \r 的覆盖语义。
  const norm = chunk.includes("\r") ? chunk.replace(/\r\n/g, "\n") : chunk;
  if (!norm.includes("\r") && !norm.includes("\b")) {
    if (!norm.includes("\n")) return `${existing}${norm}`;
    return collapseDuplicatePromptLines(`${existing}${norm}`);
  }
  let out = existing;
  let lineStart = out.lastIndexOf("\n") + 1;
  for (let i = 0; i < norm.length; i++) {
    const ch = norm[i]!;
    if (ch === "\n") { out += "\n"; lineStart = out.length; continue; }
    if (ch === "\r") { out = out.slice(0, lineStart); continue; }
    if (ch === "\b") { if (out.length > lineStart) out = out.slice(0, out.length - 1); continue; }
    out += ch;
  }
  return collapseDuplicatePromptLines(out);
}

/** 空闲 shell prompt 心跳行判定（starship/relay-run/常见提示符尾）。 */
export function isPromptLike(line: string): boolean {
  const t = line.trim();
  if (!t) return false;
  // 仅真提示符字形（❯/➜/›）可作行尾锚；裸 `#`/`%` 会误伤 "Progress: 100%" / "issue #" 等正常行，故不再判定。
  if (/(❯|➜|›)\s*$/.test(t)) return true;
  // `$` 仅在整行仅 `$`（可带空白）或行首 "$ " 时才算 shell 提示符；避免 "cost: 5$" 之类行尾误判。
  if (/^\$\s*$/.test(t) || /^\$ /.test(t)) return true;
  // relay-run- 必须是行首提示符形态（后接 " in "/" on " 或提示符字形），而非任意子串——正常日志引用会话名不得被吞。
  if (/^relay-run-\S+(?:\s+(?:in|on)\s|\s*[❯➜›])/.test(t)) return true;
  // v2 中段形态（PROB-001）：真 starship 空闲行把 relay-run-<uuid> 放行中，须凭 uuid +（行内字形 ❯/➜/› 任一处或日期时间）才算 prompt；裸子串仍不算（F-1 锁）。
  if (/relay-run-[0-9a-f-]{8,}/.test(t) && (/[❯➜›]/.test(t) || /\d{4}-\d{2}-\d{2} \d{2}:\d{2}/.test(t))) return true;
  return false;
}

/** 事件视图过滤：去掉纯 prompt 行（PROB-001/WEB-061）；终端视图不受影响。 */
export function stripPromptOnlyLines(text: string): string {
  if (!text) return "";
  const lines = text.split("\n");
  const kept = lines.filter((ln) => !isPromptLike(ln));
  return kept.join("\n");
}

/** 折叠尾部连续重复的 prompt 行（心跳抑制）；非 prompt 行原样保留。 */
export function collapseDuplicatePromptLines(s: string): string {
  if (!s.includes("\n")) return s;
  const endsWithNewline = s.endsWith("\n");
  const lines = s.split("\n");
  if (endsWithNewline) lines.pop();
  // 尾部连续 prompt 行（心跳重绘，时间戳不同也算）：只留最后两行，兼容双行提示符（如 starship 信息行 + ❯ 行）。
  let run = 0;
  for (let i = lines.length - 1; i >= 0 && isPromptLike(lines[i]!); i--) run++;
  if (run > 2) lines.splice(lines.length - run, run - 2);
  while (lines.length >= 2) {
    const last = lines[lines.length - 1]!;
    const prev = lines[lines.length - 2]!;
    if (last === prev && isPromptLike(last)) lines.pop();
    else break;
  }
  const out = lines.join("\n");
  return endsWithNewline ? `${out}\n` : out;
}

/** 剥离 ANSI/控制字符但保留 \r 语义（供 applyTerminalEdits 前使用）。 */
export function stripAnsiForTerminal(input: string): string {
  const s0 = input ?? "";
  if (!s0) return "";
  if (!s0.includes("\x1b")) {
    return s0.replace(/[\x00-\x07\x0B\x0C\x0E-\x1F\x7F]/g, "");
  }
  let s = s0;
  s = s.replace(/\x1b\[[0-?]*[ -/]*[@-~]/g, "");
  s = s.replace(/\x1b\][^\x07]*(?:\x07|\x1b\\)/g, "");
  s = s.replace(/\x1bP[\s\S]*?\x1b\\/g, "");
  s = s.replace(/\x1b[@-Z\\-_]/g, "");
  s = s.replace(/[\x00-\x07\x0B\x0C\x0E-\x1F\x7F]/g, "");
  return s;
}

/** 终端输出追加唯一入口：stripAnsi → applyTerminalEdits（含心跳折叠）。 */
export function appendTerminalChunk(existing: string, rawChunk: string): string {
  if (!rawChunk) return existing;
  return applyTerminalEdits(existing, stripAnsiForTerminal(rawChunk));
}

const MERGE_TAIL_LINES = 500;
const MERGED_BLOCK_CAP = 50_000;

/**
 * 合并连续 run.output 帧（事件视图）：逐行去重，只看 prev 尾部窗口。
 * TUI 整屏重绘的心跳帧内容已在尾部 → 整帧吞掉；真正的新行追加；空行丢弃。
 * 注意：不能用 appendTerminalChunk 做屏语义合并——chunk 进 store 前已 stripAnsi，
 * 光标定位信息已丢失，全量合并会吃掉可滚动回看的分析正文。
 */
export function mergeOutputFrames(prev: string, next: string): string {
  if (!next) return prev;
  if (!prev) return next;
  const seen = new Set(prev.split("\n").slice(-MERGE_TAIL_LINES));
  let merged = prev;
  const lines = next.split("\n");
  // prev 末行未闭合：next 首行可能是同行延续，也可能是 prompt 重绘。
  // prompt 样行绝不续接（避免 "status ok" + "❯" 粘成一行），走去重；与末行完全相同则是跨 chunk 的 \r 回声，直接丢弃。
  if (!merged.endsWith("\n")) {
    const first = lines.shift()!;
    if (first !== "") {
      const lastLine = merged.slice(merged.lastIndexOf("\n") + 1);
      if (first !== lastLine && !isPromptLike(first)) {
        merged += first;
        seen.add(merged.slice(merged.lastIndexOf("\n") + 1));
      } else if (!seen.has(first)) {
        merged += `\n${first}`;
        seen.add(first);
      }
    }
  }
  const fresh = lines.filter((ln) => ln.trim() !== "" && !seen.has(ln));
  for (const ln of fresh) seen.add(ln);
  if (fresh.length > 0) merged += `${merged.endsWith("\n") ? "" : "\n"}${fresh.join("\n")}`;
  return merged.length > MERGED_BLOCK_CAP ? merged.slice(merged.length - MERGED_BLOCK_CAP) : merged;
}

export function compareTsDesc(a?: string | null, b?: string | null): number {
  const ta = a ? Date.parse(a) : 0;
  const tb = b ? Date.parse(b) : 0;
  return tb - ta;
}

export function formatRelativeTime(ts?: string | null): string {
  if (!ts) return "";
  const t = Date.parse(ts);
  if (!Number.isFinite(t)) return "";
  const now = Date.now();
  const diffMs = Math.max(0, now - t);
  const sec = Math.floor(diffMs / 1000);
  if (sec < 10) return "刚刚";
  if (sec < 60) return `${sec}秒前`;
  const min = Math.floor(sec / 60);
  if (min < 60) return `${min}分钟前`;
  const hr = Math.floor(min / 60);
  if (hr < 24) return `${hr}小时前`;
  const day = Math.floor(hr / 24);
  if (day < 7) return `${day}天前`;
  return new Date(t).toLocaleDateString();
}

export function formatAbsTime(ts: string): string {
  const t = Date.parse(ts);
  if (!Number.isFinite(t)) return ts;
  return new Date(t).toLocaleString();
}

export const RUN_ERROR_STDERR_MAX_CHARS = 200;

export function truncateCharsTail(s: string, maxChars: number): string {
  if (maxChars <= 0) return "";
  const chars = Array.from(s);
  return chars.length > maxChars ? chars.slice(-maxChars).join("") : s;
}

/** 会话错误判定：exit_code 非零，或本次 run 出现过 tool.result ok=false（WEB-032）。 */
export function isRunError(r: Pick<RunRow, "exit_code" | "has_tool_error">): boolean {
  return (typeof r.exit_code === "number" && r.exit_code !== 0) || r.has_tool_error === true;
}

export type RunErrorSummary = {
  exitCode: number | null;
  stderr: string;
  truncated: boolean;
  hasToolError: boolean;
};

/** 详情页错误摘要：exit_code + 最后 stderr 片段（截断 200 字符）。 */
export function runErrorSummary(r: RunRow): RunErrorSummary | null {
  if (!isRunError(r)) return null;
  const cleaned = (r.last_stderr ?? "").replace(/\s+$/u, "");
  const chars = Array.from(cleaned);
  const truncated = chars.length > RUN_ERROR_STDERR_MAX_CHARS;
  return {
    exitCode: typeof r.exit_code === "number" ? r.exit_code : null,
    stderr: truncateCharsTail(cleaned, RUN_ERROR_STDERR_MAX_CHARS),
    truncated,
    hasToolError: r.has_tool_error === true,
  };
}

/** 归一化 OpenCode structured session todo；非数组返回 null（结构化缺失）。 */
export function normalizeSessionTodos(value: unknown): SessionTodo[] | null {
  if (!Array.isArray(value)) return null;
  const out: SessionTodo[] = [];
  for (const raw of value) {
    if (!isRecord(raw)) continue;
    const contentRaw = typeof raw["content"] === "string" ? raw["content"].trim() : "";
    if (!contentRaw) continue;
    const content = Array.from(contentRaw).slice(0, 500).join("");
    const statusRaw = typeof raw["status"] === "string" ? raw["status"].trim().toLowerCase() : "";
    const priorityRaw = typeof raw["priority"] === "string" ? raw["priority"].trim() : "";
    out.push({
      content,
      status: statusRaw || "pending",
      priority: priorityRaw || "medium",
    });
    if (out.length >= 100) break;
  }
  return out;
}

export function todoStatusState(status: string): "completed" | "in_progress" | "cancelled" | "pending" {
  const s = (status || "").trim().toLowerCase();
  if (s === "completed") return "completed";
  if (s === "in_progress") return "in_progress";
  if (s === "cancelled") return "cancelled";
  return "pending";
}

export function todoStatusLabel(status: string): string {
  switch (todoStatusState(status)) {
    case "completed": return "已完成";
    case "in_progress": return "进行中";
    case "cancelled": return "已取消";
    default: return "待办";
  }
}

export function sessionTodoProgress(todos: SessionTodo[]): { completed: number; total: number } {
  let completed = 0;
  for (const t of todos) if (todoStatusState(t.status) === "completed") completed++;
  return { completed, total: todos.length };
}

/** 结构化 todo 缺失时的回落：从输出文本提取 TODO: / - [ ] 建议（去重，最多 10 条）。 */
export function extractTodoSuggestions(text: string): string[] {
  if (!text) return [];
  const out: string[] = [];
  const seen = new Set<string>();
  for (const line of text.replace(/\r\n?/g, "\n").split("\n")) {
    const m = line.match(/^\s*(?:[-*]\s*\[\s\]|TODO\s*[:：])\s*(.+?)\s*$/i);
    if (!m) continue;
    const item = (m[1] ?? "").trim();
    if (!item || seen.has(item)) continue;
    seen.add(item);
    out.push(item);
    if (out.length >= 10) break;
  }
  return out;
}

export function statusLabel(r: RunRow): { label: string; kind: "running" | "warning" | "error" | "done"; state: string } {
  if (r.host_offline) return { label: "主机离线", kind: "done", state: "offline" };
  if (isRunError(r)) return { label: "错误", kind: "error", state: "error" };
  if (r.status === "stale") return { label: "已结束", kind: "done", state: "ended" };
  if (r.status === "awaiting_approval") {
    const reason = (r.pending_reason ?? "").trim().toLowerCase();
    if (reason === "prompt") return { label: "等待输入", kind: "warning", state: "awaiting_input" };
    return { label: "待审批", kind: "warning", state: "awaiting_approval" };
  }
  if (r.status === "awaiting_input") return { label: "等待输入", kind: "warning", state: "awaiting_input" };
  if (r.status === "running") return { label: "运行中", kind: "running", state: "running" };
  if (r.status === "exited") return { label: "已结束", kind: "done", state: "ended" };
  return { label: r.status, kind: "done", state: "ended" };
}

export function connLabel(s: string): string {
  if (s === "connected") return "已连接";
  if (s === "checking") return "检查中";
  if (s === "connecting") return "连接中";
  if (s === "disconnected") return "未连接";
  if (s === "error") return "错误";
  return s;
}

export type ConnectionIssue = "auth" | "host_offline" | "limited";

/** Map server WS close code + independent host_close_reason to three UI states. */
export function connectionIssueFor(code: number, reason?: string): ConnectionIssue | null {
  const r = (reason ?? "").trim().toLowerCase();
  if (code === 4401 || r.startsWith("auth_")) return "auth";
  if (code === 4404 || r === "host_offline") return "host_offline";
  if (
    code === 4408 ||
    code === 4429 ||
    r === "slow_client" ||
    r === "rate_limited" ||
    r === "first_frame_timeout" ||
    r === "idle_timeout" ||
    r === "connection_limit"
  ) {
    return "limited";
  }
  return null;
}

export function connectionIssueLabel(issue: ConnectionIssue | null): string {
  if (issue === "auth") return "认证失效，请重新登录";
  if (issue === "host_offline") return "主机离线，等待重连";
  if (issue === "limited") return "连接受限，稍后重试";
  return "未连接";
}

export function sessionTitle(r: RunRow): string {
  return basename(r.cwd) || "";
}

export function basename(path: string): string {
  const trimmed = path.trim();
  if (!trimmed || trimmed === "." || trimmed === "/") return "";
  const parts = trimmed.split(/[\\/]+/g).filter(Boolean);
  return parts[parts.length - 1] ?? "";
}

export function sessionSummary(r: RunRow): string {
  const s = (r.cwd || "").trim();
  if (!s || s === ".") return "";
  return s.length > 60 ? `${s.slice(0, 60)}…` : s;
}

export function looksLikeTuiAnsi(s: string): boolean {
  if (!s) return false;
  if (!s.includes("\x1b[")) return false;
  if (/\x1b\[[0-?]*[ -/]*[HJfKABCDGd]/.test(s)) return true;
  if (/\x1b\[\?[0-9;]*[hl]/.test(s)) return true;
  return false;
}

export function isLikelyTuiToolName(tool: string): boolean {
  return tool === "codex" || tool === "gemini";
}

export function codexStructuredEventText(raw: string): string | null {
  if (!raw || raw[0] !== "{" || !raw.includes('"method":"codex/event"')) return null;
  try {
    const v: unknown = JSON.parse(raw);
    if (!isRecord(v) || v["method"] !== "codex/event") return null;
    const params = v["params"];
    if (!isRecord(params)) return null;
    const msg = params["msg"];
    if (!isRecord(msg)) return null;
    const t = typeof msg["type"] === "string" ? msg["type"] : "";
    const message = typeof msg["message"] === "string" ? msg["message"] : "";
    const details = typeof msg["additional_details"] === "string" ? msg["additional_details"] : "";
    const pieces: string[] = [];
    if (t) pieces.push(`[codex:${t}]`);
    if (message) pieces.push(message);
    if (details) pieces.push(details);
    const out = pieces.join(" ").trim();
    return out ? `${out}\n` : null;
  } catch { return null; }
}

export function computeOutputMatches(lines: string[], q: string, runId: string): OutputMatch[] {
  const query = q.trim().toLowerCase();
  if (!query) return [];
  const safeRunId = runId.replace(/[^a-zA-Z0-9_-]/g, "_");
  const matches: OutputMatch[] = [];
  let matchIndex = 0;
  for (let lineIndex = 0; lineIndex < lines.length; lineIndex++) {
    const line = lines[lineIndex] ?? "";
    const lower = line.toLowerCase();
    let from = 0;
    while (from <= lower.length) {
      const idx = lower.indexOf(query, from);
      if (idx === -1) break;
      matches.push({ id: `out-match-${safeRunId}-${matchIndex}`, line: lineIndex, start: idx, end: idx + query.length });
      matchIndex++;
      from = idx + Math.max(1, query.length);
    }
  }
  return matches;
}

export function renderOutputHtml(lines: string[], matches: OutputMatch[], cursor: number): string {
  if (matches.length === 0) return lines.join("\n").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const byLine = new Map<number, OutputMatch[]>();
  for (const m of matches) {
    const arr = byLine.get(m.line) ?? [];
    arr.push(m);
    byLine.set(m.line, arr);
  }
  let out = "";
  for (let lineIndex = 0; lineIndex < lines.length; lineIndex++) {
    const line = lines[lineIndex] ?? "";
    const lineMatches = byLine.get(lineIndex) ?? [];
    if (lineMatches.length === 0) { out += esc(line); if (lineIndex !== lines.length - 1) out += "\n"; continue; }
    let cursorPos = 0;
    for (const m of lineMatches) {
      out += esc(line.slice(cursorPos, m.start));
      const cls = matches[cursor]?.id === m.id ? "out-mark current" : "out-mark";
      out += `<mark id="${m.id}" class="${cls}">${esc(line.slice(m.start, m.end))}</mark>`;
      cursorPos = m.end;
    }
    out += esc(line.slice(cursorPos));
    if (lineIndex !== lines.length - 1) out += "\n";
  }
  return out;
}

function esc(s: string): string { return s.replace(/</g, "&lt;").replace(/>/g, "&gt;"); }

/**
 * Groups sessions strictly by explicit runs.project_id / projects.id.
 * Never derives a project from cwd string matching: runs without a project_id
 * stay in a host-scoped unassigned group even when their cwd equals a project root.
 */
export function buildProjectGroups(
  runs: RunRow[],
  projectsById: Record<string, ProjectRow>,
  hostsById: Record<string, HostInfo>,
  hostLabel: (host: HostInfo | null, hostId: string) => string,
): ProjectGroup[] {
  const groups = new Map<string, ProjectGroup>();
  for (const run of runs) {
    const projectId = (run.project_id ?? "").trim();
    const project = projectId ? projectsById[projectId] ?? null : null;
    const key = projectId || `unassigned:${run.host_id}`;
    const hostId = project?.host_id || run.host_id;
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
    group.sessions.push(run);
    const ts = run.last_active_at ?? run.started_at ?? "";
    if (ts > group.latest_at) group.latest_at = ts;
    if (run.status === "running") group.counts.running += 1;
    if (run.status === "awaiting_approval" || run.status === "awaiting_input") group.counts.pending += 1;
  }
  const result = Array.from(groups.values());
  for (const group of result) {
    group.sessions.sort((a, b) => {
      const ta = `${a.last_active_at ?? a.started_at ?? ""}`;
      const tb = `${b.last_active_at ?? b.started_at ?? ""}`;
      return tb.localeCompare(ta);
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

export type AppRoute =
  | { name: "home" }
  | { name: "pair"; code: string }
  | { name: "run"; runId: string; focus?: string; req?: string; seq?: string };

/** Parse the PWA hash routes without a router dependency. */
export function parseHashRoute(hash: string): AppRoute {
  const raw = (hash || "").replace(/^#/, "");
  if (!raw || raw === "/") return { name: "home" };
  const [path, query = ""] = raw.split("?", 2);
  const params = new URLSearchParams(query);
  if (path === "/pair") {
    const code = (params.get("code") ?? "").trim();
    return code ? { name: "pair", code } : { name: "home" };
  }
  const match = path.match(/^\/r\/([^/]+)$/);
  if (match) {
    let runId = "";
    try {
      runId = decodeURIComponent(match[1] ?? "").trim();
    } catch {
      runId = "";
    }
    if (runId) {
      return {
        name: "run",
        runId,
        focus: params.get("focus") ?? undefined,
        req: params.get("req") ?? undefined,
        seq: params.get("seq") ?? undefined,
      };
    }
  }
  return { name: "home" };
}

export function approvalDeepLink(baseUrl: string, runId: string, requestId: string): string {
  const base = baseUrl.replace(/\/$/, "");
  return `${base}/#/r/${encodeURIComponent(runId)}?focus=approval&req=${encodeURIComponent(requestId)}`;
}

export function base64UrlToUint8Array(value: string): Uint8Array {
  const normalized = value.replace(/-/g, "+").replace(/_/g, "/");
  const padded = normalized + "=".repeat((4 - (normalized.length % 4)) % 4);
  const binary = atob(padded);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i);
  return out;
}

export function pushSubscriptionBody(subscription: { toJSON?: () => any; endpoint?: string; keys?: any }): {
  endpoint: string;
  keys: { p256dh: string; auth: string };
} {
  let raw: any = subscription;
  if (typeof subscription.toJSON === "function") {
    try {
      raw = subscription.toJSON();
    } catch {
      raw = subscription;
    }
  }
  return {
    endpoint: typeof raw?.endpoint === "string" ? raw.endpoint : "",
    keys: {
      p256dh: typeof raw?.keys?.p256dh === "string" ? raw.keys.p256dh : "",
      auth: typeof raw?.keys?.auth === "string" ? raw.keys.auth : "",
    },
  };
}

export type PushEnvironment = "unsupported" | "install" | "disabled" | "ready";

export function isIosBrowserTab(
  userAgent: string,
  standalone: boolean,
  maxTouchPoints = 0,
  platform = "",
): boolean {
  const ios = /iPad|iPhone|iPod/.test(userAgent) || (platform === "MacIntel" && maxTouchPoints > 1);
  return ios && !standalone;
}

export function isStandaloneDisplay(): boolean {
  if (typeof window === "undefined") return false;
  const mq = typeof window.matchMedia === "function" && window.matchMedia("(display-mode: standalone)").matches;
  const nav = window.navigator as Navigator & { standalone?: boolean };
  return Boolean(mq || nav.standalone === true);
}

export function pushEnvironmentState(opts: {
  supported: boolean;
  enabled: boolean;
  iosTab: boolean;
}): PushEnvironment {
  if (!opts.supported) return "unsupported";
  if (!opts.enabled) return "disabled";
  if (opts.iosTab) return "install";
  return "ready";
}

export function pairingRemainingSeconds(expiresAt: string, nowMs = Date.now()): number {
  const target = Date.parse(expiresAt);
  if (!Number.isFinite(target)) return 0;
  return Math.max(0, Math.ceil((target - nowMs) / 1000));
}

export function formatPairingCountdown(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const mm = Math.floor(s / 60);
  const ss = s % 60;
  return `${mm}:${String(ss).padStart(2, "0")}`;
}
