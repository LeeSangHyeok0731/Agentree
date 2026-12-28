import type { Message, Node, Snapshot, TreeEvent } from "./types";

/** 시각 문자열을 비교용 숫자로. 없거나 읽을 수 없으면 null. */
function time(s: string | null): number | null {
  if (s === null) return null;
  const t = Date.parse(s);
  return Number.isNaN(t) ? null : t;
}

function byId(a: Node, b: Node): number {
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
}

/** core session_order: 최신 시작이 먼저, 시작 시각 없는 것은 마지막, 같으면 id 순. */
export function sessionOrder(a: Node, b: Node): number {
  const ta = time(a.started_at);
  const tb = time(b.started_at);
  if (ta === null || tb === null) return ta === tb ? byId(a, b) : ta === null ? 1 : -1;
  return tb - ta || byId(a, b);
}

/** core child_order: 먼저 시작한 것이 먼저, 시작 시각 없는 것은 마지막, 같으면 id 순. */
export function childOrder(a: Node, b: Node): number {
  const ta = time(a.started_at);
  const tb = time(b.started_at);
  if (ta === null || tb === null) return ta === tb ? byId(a, b) : ta === null ? 1 : -1;
  return ta - tb || byId(a, b);
}

function findNode(nodes: Node[], id: string): Node | null {
  for (const n of nodes) {
    if (n.id === id) return n;
    const found = findNode(n.children, id);
    if (found) return found;
  }
  return null;
}

function removeNode(nodes: Node[], id: string): Node | null {
  const i = nodes.findIndex((n) => n.id === id);
  if (i >= 0) return nodes.splice(i, 1)[0] ?? null;
  for (const n of nodes) {
    const found = removeNode(n.children, id);
    if (found) return found;
  }
  return null;
}

function sortChildren(n: Node): void {
  n.children.sort(childOrder);
  for (const c of n.children) sortChildren(c);
}

/** core Snapshot::apply와 같은 규칙으로 이벤트를 반영한 새 스냅샷. 입력은 건드리지 않는다. */
export function applyEvents(prev: Snapshot, events: TreeEvent[]): Snapshot {
  const snap: Snapshot = structuredClone(prev);
  for (const ev of events) {
    switch (ev.type) {
      case "NodeAdded": {
        // 이미 있는 id면 이동: 떼어 내고 자식은 유지한 채 새 부모 아래에 붙인다
        const kept = removeNode(snap.sessions, ev.node.id)?.children ?? [];
        const node: Node = { ...ev.node, children: kept };
        if (ev.parent === null) snap.sessions.push(node);
        else findNode(snap.sessions, ev.parent)?.children.push(node);
        break;
      }
      case "NodeUpdated": {
        const n = findNode(snap.sessions, ev.node.id);
        if (n) {
          const children = n.children;
          Object.assign(n, ev.node, { children });
        }
        break;
      }
      case "ParseWarning":
        snap.warnings = ev.count;
        break;
    }
  }
  snap.sessions.sort(sessionOrder);
  for (const s of snap.sessions) sortChildren(s);
  return snap;
}

/** 받은 메시지를 어떻게 다룰지. 순번이 끊긴 patch는 전체 상태를 다시 받아야 한다. */
export type Step =
  | { kind: "full"; project: string; snapshot: Snapshot; loading: boolean }
  | { kind: "patch"; project: string; events: TreeEvent[]; added: string[] }
  | { kind: "ignore" }
  | { kind: "resync" };

/** lastSeq: 마지막으로 반영한 메시지의 순번(아직 없으면 -1). */
export function classify(msg: Message, lastSeq: number): Step {
  if (msg.seq <= lastSeq) return { kind: "ignore" };
  if (msg.kind === "full") return { kind: "full", project: msg.project, snapshot: msg.snapshot, loading: msg.loading };
  if (msg.seq !== lastSeq + 1) return { kind: "resync" };
  return { kind: "patch", project: msg.project, events: msg.events, added: msg.added };
}
