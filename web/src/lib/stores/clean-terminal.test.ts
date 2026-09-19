import { describe, expect, it } from "vitest";
import {
  appendTerminalChunk,
  applyTerminalEdits,
  collapseDuplicatePromptLines,
  isPromptLike,
  mergeOutputFrames,
  sanitizeTerminalOutput,
  stripAnsiForTerminal,
  stripPromptOnlyLines,
} from "./utils";

const PROMPT = "relay-run-6f2b3d74 in ~/proj on main ❯";

describe("idle prompt 心跳不堆积", () => {
  it("\\r\\n 全文 prompt 重绘折叠为一行", () => {
    let out = PROMPT;
    out = appendTerminalChunk(out, `\r\n${PROMPT}`);
    out = appendTerminalChunk(out, `\r\n${PROMPT}`);
    out = appendTerminalChunk(out, `\r\n${PROMPT}`);
    expect(out).toBe(PROMPT);
  });

  it("跨 chunk 的孤立 \\r 重绘不产生重复行", () => {
    let out = PROMPT;
    out = appendTerminalChunk(out, "\r");
    out = appendTerminalChunk(out, PROMPT);
    out = appendTerminalChunk(out, "\r");
    out = appendTerminalChunk(out, PROMPT);
    expect(out).toBe(PROMPT);
  });

  it("连续相同 prompt 行折叠（心跳抑制）", () => {
    let out = PROMPT;
    out = appendTerminalChunk(out, `\n${PROMPT}`);
    out = appendTerminalChunk(out, `\n${PROMPT}`);
    expect(out).toBe(PROMPT);
  });

  it("行内 \\r 覆盖语义保留", () => {
    expect(applyTerminalEdits("hello", "\rbye")).toBe("bye");
  });

  it("非 prompt 重复行不折叠", () => {
    expect(collapseDuplicatePromptLines("out1\nout1")).toBe("out1\nout1");
  });

  it("isPromptLike 判定", () => {
    expect(isPromptLike(PROMPT)).toBe(true);
    expect(isPromptLike("$ ")).toBe(true);
    expect(isPromptLike("hello world")).toBe(false);
    expect(isPromptLike("")).toBe(false);
  });
});

describe("正常输出锁定（修复不得洗掉）", () => {
  it("普通文本保留", () => {
    expect(appendTerminalChunk("", "hello world\n")).toBe("hello world\n");
  });
  it("tool 回显保留", () => {
    expect(appendTerminalChunk("", "tool.call bash ls\nok=true\n")).toBe("tool.call bash ls\nok=true\n");
  });
  it("错误输出保留", () => {
    expect(appendTerminalChunk("", "fatal error boom\n")).toBe("fatal error boom\n");
  });
  it("TUI 转义序列无残留", () => {
    expect(sanitizeTerminalOutput("\x1b[2K\x1b[0Gprompt ❯")).toBe("prompt ❯");
  });
  it("stripAnsi 保留 \\r 语义", () => {
    expect(stripAnsiForTerminal("\r\nprompt ❯")).toBe("\r\nprompt ❯");
    expect(stripAnsiForTerminal("\x1b[31mred\x1b[0m")).toBe("red");
  });
  it("正文含 relay-run- 子串不得被当作 prompt 删除", () => {
    const line = "connecting to relay-run-6f2b3d74 host";
    expect(isPromptLike(line)).toBe(false);
    expect(stripPromptOnlyLines(line)).toBe(line);
  });
});

describe("mergeOutputFrames 事件视图逐行去重", () => {
  it("心跳重绘帧整帧吞掉", () => {
    const frame = `${PROMPT}\nstatus ok`;
    expect(mergeOutputFrames(frame, PROMPT)).toBe(frame);
    expect(mergeOutputFrames(frame, `${PROMPT}\nstatus ok`)).toBe(frame);
  });
  it("真正的新行追加", () => {
    expect(mergeOutputFrames("line1\n", "line2")).toBe("line1\nline2");
  });
  it("行内切分续接不断行", () => {
    expect(mergeOutputFrames("hello ", "world")).toBe("hello world");
  });
  it("prompt 样行不与末行粘连", () => {
    // 终端视图保留单行 prompt；事件视图（reduce.ts）经 stripPromptOnlyLines 丢弃 prompt（PROB-001/WEB-061）。
    expect(mergeOutputFrames("status ok", PROMPT)).toBe(`status ok\n${PROMPT}`);
  });
  it("stripPromptOnlyLines 供事件视图过滤 prompt（PROB-001/WEB-061）", () => {
    expect(stripPromptOnlyLines(PROMPT)).toBe("");
    expect(stripPromptOnlyLines(`analysis\n${PROMPT}\nmore`)).toBe("analysis\nmore");
    expect(stripPromptOnlyLines("hello world")).toBe("hello world");
  });
  it("远古重复行超出尾部窗口则保留", () => {
    const prev = [...Array(600).keys()].map((i) => `pad${i}`).join("\n");
    expect(mergeOutputFrames(prev, "\npad0").endsWith("\npad0")).toBe(true);
  });
  it("空行丢弃、心跳不撑大文本", () => {
    const frame = "analysis line";
    expect(mergeOutputFrames(frame, "\n\n  \n")).toBe(frame);
  });
  it("超长截断保尾", () => {
    const prev = `keep\n${"x".repeat(60_000)}`;
    const out = mergeOutputFrames(prev, "newline");
    expect(out.length).toBeLessThanOrEqual(50_000);
    expect(out.endsWith("newline")).toBe(true);
  });
});
