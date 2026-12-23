import { describe, expect, it } from "vitest";
import {
  elapsedMs,
  formatDuration,
  formatTokens,
  modelColor,
  shortModel,
  statusLabel,
  statusSymbol,
} from "../src/format";
import type { Node, Status } from "../src/types";

function node(status: Status, over: Partial<Node> = {}): Node {
  return {
    id: "x",
    kind: "Subagent",
    model: null,
    model_history: [],
    title: null,
    agent_type: null,
    description: null,
    status,
    started_at: null,
    last_active_at: null,
    orphan: false,
    children: [],
    ...over,
  };
}

describe("shortModel", () => {
  it("picks the first alphabetic segment", () => {
    expect(shortModel("claude-opus-5-5")).toBe("opus");
    expect(shortModel("claude-3-5-haiku-20241022")).toBe("haiku");
    expect(shortModel("gpt")).toBe("gpt");
  });
});

describe("formatDuration", () => {
  it("formats minutes and hours", () => {
    expect(formatDuration(103000)).toBe("1m 43s");
    expect(formatDuration(7500000)).toBe("2h 05m");
    expect(formatDuration(-5)).toBe("0m 00s");
  });
});

describe("elapsedMs", () => {
  const t0 = Date.parse("2026-12-03T10:00:00Z");
  const start = new Date(t0).toISOString();
  const last = new Date(t0 + 103000).toISOString();

  it("measures to now while running", () => {
    const n = node("Running", { started_at: start, last_active_at: last });
    expect(elapsedMs(n, t0 + 200000)).toBe(200000);
  });
  it("measures to last activity when not running", () => {
    const n = node("Done", { started_at: start, last_active_at: last });
    expect(elapsedMs(n, t0 + 3600000)).toBe(103000);
  });
  it("is null without a start", () => {
    expect(elapsedMs(node("Running"), t0)).toBeNull();
  });
  it("clamps negatives to zero", () => {
    const n = node("Running", { started_at: start });
    expect(elapsedMs(n, t0 - 5000)).toBe(0);
  });
});

describe("status", () => {
  it("has a symbol per status and ? for orphans", () => {
    expect(statusSymbol(node("Running"))).toBe("●");
    expect(statusSymbol(node("Done"))).toBe("✓");
    expect(statusSymbol(node("Ended"))).toBe("○");
    expect(statusSymbol(node("Unknown"))).toBe("?");
    expect(statusSymbol(node("Done", { orphan: true }))).toBe("?");
  });
  it("has Korean labels", () => {
    expect(statusLabel(node("Running"))).toBe("실행 중");
    expect(statusLabel(node("Done"))).toBe("완료");
    expect(statusLabel(node("Ended"))).toBe("종료");
    expect(statusLabel(node("Unknown"))).toBe("알 수 없음");
  });
});

describe("modelColor", () => {
  it("maps families and falls back to gray", () => {
    expect(modelColor("opus")).toBe("#c678dd");
    expect(modelColor("sonnet")).toBe("#56b6c2");
    expect(modelColor("haiku")).toBe("#98c379");
    expect(modelColor("fable")).toBe("#e5c07b");
    expect(modelColor("gpt")).toBe("#9aa0a6");
  });
});

describe("activityLines (core activity_lines와 같은 규칙)", () => {
  it("많은 순으로 정렬하고 빈 항목은 뺀다", async () => {
    const { activityLines } = await import("../src/format");
    expect(activityLines(undefined)).toEqual([]);
    expect(activityLines({ tools: {}, mcp: {}, skills: {}, hooks: {} })).toEqual([]);
    expect(
      activityLines({
        tools: { Read: 5, Bash: 12, Edit: 5 },
        mcp: { figma: { get: 1 } },
        skills: { "superpowers:brainstorming": 1 },
        hooks: { SubagentStart: { ok: 1, failed: 0, blocked: 0 }, PostToolUse: { ok: 18, failed: 1, blocked: 1 } },
      }),
    ).toEqual([
      ["도구", "Bash 12 · Edit 5 · Read 5"],
      ["MCP", "figma: get 1"],
      ["스킬", "superpowers:brainstorming 1"],
      ["훅", "PostToolUse 20 (실패 1, 차단 1) · SubagentStart 1"],
    ]);
  });
});

describe("formatTokens (core display.rs와 같은 규칙)", () => {
  it("k와 M으로 줄인다", () => {
    expect([0, 999, 1000, 45_320, 999_949, 999_950, 3_400_000].map(formatTokens)).toEqual([
      "0", "999", "1.0k", "45.3k", "999.9k", "1.0M", "3.4M",
    ]);
  });
});
