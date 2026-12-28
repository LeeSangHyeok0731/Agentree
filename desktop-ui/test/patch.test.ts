import { describe, expect, it } from "vitest";
import { applyEvents, classify } from "../src/patch";
import type { Message, Node, Snapshot } from "../src/types";

function node(id: string, started: string | null, over: Partial<Node> = {}): Node {
  return {
    id,
    kind: "Subagent",
    model: null,
    model_history: [],
    title: null,
    agent_type: null,
    description: null,
    status: "Running",
    started_at: started,
    last_active_at: null,
    orphan: false,
    children: [],
    ...over,
  };
}

const T = (sec: number) => `2026-12-22T10:00:${String(sec).padStart(2, "0")}Z`;
const ids = (ns: Node[]) => ns.map((n) => n.id);

describe("이벤트 반영", () => {
  it("세션은 최신 시작 순, 자식은 먼저 시작한 순으로 붙는다", () => {
    const snap = applyEvents({ sessions: [], warnings: 0 }, [
      { type: "NodeAdded", parent: null, node: node("s1", T(1), { kind: "Session" }) },
      { type: "NodeAdded", parent: null, node: node("s2", T(5), { kind: "Session" }) },
      { type: "NodeAdded", parent: null, node: node("s0", null, { kind: "Session" }) },
      { type: "NodeAdded", parent: "s1", node: node("b", T(4)) },
      { type: "NodeAdded", parent: "s1", node: node("a", T(2)) },
    ]);
    expect(ids(snap.sessions)).toEqual(["s2", "s1", "s0"]);
    expect(ids(snap.sessions[1]!.children)).toEqual(["a", "b"]);
  });

  it("소수점 초가 섞여도 시각으로 비교한다", () => {
    const snap = applyEvents({ sessions: [], warnings: 0 }, [
      { type: "NodeAdded", parent: null, node: node("late", "2026-12-22T10:00:00.5Z") },
      { type: "NodeAdded", parent: null, node: node("early", "2026-12-22T10:00:00Z") },
    ]);
    expect(ids(snap.sessions)).toEqual(["late", "early"]);
  });

  it("갱신은 자식을 유지하고, 이미 있는 id의 추가는 이동이다", () => {
    const prev: Snapshot = {
      sessions: [
        node("s1", T(1), { children: [node("a", T(2), { children: [node("x", T(3))] })] }),
        node("s2", T(0)),
      ],
      warnings: 0,
    };
    const snap = applyEvents(prev, [
      { type: "NodeUpdated", node: node("a", T(2), { status: "Done" }) },
      { type: "NodeAdded", parent: "s2", node: node("a", T(2), { status: "Done" }) },
      { type: "ParseWarning", count: 3 },
    ]);
    const s1 = snap.sessions.find((s) => s.id === "s1")!;
    const s2 = snap.sessions.find((s) => s.id === "s2")!;
    expect(s1.children).toEqual([]);
    expect(s2.children[0]!.status).toBe("Done");
    expect(ids(s2.children[0]!.children)).toEqual(["x"]);
    expect(snap.warnings).toBe(3);
    // 입력은 그대로다
    expect(prev.sessions[0]!.children[0]!.status).toBe("Running");
  });
});

describe("켠 직후의 상태", () => {
  it("아직 읽는 중인지를 그대로 넘긴다", () => {
    const msg = (loading: boolean): Message => ({ kind: "full", seq: 0, project: "", snapshot: { sessions: [], warnings: 0 }, loading });
    expect(classify(msg(true), -1)).toMatchObject({ kind: "full", loading: true });
    expect(classify(msg(false), -1)).toMatchObject({ kind: "full", loading: false });
  });
});

describe("메시지 순번", () => {
  const full = (seq: number): Message => ({ kind: "full", seq, project: "p", snapshot: { sessions: [], warnings: 0 }, loading: false });
  const patch = (seq: number): Message => ({ kind: "patch", seq, project: "p", events: [], added: [] });

  it("이어지는 patch는 반영하고, 지난 것은 무시하고, 끊기면 다시 받는다", () => {
    expect(classify(full(0), -1).kind).toBe("full");
    expect(classify(patch(4), 3).kind).toBe("patch");
    expect(classify(patch(3), 3).kind).toBe("ignore");
    expect(classify(full(2), 3).kind).toBe("ignore");
    expect(classify(patch(6), 3).kind).toBe("resync");
    expect(classify(full(6), 3).kind).toBe("full");
  });
});
