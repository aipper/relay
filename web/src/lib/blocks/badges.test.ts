import { describe, expect, it } from "vitest";
import { eventBadgeFor } from "./badges";

describe("eventBadgeFor", () => {
  it("maps the unified six-word vocabulary", () => {
    expect(eventBadgeFor("run.input", "user", "hi")).toEqual({ label: "用户输入", kind: "user" });
    expect(eventBadgeFor("run.output", "assistant", "hi")).toEqual({ label: "助手", kind: "assistant" });
    expect(eventBadgeFor("tool.call", "assistant", "tool.call bash {}")).toEqual({ label: "工具调用", kind: "tool_call" });
    expect(eventBadgeFor("tool.result", "assistant", "tool.result bash ok=true")).toEqual({ label: "工具结果", kind: "tool_result" });
    expect(eventBadgeFor("run.permission_requested", "system", "")).toEqual({ label: "审批", kind: "approval" });
    expect(eventBadgeFor("run.started", "assistant", "run started")).toEqual({ label: "系统", kind: "system" });
  });

  it("maps thinking and generic system events", () => {
    expect(eventBadgeFor("thinking", "assistant", "…")).toEqual({ label: "助手", kind: "assistant" });
    expect(eventBadgeFor("reasoning", "assistant", "…")).toEqual({ label: "助手", kind: "assistant" });
    expect(eventBadgeFor("chat", "assistant", "Thought for 2s")).toEqual({ label: "助手", kind: "assistant" });
    expect(eventBadgeFor("run.exited", "system", "bye")).toEqual({ label: "系统", kind: "system" });
    expect(eventBadgeFor("", "system", "x")).toEqual({ label: "系统", kind: "system" });
  });
});
