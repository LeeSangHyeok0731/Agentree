import { describe, expect, it } from "vitest";
import { DEMO_STEPS, demoRows } from "../lib/demo";

const lines = (step: number) => demoRows(step).map((r) => `${r.prefix}${r.label}`);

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
    expect(r.find((x) => x.label.startsWith("Explore — 관련"))?.status).toBe("done");
    expect(r.find((x) => x.label.startsWith("Plan"))?.status).toBe("running");
    expect(demoRows(4).find((x) => x.label.startsWith("Explore — 예시"))?.fresh).toBe(true);
    expect(demoRows(5).some((x) => x.fresh)).toBe(false);
  });

  it("경과 시간은 끝나면 멈춘다", () => {
    const at = (step: number) => demoRows(step).find((x) => x.label.startsWith("Explore — 관련"))?.elapsed;
    expect(at(6)).toBe(at(10));
    expect(demoRows(4)[0].elapsed).toBe("0m 36s");
  });

  it("한 바퀴 안에서 모든 단계가 그려진다", () => {
    for (let s = 0; s < DEMO_STEPS; s++) expect(demoRows(s).length).toBeGreaterThan(0);
  });
});
