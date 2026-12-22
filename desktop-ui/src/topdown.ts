import type { VNode } from "./view";

/** 상자 크기(px). 글이 길면 CSS가 …로 줄인다. */
export const BOX_W = 128;
export const BOX_H = 44;
/** 다음 깊이까지의 세로 간격. 연결선이 지나간다. */
const DROP = 28;
/** 형제 상자 사이, 세션 나무 사이의 가로 간격. */
const GAP = 12;
const ROOT_GAP = 28;

export interface Placed {
  v: VNode;
  parent: string | null;
  /** 상자의 왼쪽 위 */
  x: number;
  y: number;
}

export interface Layout {
  boxes: Placed[];
  /** 부모에서 자식들로 갈라지는 선(SVG path) */
  lines: string[];
  width: number;
  height: number;
}

/** 자기 왼쪽 변을 0으로 둔 하위 나무. outline은 깊이별 [왼쪽, 오른쪽] 윤곽. */
interface Sub {
  v: VNode;
  kids: { at: number; sub: Sub }[];
  outline: [number, number][];
}

/** 형제끼리 모든 깊이에서 GAP이 남을 때까지만 붙이고, 부모를 자식들 가운데 위에 둔다. */
function measure(v: VNode): Sub {
  const below: [number, number][] = [];
  const kids = v.children.map((c) => {
    const sub = measure(c);
    const shared = Math.min(below.length, sub.outline.length);
    let at = shared === 0 ? 0 : -Infinity;
    for (let i = 0; i < shared; i++) at = Math.max(at, below[i]![1] + GAP - sub.outline[i]![0]);
    sub.outline.forEach(([l, r], i) => {
      if (below[i]) below[i]![1] = r + at;
      else below.push([l + at, r + at]);
    });
    return { at, sub };
  });
  const mid = (kids.at(-1)?.at ?? 0) / 2; // 첫 자식은 0에 있다
  for (const k of kids) k.at -= mid;
  return { v, kids, outline: [[0, BOX_W], ...below.map(([l, r]): [number, number] => [l - mid, r - mid])] };
}

/** 세션을 맨 위에 두고 아래로 펼친다. 세션마다 나무 하나씩 옆으로 놓는다. */
export function layout(forest: VNode[]): Layout {
  const out: Layout = { boxes: [], lines: [], width: 0, height: 0 };
  const place = (s: Sub, x: number, y: number, parent: string | null): void => {
    out.boxes.push({ v: s.v, parent, x, y });
    out.height = Math.max(out.height, y + BOX_H);
    if (s.kids.length === 0) return;
    const center = (left: number) => left + BOX_W / 2;
    const bend = y + BOX_H + DROP / 2;
    const childY = y + BOX_H + DROP;
    const xs = s.kids.map((k) => center(x + k.at));
    out.lines.push(
      `M${center(x)} ${y + BOX_H}V${bend}M${xs[0]} ${bend}H${xs.at(-1)}` + xs.map((c) => `M${c} ${bend}V${childY}`).join(""),
    );
    for (const k of s.kids) place(k.sub, x + k.at, childY, s.v.node.id);
  };
  forest.forEach((v, i) => {
    const sub = measure(v);
    const start = i === 0 ? 0 : out.width + ROOT_GAP;
    const left = Math.min(...sub.outline.map((o) => o[0]));
    const right = Math.max(...sub.outline.map((o) => o[1]));
    place(sub, start - left, 0, null);
    out.width = start + right - left;
  });
  return out;
}

export interface Pane {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** 상자가 창 안에 다 보이는지. */
export function inside(box: Pane, pane: Pane): boolean {
  return box.left >= pane.left && box.right <= pane.right && box.top >= pane.top && box.bottom <= pane.bottom;
}
