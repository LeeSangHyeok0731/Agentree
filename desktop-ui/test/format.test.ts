import { describe, expect, it } from "vitest";
import {
  SECTION_ROWS,
  activitySections,
  elapsedMs,
  formatDuration,
  formatTokens,
  modelColor,
  shortModel,
  statusLabel,
  statusSymbol,
  versionedModel,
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

describe("versionedModel", () => {
  it("keeps the version and drops the prefix and date", () => {
    expect(versionedModel("claude-opus-5-5")).toBe("opus-5-5");
    expect(versionedModel("claude-haiku-4-5-20251001")).toBe("haiku-4-5");
    expect(versionedModel("claude-3-5-sonnet-20241022")).toBe("3-5-sonnet");
    expect(versionedModel("sonnet")).toBe("sonnet");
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

describe("activitySections (core activity_sections와 같은 규칙)", () => {
  const row = (name: string, count: number, bad = "") => ({ name, bad, count });
  const hooks = { SubagentStart: { ok: 1, failed: 0, blocked: 0 }, PostToolUse: { ok: 18, failed: 1, blocked: 1 } };

  it("많은 순으로 정렬하고 빈 항목은 뺀다", () => {
    expect(activitySections(undefined)).toEqual([]);
    expect(activitySections({ tools: {}, mcp: {}, skills: {}, hooks: {} })).toEqual([]);
    const tools = { Read: 5, Bash: 12, Edit: 5 };
    expect(activitySections({ tools, mcp: { figma: { get: 1 } }, skills: { "a:b": 1 }, hooks })).toEqual([
      { label: "도구", total: 22, rows: [row("Bash", 12), row("Edit", 5), row("Read", 5)] },
      { label: "MCP", total: 1, rows: [row("figma · get", 1)] },
      { label: "스킬", total: 1, rows: [row("a:b", 1)] },
      { label: "훅", total: 21, rows: [row("PostToolUse", 20, "실패 1, 차단 1"), row("SubagentStart", 1)] },
    ]);
  });

  it("다섯 줄을 넘으면 나머지를 한 줄로 모은다", () => {
    const tools = { Read: 5, Bash: 12, Edit: 5, Glob: 2, Grep: 2, Write: 2 };
    const [s] = activitySections({ tools, mcp: {}, skills: {}, hooks: {} });
    expect(s!.total).toBe(28);
    expect(s!.rows).toHaveLength(SECTION_ROWS);
    expect(s!.rows.slice(3)).toEqual([row("Glob", 2), row("그 밖 2종", 4)]);
  });
});

describe("formatTokens (core display.rs와 같은 규칙)", () => {
  it("k와 M으로 줄인다", () => {
    expect([0, 999, 1000, 45_320, 999_949, 999_950, 3_400_000].map(formatTokens)).toEqual([
      "0", "999", "1.0k", "45.3k", "999.9k", "1.0M", "3.4M",
    ]);
  });
});
