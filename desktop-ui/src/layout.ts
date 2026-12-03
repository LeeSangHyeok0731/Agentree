import { hierarchy, tree } from "d3-hierarchy";
import { shortModel, statusSymbol } from "./format";
import type { VNode } from "./view";

/** 노드 상자 높이. */
export const NODE_H = 24;
/** 세션 제목은 이 글자 수에서 자른다. */
export const TITLE_MAX = 12;
/** 이웃한 노드 사이 최소 여백. */
const GAP = 12;

/** 고정폭 글꼴 기준의 대략적인 글자 폭(px). 한글 등 넓은 글자는 두 배다. */
export function textWidth(s: string, px: number): number {
  let w = 0;
  for (const c of s) w += c.codePointAt(0)! > 0x2e80 ? px : px * 0.6;
  return w;
}

export function clip(s: string, max: number): string {
  const cs = [...s];
  return cs.length > max ? cs.slice(0, max).join("") + "…" : s;
}

/** 상자 안 글자: "{기호} {짧은 모델}". */
export function nodeLabel(v: VNode): string {
  const n = v.node;
  return `${statusSymbol(n)} ${n.model ? shortModel(n.model) : "?"}`;
}

/** 상자 폭. */
export function boxWidth(v: VNode): number {
  return Math.max(56, Math.ceil(textWidth(nodeLabel(v), 12)) + 18);
}

/** 상자와 그 아래 제목, 접힘 표시까지 차지하는 가로 폭. */
export function footprint(v: VNode): number {
  let w = boxWidth(v);
  if (v.node.kind === "Session" && v.node.title) {
    w = Math.max(w, Math.ceil(textWidth(clip(v.node.title, TITLE_MAX), 11)) + 4);
  }
  if (v.collapsed) w += 2 * 28; // 오른쪽 아래 "+N" 자리 (가운데 정렬이라 양쪽으로)
  return w;
}

export interface Placed {
  v: VNode;
  x: number;
  y: number;
  parentId: string | null;
  /** 차지하는 가로 폭(footprint) */
  w: number;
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

/**
 * forest를 위에서 아래로 뻗는 트리로 배치한다. x는 노드의 가로 중심, y는 윗변.
 * 이웃한 노드는 각자의 폭(footprint)만큼 떨어뜨려 겹치지 않게 한다.
 */
export function layoutForest(
  forest: VNode[],
  opts: { dy?: number; pad?: number } = {},
): Layout {
  const dy = opts.dy ?? 60;
  const pad = opts.pad ?? 40;
  if (forest.length === 0) return { nodes: [], width: pad * 2, height: pad * 2 };

  const root = hierarchy<Item>({ v: null, kids: forest.map(toItem) }, (i) => i.kids);
  const fp = (i: Item) => (i.v ? footprint(i.v) : 0);
  // nodeSize의 가로 단위를 1px로 두고, separation이 실제 중심 간 거리를 정한다
  tree<Item>()
    .nodeSize([1, dy])
    .separation((a, b) => (fp(a.data) + fp(b.data)) / 2 + (a.parent === b.parent ? GAP : GAP * 2))(root);

  const all = root.descendants().filter((d) => d.data.v !== null);
  const minX = Math.min(...all.map((d) => (d.x ?? 0) - fp(d.data) / 2));
  const nodes: Placed[] = all.map((d) => ({
    v: d.data.v!,
    x: (d.x ?? 0) - minX + pad,
    y: (d.depth - 1) * dy + pad,
    parentId: d.depth === 1 ? null : d.parent!.data.v!.node.id,
    w: fp(d.data),
  }));
  const maxX = Math.max(...nodes.map((n) => n.x + n.w / 2));
  const maxY = Math.max(...nodes.map((n) => n.y));
  return { nodes, width: maxX + pad, height: maxY + pad };
}
