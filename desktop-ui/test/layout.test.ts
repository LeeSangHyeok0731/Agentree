import { describe, expect, it } from "vitest";
import type { Node } from "../src/types";
import type { VNode } from "../src/view";
import { layoutForest } from "../src/layout";

function vn(id: string, children: VNode[] = []): VNode {
  const node: Node = {
    id,
    kind: "Session",
    model: null,
    model_history: [],
    title: null,
    agent_type: null,
    description: null,
    status: "Running",
    started_at: null,
    last_active_at: null,
    orphan: false,
    children: [],
  };
  return { node, children, collapsed: false, hidden: 0 };
}

describe("layoutForest", () => {
  it("puts sessions on the same row with distinct x", () => {
    const l = layoutForest([vn("a"), vn("b")]);
    expect(l.nodes).toHaveLength(2);
    expect(l.nodes[0]!.y).toBe(l.nodes[1]!.y);
    expect(l.nodes[0]!.x).not.toBe(l.nodes[1]!.x);
    expect(l.nodes[0]!.parentId).toBeNull();
  });

  it("places a child dy below its parent", () => {
    const l = layoutForest([vn("a", [vn("c")])], { dy: 50, pad: 20 });
    const a = l.nodes.find((p) => p.v.node.id === "a")!;
    const c = l.nodes.find((p) => p.v.node.id === "c")!;
    expect(a.y).toBe(20);
    expect(c.y - a.y).toBe(50);
    expect(c.parentId).toBe("a");
  });

  it("keeps every x at or above pad and fits in width/height", () => {
    const f = [vn("a", [vn("b"), vn("c")]), vn("d")];
    const l = layoutForest(f, { pad: 30 });
    for (const p of l.nodes) {
      expect(p.x).toBeGreaterThanOrEqual(30);
      expect(p.x).toBeLessThan(l.width);
      expect(p.y).toBeLessThan(l.height);
    }
  });

  it("handles an empty forest", () => {
    const l = layoutForest([]);
    expect(l.nodes).toEqual([]);
    expect(l.width).toBeGreaterThan(0);
    expect(l.height).toBeGreaterThan(0);
  });

  it("keeps neighbours from overlapping, whatever their width", () => {
    const wide = vn("w");
    wide.node.title = "아주 길고 긴 세션 제목입니다";
    const l = layoutForest([vn("a", [vn("a1"), vn("a2"), vn("a3")]), wide, vn("b")]);
    const rows = new Map<number, typeof l.nodes>();
    for (const p of l.nodes) rows.set(p.y, [...(rows.get(p.y) ?? []), p]);
    for (const row of rows.values()) {
      const sorted = [...row].sort((a, b) => a.x - b.x);
      for (let i = 1; i < sorted.length; i++) {
        const a = sorted[i - 1]!;
        const b = sorted[i]!;
        expect(b.x - b.w / 2 - (a.x + a.w / 2)).toBeGreaterThanOrEqual(8);
      }
    }
    for (const p of l.nodes) {
      expect(p.x - p.w / 2).toBeGreaterThanOrEqual(40);
      expect(p.x + p.w / 2).toBeLessThanOrEqual(l.width - 40 + 0.001);
    }
  });
});
