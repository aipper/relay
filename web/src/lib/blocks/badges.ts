export type EventBadgeKind =
  | "user"
  | "assistant"
  | "tool_call"
  | "tool_result"
  | "approval"
  | "system";

export type EventBadge = {
  label: string;
  kind: EventBadgeKind;
};

/** Unified event badge vocabulary (WEB-079 / card 5). */
export function eventBadgeFor(kind: string, role: string, text = ""): EventBadge {
  const k = (kind || "").trim();
  const r = (role || "").trim();

  if (k === "tool.call") return { label: "工具调用", kind: "tool_call" };
  if (k === "tool.result") return { label: "工具结果", kind: "tool_result" };
  if (k === "run.permission_requested") return { label: "审批", kind: "approval" };
  if (k === "thinking" || k === "reasoning" || (text || "").startsWith("Thought for")) {
    return { label: "助手", kind: "assistant" };
  }
  if (r === "user" || k === "run.input") return { label: "用户输入", kind: "user" };
  if (k.startsWith("run.") && k !== "run.output") return { label: "系统", kind: "system" };
  if (r === "assistant") return { label: "助手", kind: "assistant" };
  return { label: "系统", kind: "system" };
}
