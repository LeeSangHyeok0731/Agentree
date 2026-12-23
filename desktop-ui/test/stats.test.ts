import { describe, expect, it } from "vitest";
import { barFraction, interval, sessionStats, timeRange, totalTokens } from "../src/stats";
import type { Node, Status } from "../src/types";

const T0 = Date.parse("2026-12-07T10:00:00Z");
const iso = (sec: number) => new Date(T0 + sec * 1000).toISOString();
const t = (sec: number) => T0 + sec * 1000;

function sub(id: string, model: string, status: Status, s: number, e: number, children: Node[] = []): Node {
  return {
    id, kind: "Subagent", model, model_history: [], title: null, agent_type: null, description: null,
    status, started_at: iso(s), last_active_at: iso(e), orphan: false, children,
  };
}

/** 세션(0~100) ─┬ a(haiku, 10~40) ── a1(haiku, 20~25, 실행 중) └ b(sonnet, 40~50) */
function session(): Node {
  return {
    ...sub("s", "claude-opus-5-5", "Running", 0, 100, [
      sub("a", "claude-haiku-5-5", "Done", 10, 40, [sub("a1", "claude-haiku-5-5", "Running", 20, 25)]),
      sub("b", "claude-sonnet-5-5", "Ended", 40, 50),
    ]),
    kind: "Session",
  };
}

describe("stats (core stats.rs와 같은 규칙)", () => {
  it("실행 중이면 지금까지가 구간", () => {
    const s = session();
    expect(interval(s.children[0]!.children[0]!, t(60))).toEqual([t(20), t(60)]);
    expect(interval(s.children[1]!, t(60))).toEqual([t(40), t(50)]);
  });

  it("범위는 서브에이전트들, 없으면 세션 자신", () => {
    expect(timeRange(session(), t(60))).toEqual([t(10), t(60)]);
    expect(timeRange({ ...session(), children: [], status: "Ended" }, t(60))).toEqual([t(0), t(100)]);
  });

  it("막대 비율을 계산하고 범위 밖은 null", () => {
    const r: [number, number] = [t(0), t(100)];
    expect(barFraction(r, [t(20), t(50)])).toEqual({ left: 0.2, width: 0.3 });
    expect(barFraction(r, [t(55), t(55)])!.width).toBeCloseTo(0.01);
    expect(barFraction(r, [t(-50), t(-10)])).toBeNull();
    expect(barFraction([t(5), t(5)], [t(5), t(5)])).toEqual({ left: 0, width: 1 });
  });

  it("에이전트 수, 동시 최대, 깊이, 모델, 상태를 센다", () => {
    const st = sessionStats(session(), t(60));
    expect(st.agents).toBe(3);
    expect(st.maxConcurrent).toBe(2);
    expect(st.maxDepth).toBe(2);
    expect(st.models).toEqual([["haiku", 2], ["sonnet", 1]]);
    expect([st.running, st.done, st.ended, st.unknown]).toEqual([1, 1, 1, 0]);
  });

  it("토큰은 자신과 모든 자손을 더한다", () => {
    const s = session();
    const use = (input: number, output: number) => ({ input, output, cache_read: 0, cache_creation: 0 });
    s.tokens = use(0, 1);
    s.children[0]!.children[0]!.tokens = use(5, 100);
    expect(sessionStats(s, t(60)).tokens).toEqual(use(5, 101));
    expect(totalTokens(s.children[1]!)).toEqual(use(0, 0));
  });
});
