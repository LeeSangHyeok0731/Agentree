import type { Model } from "./demo";
import type ko from "../messages/ko.json";
import { formatElapsed } from "./format";
import type { Label, Task } from "./sample";

export type Status = "running" | "done" | "ended";
export type View = "tree" | "timeline" | "summary";

/** 대화 한 줄. say는 messages의 talk에 있는 문구, spawn은 띄운 서브에이전트의 id, text는 번역하지 않는 도구 호출. */
export type Talk = { who: "user" | "claude" | "tool" } & (
  | { say: keyof typeof ko.talk }
  | { spawn: string }
  | { text: string }
);

export interface PNode extends Label {
  id: string;
  parent: string | null;
  model: Model;
  status: Status;
  /** 시작·끝 시각(초). 끝나지 않았으면 end는 null이고 지금(NOW)까지로 본다. */
  start: number;
  end: number | null;
  tools: [string, number][];
  /** [서버, 도구, 횟수] */
  mcp: [string, string, number][];
  skills: string[];
  /** [이벤트, 실행 횟수, 실패 횟수] */
  hooks: [string, number, number][];
  talk: Talk[];
}

/** 데모 속 지금 시각(초) */
const NOW = 760;

// 가짜 데이터. 실행 중 세션 s1과, 전체 보기에서만 보이는 끝난 세션 s0.
const NODES: PNode[] = [
  {
    id: "s1",
    parent: null,
    model: "opus",
    kind: null,
    task: "login",
    status: "running",
    start: 0,
    end: null,
    tools: [["Task", 5], ["Read", 9], ["Edit", 6], ["Bash", 3]],
    mcp: [],
    skills: [],
    hooks: [["PostToolUse", 23, 0]],
    talk: [
      { who: "user", say: "loginAsk" },
      { who: "claude", say: "loginStart" },
      { who: "tool", spawn: "a" },
      { who: "tool", spawn: "b" },
      { who: "claude", say: "loginBuilt" },
    ],
  },
  {
    id: "a",
    parent: "s1",
    model: "haiku",
    kind: "Explore",
    task: "find",
    status: "done",
    start: 20,
    end: 160,
    tools: [["Grep", 6], ["Glob", 3], ["Read", 11]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", say: "findAsk" },
      { who: "tool", say: "findGrep" },
      { who: "tool", text: "Read  src/auth/session.ts" },
      { who: "claude", say: "findAnswer" },
    ],
  },
  {
    id: "b",
    parent: "s1",
    model: "opus",
    kind: "Plan",
    task: "plan",
    status: "done",
    start: 40,
    end: 400,
    tools: [["Task", 2], ["Read", 7]],
    mcp: [["github", "search_code", 2]],
    skills: ["writing-plans"],
    hooks: [["PreToolUse", 9, 1]],
    talk: [
      { who: "user", say: "planAsk" },
      { who: "tool", spawn: "b1" },
      { who: "tool", spawn: "b2" },
      { who: "claude", say: "planAnswer" },
    ],
  },
  {
    id: "b1",
    parent: "b",
    model: "sonnet",
    kind: "general-purpose",
    task: "draft",
    status: "done",
    start: 120,
    end: 380,
    tools: [["Read", 5], ["Write", 2], ["Edit", 4]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", say: "draftAsk" },
      { who: "tool", text: "Write  src/auth/password.ts" },
      { who: "tool", text: "Edit  src/routes/auth.ts" },
      { who: "claude", say: "draftAnswer" },
    ],
  },
  {
    id: "b2",
    parent: "b",
    model: "sonnet",
    kind: "Explore",
    task: "examples",
    status: "done",
    start: 130,
    end: 260,
    tools: [["WebSearch", 2], ["Read", 3]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", say: "examplesAsk" },
      { who: "tool", text: "WebSearch  express cookie session sameSite" },
      { who: "claude", say: "examplesAnswer" },
    ],
  },
  {
    id: "c",
    parent: "s1",
    model: "sonnet",
    kind: "general-purpose",
    task: "tests",
    status: "running",
    start: 420,
    end: null,
    tools: [["Read", 4], ["Write", 1], ["Bash", 3]],
    mcp: [],
    skills: [],
    hooks: [["PostToolUse", 4, 1]],
    talk: [
      { who: "user", say: "testsAsk" },
      { who: "tool", text: "Write  test/login.test.ts" },
      { who: "tool", say: "testsRun" },
      { who: "claude", say: "testsAnswer" },
    ],
  },
  {
    id: "d",
    parent: "s1",
    model: "sonnet",
    kind: "code-reviewer",
    task: "review",
    status: "running",
    start: 600,
    end: null,
    tools: [["Read", 6], ["Grep", 2]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", say: "reviewAsk" },
      { who: "tool", text: "Read  src/routes/auth.ts" },
      { who: "claude", say: "reviewAnswer" },
    ],
  },
  {
    id: "s0",
    parent: null,
    model: "sonnet",
    kind: null,
    task: "readme",
    status: "ended",
    start: -5400,
    end: -4300,
    tools: [["Task", 1], ["Edit", 3]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", say: "readmeAsk" },
      { who: "tool", spawn: "e" },
      { who: "claude", say: "readmeAnswer" },
    ],
  },
  {
    id: "e",
    parent: "s0",
    model: "haiku",
    kind: "Explore",
    task: "docs",
    status: "done",
    start: -5350,
    end: -5200,
    tools: [["Glob", 2], ["Read", 4]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", say: "docsAsk" },
      { who: "claude", say: "docsAnswer" },
    ],
  },
];

const byId = (id: string) => NODES.find((n) => n.id === id) as PNode;
const kids = (id: string) => NODES.filter((n) => n.parent === id);
const descendants = (id: string): PNode[] => kids(id).flatMap((c) => [c, ...descendants(c.id)]);
const rootOf = (n: PNode): PNode => (n.parent ? rootOf(byId(n.parent)) : n);
const endOf = (n: PNode) => n.end ?? NOW;

/** id로 찾은 노드 (대화 속에서 띄운 서브에이전트) */
export const nodeOf = byId;
export const elapsedOf = (n: PNode) => formatElapsed(endOf(n) - n.start);

export interface PState {
  cursor: string;
  collapsed: string[];
  showAll: boolean;
  view: View;
  /** 대화 보기가 열려 있다 */
  talk: boolean;
}

export const START: PState = { cursor: "s1", collapsed: [], showAll: false, view: "tree", talk: false };

export type PKey = "up" | "down" | "left" | "right" | "all" | "view" | "enter" | "esc" | "reset";

const BY_KEY: Record<string, PKey> = {
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Enter: "enter",
  Escape: "esc",
  k: "up",
  j: "down",
  h: "left",
  l: "right",
  a: "all",
  v: "view",
  q: "reset",
};
// 한글 자판에서는 key가 "ㅓ"처럼 오므로 물리 키(code)도 본다.
const BY_CODE: Record<string, PKey> = {
  KeyK: "up",
  KeyJ: "down",
  KeyH: "left",
  KeyL: "right",
  KeyA: "all",
  KeyV: "view",
  KeyQ: "reset",
};

export function keyOf(key: string, code = ""): PKey | null {
  return BY_KEY[key] ?? BY_KEY[key.toLowerCase()] ?? BY_CODE[code] ?? null;
}

export interface PRow {
  node: PNode;
  /** TUI와 같은 가지 그림 */
  prefix: string;
  hasChildren: boolean;
  collapsed: boolean;
  /** 접혀서 안 보이는 줄 수 */
  hidden: number;
  elapsed: string;
}

export function rows(s: PState): PRow[] {
  const out: PRow[] = [];
  const walk = (n: PNode, last: boolean[]) => {
    const prefix =
      last.length === 0
        ? ""
        : last
            .slice(0, -1)
            .map((l) => (l ? "   " : "│  "))
            .join("") + (last.at(-1) ? "└─ " : "├─ ");
    const ch = kids(n.id);
    const collapsed = ch.length > 0 && s.collapsed.includes(n.id);
    out.push({
      node: n,
      prefix,
      hasChildren: ch.length > 0,
      collapsed,
      hidden: collapsed ? descendants(n.id).length : 0,
      elapsed: elapsedOf(n),
    });
    if (!collapsed) ch.forEach((c, i) => walk(c, [...last, i === ch.length - 1]));
  };
  NODES.filter((n) => n.parent === null && (s.showAll || n.status === "running")).forEach((r) => walk(r, []));
  return out;
}

const VIEWS: View[] = ["tree", "timeline", "summary"];

export function press(s: PState, key: PKey): PState {
  if (key === "reset") return START;
  if (s.talk) return key === "esc" ? { ...s, talk: false } : s;
  const list = rows(s);
  const i = Math.max(0, list.findIndex((r) => r.node.id === s.cursor));
  const cur = list[i];
  switch (key) {
    case "up":
      return { ...s, cursor: list[Math.max(0, i - 1)].node.id };
    case "down":
      return { ...s, cursor: list[Math.min(list.length - 1, i + 1)].node.id };
    case "left":
      if (cur.hasChildren && !cur.collapsed) return { ...s, collapsed: [...s.collapsed, cur.node.id] };
      return cur.node.parent ? { ...s, cursor: cur.node.parent } : s;
    case "right":
      return cur.collapsed ? { ...s, collapsed: s.collapsed.filter((id) => id !== cur.node.id) } : s;
    case "all": {
      const next = { ...s, showAll: !s.showAll };
      const after = rows(next);
      return after.some((r) => r.node.id === s.cursor) ? next : { ...next, cursor: after[0].node.id };
    }
    case "view":
      return { ...s, view: VIEWS[(VIEWS.indexOf(s.view) + 1) % VIEWS.length] };
    case "enter":
      return { ...s, talk: true };
    default:
      return s;
  }
}

/** 줄 클릭 */
export function select(s: PState, id: string): PState {
  return { ...s, cursor: id, talk: false };
}

/** 줄 더블클릭: 자식이 있으면 접고 펼친다 */
export function toggle(s: PState, id: string): PState {
  if (kids(id).length === 0) return select(s, id);
  const collapsed = s.collapsed.includes(id) ? s.collapsed.filter((x) => x !== id) : [...s.collapsed, id];
  return { ...s, cursor: id, collapsed, talk: false };
}

export interface TRow extends PRow {
  /** 자기 세션의 첫 서브에이전트 시작 ~ 마지막 끝을 0~1로 놓은 막대. 세션 줄은 null. */
  bar: { from: number; to: number } | null;
}

export function timeline(s: PState): TRow[] {
  return rows(s).map((r) => {
    if (r.node.parent === null) return { ...r, bar: null };
    const subs = descendants(rootOf(r.node).id);
    const begin = Math.min(...subs.map((n) => n.start));
    const span = Math.max(Math.max(...subs.map(endOf)) - begin, 1);
    return { ...r, bar: { from: (r.node.start - begin) / span, to: (endOf(r.node) - begin) / span } };
  });
}

export interface PSummary {
  /** 세션 제목 */
  session: Task;
  agents: number;
  peak: number;
  depth: number;
  models: { model: Model; count: number }[];
  running: number;
  done: number;
}

/** 요약 보기: 커서가 있는 세션의 통계 */
export function summary(s: PState): PSummary {
  const root = rootOf(byId(s.cursor));
  const subs = descendants(root.id);
  const peak = Math.max(0, ...subs.map((t) => subs.filter((n) => n.start <= t.start && endOf(n) > t.start).length));
  const depthOf = (n: PNode): number => (n.parent ? 1 + depthOf(byId(n.parent)) : 0);
  const models = (["opus", "sonnet", "haiku"] as Model[])
    .map((model) => ({ model, count: subs.filter((n) => n.model === model).length }))
    .filter((m) => m.count > 0);
  const running = subs.filter((n) => n.status === "running").length;
  return {
    session: root.task,
    agents: subs.length,
    peak,
    depth: Math.max(0, ...subs.map(depthOf)),
    models,
    running,
    done: subs.length - running,
  };
}
