import { describe, expect, it } from "vitest";
import { parsePushPayload } from "./sw-push";

describe("parsePushPayload（Declarative Web Push）", () => {
  const valid = {
    web_push: 8030,
    notification: {
      title: "需要审批",
      body: "fs.write 请求审批",
      navigate: "https://relay.example.com/#/r/run-1?focus=approval&req=req-1",
      app_badge: 2,
      tag: "relay-run-run-1",
      data: { run_id: "run-1", kind: "run.permission_requested", seq: 7 },
    },
  };

  it("解析规范载荷", () => {
    const parsed = parsePushPayload(valid);
    expect(parsed).toEqual({
      title: "需要审批",
      body: "fs.write 请求审批",
      navigate: "https://relay.example.com/#/r/run-1?focus=approval&req=req-1",
      tag: "relay-run-run-1",
      appBadge: 2,
      data: { run_id: "run-1", kind: "run.permission_requested", seq: 7 },
    });
  });

  it("缺少 title 或 navigate 时忽略（不触发 showNotification）", () => {
    expect(parsePushPayload({ ...valid, notification: { ...valid.notification, navigate: "" } })).toBeNull();
    expect(parsePushPayload({ ...valid, notification: { ...valid.notification, title: "  " } })).toBeNull();
    expect(parsePushPayload({ ...valid, notification: { body: "x" } })).toBeNull();
  });

  it("web_push 不是 8030 或格式非法时忽略", () => {
    expect(parsePushPayload({ ...valid, web_push: 8031 })).toBeNull();
    expect(parsePushPayload({ notification: valid.notification })).toBeNull();
    expect(parsePushPayload(null)).toBeNull();
    expect(parsePushPayload("text")).toBeNull();
    expect(parsePushPayload({ ...valid, notification: [] })).toBeNull();
  });

  it("app_badge 规范化且 data 退回空对象", () => {
    const parsed = parsePushPayload({
      web_push: 8030,
      notification: {
        title: "t",
        navigate: "/x",
        app_badge: -3,
      },
    });
    expect(parsed).toEqual({ title: "t", body: "", navigate: "/x", tag: undefined, appBadge: 0, data: {} });
  });
});
