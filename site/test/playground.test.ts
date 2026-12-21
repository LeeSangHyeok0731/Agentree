import { describe, expect, it } from "vitest";
import { START, keyOf, press, rows, select, summary, timeline, toggle, type PKey, type PState } from "../lib/playground";

const run = (keys: PKey[], s: PState = START) => keys.reduce(press, s);
const ids = (s: PState) => rows(s).map((r) => r.node.id);

describe("rows", () => {
  it("처음에는 실행 중인 세션만, TUI와 같은 가지로 보인다", () => {
    expect(rows(START).map((r) => r.prefix + r.node.id)).toEqual([
      "s1",
      "├─ a",
      "├─ b",
      "│  ├─ b1",
      "│  └─ b2",
      "├─ c",
      "└─ d",
    ]);
  });

  it("전체 보기에서는 끝난 세션도 보인다", () => {
    expect(ids(run(["all"]))).toEqual(["s1", "a", "b", "b1", "b2", "c", "d", "s0", "e"]);
  });
});

describe("press", () => {
  it("위아래로 움직이고 끝에서 멈춘다", () => {
    expect(run(["down", "down"]).cursor).toBe("b");
    expect(run(["up"]).cursor).toBe("s1");
    expect(run(Array<PKey>(20).fill("down")).cursor).toBe("d");
  });

  it("←는 접고, 이미 접혔거나 자식이 없으면 부모로 간다. →는 펼친다", () => {
    const folded = run(["down", "down", "left"]);
    expect(folded.collapsed).toEqual(["b"]);
    expect(ids(folded)).toEqual(["s1", "a", "b", "c", "d"]);
    expect(rows(folded).find((r) => r.node.id === "b")?.hidden).toBe(2);
    expect(press(folded, "left").cursor).toBe("s1");
    expect(ids(press(folded, "right"))).toContain("b1");
    expect(run(["down", "left"]).cursor).toBe("s1");
  });

  it("전체 보기를 끄면, 안 보이게 된 줄에 있던 커서는 맨 위로 간다", () => {
    const onE = select(run(["all"]), "e");
    expect(press(onE, "all").cursor).toBe("s1");
  });

  it("v는 트리 → 타임라인 → 요약 → 트리", () => {
    expect(run(["view"]).view).toBe("timeline");
    expect(run(["view", "view"]).view).toBe("summary");
    expect(run(["view", "view", "view"]).view).toBe("tree");
  });

  it("대화가 열려 있으면 Esc로 닫고 q로 처음으로 가며, 다른 키는 무시한다", () => {
    const open = run(["down", "enter"]);
    expect(open.talk).toBe(true);
    expect(press(open, "down")).toBe(open);
    expect(press(open, "esc").talk).toBe(false);
    expect(press(open, "reset")).toEqual(START);
  });
});

describe("toggle", () => {
  it("더블클릭은 자식이 있으면 접고 펼치고, 없으면 고르기만 한다", () => {
    expect(toggle(START, "b").collapsed).toEqual(["b"]);
    expect(toggle(toggle(START, "b"), "b").collapsed).toEqual([]);
    expect(toggle(START, "a")).toEqual({ ...START, cursor: "a" });
  });
});

describe("keyOf", () => {
  it("화살표, vim 키, 한글 자판", () => {
    expect(keyOf("ArrowUp", "ArrowUp")).toBe("up");
    expect(keyOf("K", "KeyK")).toBe("up");
    expect(keyOf("ㅓ", "KeyJ")).toBe("down");
    expect(keyOf("Enter", "Enter")).toBe("enter");
    expect(keyOf("Escape", "Escape")).toBe("esc");
    expect(keyOf("x", "KeyX")).toBeNull();
  });
});

describe("timeline / summary", () => {
  it("세션 줄은 막대가 없고, 서브에이전트는 자기 세션 범위 안에서 그린다", () => {
    const t = timeline(START);
    expect(t[0].bar).toBeNull();
    expect(t[1].bar?.from).toBe(0);
    expect(t[1].bar?.to).toBeCloseTo(140 / 740);
    expect(t.at(-1)?.bar?.to).toBe(1);
  });

  it("요약은 커서가 있는 세션 기준", () => {
    expect(summary(START)).toEqual({
      session: "로그인 기능 추가",
      agents: 6,
      peak: 4,
      depth: 2,
      models: [
        { model: "opus", count: 1 },
        { model: "sonnet", count: 4 },
        { model: "haiku", count: 1 },
      ],
      running: 2,
      done: 4,
    });
    expect(summary(select(run(["all"]), "e"))).toMatchObject({ session: "README 정리", agents: 1 });
  });
});
