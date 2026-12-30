import { describe, expect, it } from "vitest";
import type { Node, Snapshot, Status, Kind } from "../src/types";
import {
  FLASH_MS,
  applyUpdate,
  handleKey,
  isFlashing,
  newView,
  order,
  rows,
  selectedNode,
  toggleCollapse,
  visibleForest,
  type Key,
  type View,
  shortcut,
} from "../src/view";

function node(
  id: string,
  kind: Kind,
  status: Status,
  children: Node[] = [],
): Node {
  return {
    id,
    kind,
    model: null,
    model_history: [],
    title: null,
    agent_type: null,
    description: null,
    status,
    started_at: null,
    last_active_at: null,
    orphan: false,
    children,
  };
}

/**
 * s1(Ended) ─┬ a1(Done) ── a2(Running)
 *            └ a3(Done)
 * s2(Running)
 * s3(Ended) ── b1(Done)
 */
function mixedSnapshot(a2Status: Status = "Running"): Snapshot {
  const a2 = node("a2", "Subagent", a2Status);
  const a1 = node("a1", "Subagent", "Done", [a2]);
  const a3 = node("a3", "Subagent", "Done");
  const s1 = node("s1", "Session", "Ended", [a1, a3]);
  const s2 = node("s2", "Session", "Running");
  const b1 = node("b1", "Subagent", "Done");
  const s3 = node("s3", "Session", "Ended", [b1]);
  return { sessions: [s1, s2, s3], warnings: 0 };
}

const ids = (v: View) => order(visibleForest(v)).map((r) => r.node.id);
const sel = (v: View) => selectedNode(v)?.id;
const press = (v: View, ...keys: Key[]) => keys.forEach((k) => handleKey(v, k));

describe("shortcut", () => {
  it("Caps Lock으로 온 대문자도 같은 키로 본다", () => {
    expect(["Q", "q", " ", "/"].map((key) => shortcut({ key, code: "" }))).toEqual(["q", "q", " ", "/"]);
  });
  it("이름이 있는 키는 그대로 둔다", () => {
    expect(["Escape", "ArrowUp"].map((key) => shortcut({ key, code: key }))).toEqual(["Escape", "ArrowUp"]);
  });
  it("한글 입력 상태에서는 자판의 자리로 본다", () => {
    expect(shortcut({ key: "ㅁ", code: "KeyA" })).toBe("a");
    expect(shortcut({ key: "ㅃ", code: "KeyQ" })).toBe("q");
    expect(shortcut({ key: "Process", code: "KeyV" })).toBe("v");
    // 다른 자판 배열의 글자는 자리가 아니라 글자로 본다
    expect(shortcut({ key: "a", code: "KeyQ" })).toBe("a");
    expect(shortcut({ key: "Process", code: "Enter" })).toBe("Process");
  });
});

describe("view", () => {
  it("active-only shows running nodes and ancestors, selecting s1", () => {
    const v = newView(mixedSnapshot(), true);
    expect(ids(v)).toEqual(["s1", "a1", "a2", "s2"]);
    expect(sel(v)).toBe("s1");
  });

  it("toggleActive switches between all and active-only", () => {
    const v = newView(mixedSnapshot(), true);
    press(v, "toggleActive");
    expect(v.activeOnly).toBe(false);
    expect(ids(v)).toEqual(["s1", "a1", "a2", "a3", "s2", "s3", "b1"]);
    press(v, "toggleActive");
    expect(ids(v)).toEqual(["s1", "a1", "a2", "s2"]);
  });

  it("hidden selection falls back to nearest visible ancestor or first row", () => {
    const v = newView(mixedSnapshot(), false);
    press(v, "down", "down", "down");
    expect(sel(v)).toBe("a3");
    press(v, "toggleActive");
    expect(sel(v)).toBe("s1");

    press(v, "toggleActive");
    for (let i = 0; i < 10; i++) press(v, "down");
    expect(sel(v)).toBe("b1");
    press(v, "toggleActive");
    expect(sel(v)).toBe("s1");
  });

  it("selection falls back after the selected node finishes", () => {
    const v = newView(mixedSnapshot(), true);
    press(v, "down", "down");
    expect(sel(v)).toBe("a2");
    applyUpdate(v, { snapshot: mixedSnapshot("Done"), project: "p", added: [] }, 0);
    expect(ids(v)).toEqual(["s2"]);
    expect(sel(v)).toBe("s2");
  });

  it("left/right collapse, expand and move", () => {
    const v = newView(mixedSnapshot(), false);
    press(v, "left");
    expect(ids(v)).toEqual(["s1", "s2", "s3", "b1"]);
    const s1 = visibleForest(v)[0]!;
    expect(s1.collapsed).toBe(true);
    expect(s1.hidden).toBe(3);
    press(v, "right");
    expect(ids(v)).toEqual(["s1", "a1", "a2", "a3", "s2", "s3", "b1"]);
    press(v, "right");
    expect(sel(v)).toBe("a1");
    press(v, "left");
    expect(visibleForest(v)[0]!.children[0]!.collapsed).toBe(true);
    press(v, "left");
    expect(sel(v)).toBe("s1");
  });

  it("up/down stop at the ends", () => {
    const v = newView(mixedSnapshot(), false);
    press(v, "up");
    expect(sel(v)).toBe("s1");
    for (let i = 0; i < 20; i++) press(v, "down");
    expect(sel(v)).toBe("b1");
  });

  it("flashes only new nodes", () => {
    const v = newView(mixedSnapshot(), false);
    const snap = mixedSnapshot();
    snap.sessions[1]!.children.push(node("n1", "Subagent", "Running"));
    applyUpdate(v, { snapshot: snap, project: "p", added: ["n1", "a3"] }, 1000);
    expect(isFlashing(v, "n1", 1000)).toBe(true);
    expect(isFlashing(v, "n1", 1000 + FLASH_MS)).toBe(false);
    expect(isFlashing(v, "a3", 1000)).toBe(false);
  });

  it("is empty with no running sessions in active-only mode", () => {
    const only = node("x", "Session", "Ended");
    const v = newView({ sessions: [only], warnings: 0 }, true);
    expect(order(visibleForest(v))).toEqual([]);
    expect(selectedNode(v)).toBeNull();
  });

  it("reveals the selection moved under a collapsed ancestor", () => {
    const v = newView(mixedSnapshot(), false);
    press(v, "down", "left", "down");
    expect(sel(v)).toBe("a3");
    // a3 moves under the collapsed a1
    const snap = mixedSnapshot();
    const a1 = snap.sessions[0]!.children[0]!;
    const a3 = snap.sessions[0]!.children.pop()!;
    a1.children.push(a3);
    applyUpdate(v, { snapshot: snap, project: "p", added: [] }, 0);
    expect(sel(v)).toBe("a3");
    expect(ids(v)).toContain("a3");
  });
});

describe("활성 필터와 키", () => {
  it("숨은 자식은 건너뛰고, 보이는 자식이 없으면 접지 않는다", () => {
    const snap: Snapshot = {
      sessions: [
        node("s", "Session", "Running", [
          node("d", "Subagent", "Done"),
          node("r", "Subagent", "Running"),
        ]),
      ],
      warnings: 0,
    };
    const v = newView(snap, true);
    press(v, "right");
    expect(sel(v)).toBe("r");

    const v2 = newView(
      {
        sessions: [
          node("s", "Session", "Running", [node("d", "Subagent", "Done")]),
          node("s2", "Session", "Running"),
        ],
        warnings: 0,
      },
      true,
    );
    press(v2, "left");
    expect(order(visibleForest(v2)).some((r) => r.collapsed)).toBe(false);
  });
});

describe("toggleCollapse", () => {
  it("selects the node and toggles its fold", () => {
    const v = newView(
      { sessions: [node("s1", "Session", "Running", [node("a1", "Subagent", "Done")])], warnings: 0 },
      false,
    );
    v.selected = "a1";
    toggleCollapse(v, "s1");
    expect(v.selected).toBe("s1");
    expect(order(visibleForest(v)).map((r) => r.node.id)).toEqual(["s1"]);
    toggleCollapse(v, "s1");
    expect(order(visibleForest(v)).map((r) => r.node.id)).toEqual(["s1", "a1"]);
    toggleCollapse(v, "a1");
    expect(v.selected).toBe("a1");
    expect(v.collapsed.size).toBe(0);
  });
});

describe("rows", () => {
  it("TUI와 같은 트리 접두어를 붙인다", () => {
    const v = newView(mixedSnapshot(), false);
    const got = rows(visibleForest(v)).map((r) => [r.v.node.id, r.prefix]);
    expect(got).toEqual([
      ["s1", ""],
      ["a1", "├─ "],
      ["a2", "│  └─ "],
      ["a3", "└─ "],
      ["s2", ""],
      ["s3", ""],
      ["b1", "└─ "],
    ]);
  });
});
