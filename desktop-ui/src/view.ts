import { PR_ROWS } from "./format";
import { LANGS, lang, t, type Lang } from "./i18n";
import type { Node, Snapshot, Update } from "./types";

/** 새로 추가된 노드를 강조하는 시간. */
export const FLASH_MS = 1500;

/**
 * 단축키로 비교할 키 이름. Caps Lock이 켜져 있어도 되도록 글자는 소문자로 맞춘다.
 * 한글 입력 상태에서는 key가 낱자나 "Process"(입력기가 받음)로 오므로 자판의 자리(code)로 본다.
 */
export function shortcut({ key, code }: { key: string; code: string }): string {
  const letter = /^Key([A-Z])$/.exec(code)?.[1];
  if (letter && (key === "Process" || /^[ㄱ-ㅣ]$/.test(key))) return letter.toLowerCase();
  return key.length === 1 ? key.toLowerCase() : key;
}

export type Key = "up" | "down" | "left" | "right" | "toggleActive" | "cycleView" | "fold";

/** 트리 창의 보기 방식. v 키로 차례로 바꾼다. */
export type Mode = "tree" | "topdown" | "timeline" | "summary";
const NEXT_MODE: Record<Mode, Mode> = { tree: "topdown", topdown: "timeline", timeline: "summary", summary: "tree" };

export function modeLabel(mode: Mode): string {
  return t(`view.${mode}`);
}

export interface View {
  snapshot: Snapshot;
  activeOnly: boolean;
  mode: Mode;
  selected: string | null;
  collapsed: Set<string>;
  /** PR 목록을 펼친 노드 */
  prsOpen: Set<string>;
  flash: Map<string, number>; // id → 추가된 시각(ms)
  /** 언어 목록이 열려 있으면 그 안에서 고른 줄(LANGS에서의 위치) */
  langMenu: number | null;
}

export interface VNode {
  node: Node;
  children: VNode[];
  collapsed: boolean;
  hidden: number;
}

export function newView(snapshot: Snapshot, activeOnly: boolean): View {
  const v: View = {
    snapshot,
    activeOnly,
    mode: "tree",
    selected: snapshot.sessions[0]?.id ?? null,
    collapsed: new Set(),
    prsOpen: new Set(),
    flash: new Map(),
    langMenu: null,
  };
  fixSelection(v);
  return v;
}

/** 다른 폴더를 보여준다. 접힘·선택·강조는 새로 시작하고 보기 모드와 언어 목록은 유지한다. */
export function showProject(v: View, snapshot: Snapshot): View {
  return { ...newView(snapshot, v.activeOnly), mode: v.mode, langMenu: v.langMenu };
}

/** 언어 목록을 연다. 지금 언어에서 시작한다. */
export function openLangMenu(v: View): void {
  v.langMenu = LANGS.findIndex((l) => l.code === lang());
}

/** 언어 목록의 키. 언어를 골랐으면 돌려준다. 고르거나 닫는 키가 아니면 열어 둔다. */
export function langMenuKey(v: View, key: string): Lang | null {
  const at = v.langMenu;
  if (at === null) return null;
  const last = LANGS.length - 1;
  switch (key) {
    case "ArrowUp":
    case "k":
      v.langMenu = Math.max(0, at - 1);
      break;
    case "ArrowDown":
    case "j":
      v.langMenu = Math.min(last, at + 1);
      break;
    case "Home":
      v.langMenu = 0;
      break;
    case "End":
      v.langMenu = last;
      break;
    case "Enter":
    case " ":
      v.langMenu = null;
      return LANGS[at]?.code ?? null;
    case "Escape":
    case "Tab":
    case "g":
    case "q":
      v.langMenu = null;
      break;
  }
  return null;
}

/** 실행 중이거나 실행 중인 자손이 있는 노드. */
export function isActive(n: Node): boolean {
  return n.status === "Running" || n.children.some(isActive);
}

function shows(v: View, n: Node): boolean {
  return !v.activeOnly || isActive(n);
}

function countShown(v: View, nodes: Node[]): number {
  return nodes
    .filter((n) => shows(v, n))
    .reduce((sum, n) => sum + 1 + countShown(v, n.children), 0);
}

function build(v: View, nodes: Node[]): VNode[] {
  return nodes
    .filter((n) => shows(v, n))
    .map((n) => {
      const collapsed = n.children.length > 0 && v.collapsed.has(n.id);
      return {
        node: n,
        collapsed,
        hidden: collapsed ? countShown(v, n.children) : 0,
        children: collapsed ? [] : build(v, n.children),
      };
    });
}

/** 필터와 접힘을 적용한 숲. */
export function visibleForest(v: View): VNode[] {
  return build(v, v.snapshot.sessions);
}

/** 전위 순회: 화면 이동 순서. */
export function order(forest: VNode[]): VNode[] {
  const out: VNode[] = [];
  const walk = (ns: VNode[]) => {
    for (const n of ns) {
      out.push(n);
      walk(n.children);
    }
  };
  walk(forest);
  return out;
}

/** 보이는 숲 기준의 부모 id. */
export function parentOf(v: View, id: string): string | null {
  const walk = (ns: VNode[], parent: string | null): string | null | undefined => {
    for (const n of ns) {
      if (n.node.id === id) return parent;
      const r = walk(n.children, n.node.id);
      if (r !== undefined) return r;
    }
    return undefined;
  };
  return walk(visibleForest(v), null) ?? null;
}

export function handleKey(v: View, key: Key): void {
  if (key === "cycleView") {
    v.mode = NEXT_MODE[v.mode];
    return;
  }
  if (key === "toggleActive") {
    v.activeOnly = !v.activeOnly;
    fixSelection(v);
    return;
  }
  const rows = order(visibleForest(v));
  if (rows.length === 0) return;
  const found = rows.findIndex((r) => r.node.id === v.selected);
  const idx = found < 0 ? 0 : found;
  const row = rows[idx]!;
  if (v.mode === "topdown") {
    topdownKey(v, row, key);
    return;
  }
  let next: string | null | undefined;
  switch (key) {
    case "up":
      next = rows[idx - 1]?.node.id;
      break;
    case "down":
      next = rows[idx + 1]?.node.id;
      break;
    case "left":
      if (row.children.length > 0) {
        v.collapsed.add(row.node.id);
        return;
      }
      next = parentOf(v, row.node.id);
      break;
    case "right":
      if (row.collapsed) {
        v.collapsed.delete(row.node.id);
        return;
      }
      next = row.children[0]?.node.id;
      break;
  }
  if (next) v.selected = next;
}

/** 나무 보기의 키: ↑ 부모, ↓ 첫 자식, ←→ 같은 깊이의 옆 노드, Space 접기/펼치기. */
function topdownKey(v: View, row: VNode, key: Key): void {
  const id = row.node.id;
  let next: string | null | undefined;
  if (key === "fold") {
    if (row.children.length > 0) v.collapsed.add(id);
    else v.collapsed.delete(id);
  } else if (key === "up") {
    next = parentOf(v, id);
  } else if (key === "down") {
    next = row.children[0]?.node.id;
  } else {
    let level = visibleForest(v);
    while (level.length > 0) {
      const i = level.findIndex((n) => n.node.id === id);
      if (i >= 0) {
        next = level[key === "right" ? i + 1 : i - 1]?.node.id;
        break;
      }
      level = level.flatMap((n) => n.children);
    }
  }
  if (next) v.selected = next;
}

/** 새 스냅샷을 반영한다. 새 노드는 강조하고, 선택은 유지한다. */
export function applyUpdate(v: View, u: Update, now: number): void {
  const old = new Set(allIds(v.snapshot.sessions));
  for (const id of u.added) {
    if (!old.has(id)) v.flash.set(id, now);
  }
  v.snapshot = u.snapshot;
  for (const [id, t] of v.flash) {
    if (now - t >= FLASH_MS) v.flash.delete(id);
  }
  if (v.selected === null) v.selected = v.snapshot.sessions[0]?.id ?? null;
  fixSelection(v);
}

/** 작업하다가 입력을 기다리기 시작한 세션이 있는지. */
export function startedWaiting(prev: Snapshot, next: Snapshot): boolean {
  return next.sessions.some((s) => {
    const old = prev.sessions.find((o) => o.id === s.id);
    return s.waiting === true && old?.status === "Running" && !old.waiting;
  });
}

export function isFlashing(v: View, id: string, now: number): boolean {
  const t = v.flash.get(id);
  return t !== undefined && Math.max(0, now - t) < FLASH_MS;
}

/** 선택한 노드가 속한 세션. */
export function selectedSession(v: View): Node | null {
  if (v.selected === null) return null;
  const id = v.selected;
  return v.snapshot.sessions.find((s) => s.id === id || find(s.children, id) !== null) ?? null;
}

export function selectedNode(v: View): Node | null {
  return v.selected === null ? null : find(v.snapshot.sessions, v.selected);
}

/** 선택 노드가 보이지 않으면 가장 가까운 보이는 조상으로, 없으면 첫 행으로 옮긴다. */
function fixSelection(v: View): void {
  revealSelected(v);
  const visible = order(visibleForest(v)).map((r) => r.node.id);
  if (v.selected !== null && visible.includes(v.selected)) return;
  const path = v.selected === null ? null : ancestors(v.snapshot.sessions, v.selected);
  const fallback =
    path?.reverse().find((a) => visible.includes(a)) ?? visible[0] ?? null;
  v.selected = fallback;
}

/** 선택된 노드가 접힌 조상 아래에 있으면 조상을 펼친다. */
function revealSelected(v: View): void {
  if (v.selected === null) return;
  const path = ancestors(v.snapshot.sessions, v.selected);
  if (!path) return;
  for (const a of path) v.collapsed.delete(a);
}

/** id 노드의 조상 id 목록(루트부터). 노드가 없으면 null. */
function ancestors(nodes: Node[], id: string): string[] | null {
  for (const n of nodes) {
    if (n.id === id) return [];
    const path = ancestors(n.children, id);
    if (path) {
      path.unshift(n.id);
      return path;
    }
  }
  return null;
}

function find(nodes: Node[], id: string): Node | null {
  for (const n of nodes) {
    if (n.id === id) return n;
    const r = find(n.children, id);
    if (r) return r;
  }
  return null;
}

function allIds(nodes: Node[]): string[] {
  return nodes.flatMap((n) => [n.id, ...allIds(n.children)]);
}

/** id 노드를 선택하고 접기/펼치기를 바꾼다. 자식이 없으면 선택만 한다. */
export function toggleCollapse(v: View, id: string): void {
  v.selected = id;
  const n = find(v.snapshot.sessions, id);
  if (!n || n.children.length === 0) return;
  if (v.collapsed.has(id)) v.collapsed.delete(id);
  else v.collapsed.add(id);
  fixSelection(v);
}

/** 상세 패널에 보이는 PR 주소. 최근 것부터. 접혀 있으면 비어 있다. */
export function shownPrs(v: View): string[] {
  const n = selectedNode(v);
  const prs = n?.prs ?? [];
  return n && (prs.length <= PR_ROWS || v.prsOpen.has(n.id)) ? [...prs].reverse() : [];
}

/** 선택한 노드의 PR 목록을 펼치거나 접는다. 접을 만큼 많지 않으면 그대로 둔다. */
export function togglePrs(v: View): void {
  const n = selectedNode(v);
  if (!n || (n.prs ?? []).length <= PR_ROWS) return;
  if (!v.prsOpen.delete(n.id)) v.prsOpen.add(n.id);
}

export interface Row {
  v: VNode;
  /** TUI와 같은 트리 접두어: "├─ ", "│  └─ " 등. 세션(루트)은 빈 문자열. */
  prefix: string;
}

/** 보이는 숲을 화면 행 목록으로 편다(전위 순회). */
export function rows(forest: VNode[]): Row[] {
  const out: Row[] = [];
  const walk = (ns: VNode[], indent: string, root: boolean) => {
    ns.forEach((n, i) => {
      const last = i === ns.length - 1;
      const branch = root ? "" : last ? "└─ " : "├─ ";
      out.push({ v: n, prefix: indent + branch });
      walk(n.children, root ? "" : indent + (last ? "   " : "│  "), false);
    });
  };
  walk(forest, "", true);
  return out;
}
