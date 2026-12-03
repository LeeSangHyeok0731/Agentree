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
});
