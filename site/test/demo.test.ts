import { describe, expect, it } from "vitest";
import { DEMO_STEPS, demoRows, demoSummary, timelineRows } from "../lib/demo";
import { labelOf } from "../lib/sample";
import ko from "../messages/ko.json";

const label = (r: Parameters<typeof labelOf>[0]) => labelOf(r, (task) => ko.sample[task]);

const lines = (step: number) => demoRows(step).map((r) => `${r.prefix}${label(r)}`);

describe("demoRows", () => {
  it("처음에는 세션만 있다", () => {
    expect(lines(0)).toEqual(["로그인 기능 추가"]);
  });

  it("서브에이전트가 생긴 순서대로 TUI와 같은 가지로 붙는다", () => {
    expect(lines(4)).toEqual([
      "로그인 기능 추가",
      "├─ Explore — 관련 파일 탐색",
      "└─ Plan — 작업 순서 설계",
      "   ├─ general-purpose — 초안 작성",
      "   └─ Explore — 예시 조사",
    ]);
  });

  it("방금 생긴 노드는 fresh, 끝난 노드는 done", () => {
    const r = demoRows(6);
    expect(r.find((x) => label(x).startsWith("Explore — 관련"))?.status).toBe("done");
    expect(r.find((x) => label(x).startsWith("Plan"))?.status).toBe("running");
    expect(demoRows(4).find((x) => label(x).startsWith("Explore — 예시"))?.fresh).toBe(true);
    expect(demoRows(5).some((x) => x.fresh)).toBe(false);
  });

  it("경과 시간은 끝나면 멈춘다", () => {
    const at = (step: number) => demoRows(step).find((x) => label(x).startsWith("Explore — 관련"))?.elapsed;
    expect(at(6)).toBe(at(10));
    expect(demoRows(4)[0].elapsed).toBe("0m 36s");
  });

  it("한 바퀴 안에서 모든 단계가 그려진다", () => {
    for (let s = 0; s < DEMO_STEPS; s++) expect(demoRows(s).length).toBeGreaterThan(0);
  });
});

describe("timelineRows", () => {
  it("서브에이전트가 없으면 비어 있다", () => {
    expect(timelineRows(0)).toEqual([]);
  });

  it("세션 줄은 빼고, 첫 시작부터 마지막 끝까지를 0~1로 놓는다", () => {
    const r = timelineRows(11);
    expect(r.map((x) => x.id)).toEqual(["a", "b", "c", "d"]);
    // 범위는 1단계(a 시작) ~ 9단계(b 끝)
    expect(r[0]).toMatchObject({ from: 0, to: 0.625, status: "done" });
    expect(r[1]).toMatchObject({ from: 0.125, to: 1 });
  });

  it("실행 중인 막대는 지금까지 자란다", () => {
    const b = timelineRows(5).find((x) => x.id === "b");
    // 범위 1~5, b는 2부터 지금(5)까지
    expect(b).toMatchObject({ from: 0.25, to: 1, status: "running" });
  });
});

describe("demoSummary", () => {
  it("처음에는 모두 0", () => {
    expect(demoSummary(0)).toEqual({ agents: 0, peak: 0, depth: 0, models: [], running: 0, done: 0 });
  });

  it("넷이 동시에 돌 때", () => {
    expect(demoSummary(4)).toEqual({
      agents: 4,
      peak: 4,
      depth: 2,
      models: [
        { model: "opus", count: 1 },
        { model: "sonnet", count: 2 },
        { model: "haiku", count: 1 },
      ],
      running: 4,
      done: 0,
    });
  });

  it("다 끝난 뒤에도 동시 최대는 남는다", () => {
    expect(demoSummary(11)).toMatchObject({ agents: 4, peak: 4, running: 0, done: 4 });
  });
});
