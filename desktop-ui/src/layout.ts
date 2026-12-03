import { hierarchy, tree } from "d3-hierarchy";
import type { VNode } from "./view";

export interface Placed {
  v: VNode;
  x: number;
  y: number;
  parentId: string | null;
}
export interface Layout {
  nodes: Placed[];
  width: number;
  height: number;
}

interface Item {
  v: VNode | null; // null: 보이지 않는 가상 루트
  kids: Item[];
}

function toItem(v: VNode): Item {
  return { v, kids: v.children.map(toItem) };
}

/** forest를 위에서 아래로 뻗는 트리로 배치한다. x는 노드의 가로 중심, y는 윗변. */
export function layoutForest(
  forest: VNode[],
  opts: { dx?: number; dy?: number; pad?: number } = {},
): Layout {
  const dx = opts.dx ?? 76;
  const dy = opts.dy ?? 56;
  const pad = opts.pad ?? 40;
  if (forest.length === 0) return { nodes: [], width: pad * 2, height: pad * 2 };

  const root = hierarchy<Item>({ v: null, kids: forest.map(toItem) }, (i) => i.kids);
  tree<Item>().nodeSize([dx, dy])(root);

  const all = root.descendants().filter((d) => d.data.v !== null);
  const minX = Math.min(...all.map((d) => d.x ?? 0));
  const nodes: Placed[] = all.map((d) => ({
    v: d.data.v!,
    x: (d.x ?? 0) - minX + pad,
    y: (d.depth - 1) * dy + pad,
    parentId: d.depth === 1 ? null : d.parent!.data.v!.node.id,
  }));
  const maxX = Math.max(...nodes.map((n) => n.x));
  const maxY = Math.max(...nodes.map((n) => n.y));
  return { nodes, width: maxX + pad, height: maxY + pad };
}
