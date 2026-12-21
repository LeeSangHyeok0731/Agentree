import type { Model } from "./demo";
import { formatElapsed } from "./format";

export type Status = "running" | "done" | "ended";
export type View = "tree" | "timeline" | "summary";

export interface Talk {
  who: "user" | "claude" | "tool";
  text: string;
}

export interface PNode {
  id: string;
  parent: string | null;
  model: Model;
  /** 세션은 제목, 서브에이전트는 "종류 — 맡은 일" */
  label: string;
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
    label: "로그인 기능 추가",
    status: "running",
    start: 0,
    end: null,
    tools: [["Task", 5], ["Read", 9], ["Edit", 6], ["Bash", 3]],
    mcp: [],
    skills: [],
    hooks: [["PostToolUse", 23, 0]],
    talk: [
      { who: "user", text: "로그인 기능을 추가해 줘. 이메일과 비밀번호로 로그인하고, 세션은 쿠키로 유지해." },
      { who: "claude", text: "먼저 관련 파일을 찾고 작업 순서를 정하겠습니다." },
      { who: "tool", text: "Task  Explore — 관련 파일 탐색" },
      { who: "tool", text: "Task  Plan — 작업 순서 설계" },
      { who: "claude", text: "구현을 마쳤습니다. 테스트 작성과 변경 검토를 맡깁니다." },
    ],
  },
  {
    id: "a",
    parent: "s1",
    model: "haiku",
    label: "Explore — 관련 파일 탐색",
    status: "done",
    start: 20,
    end: 160,
    tools: [["Grep", 6], ["Glob", 3], ["Read", 11]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", text: "로그인과 관련된 파일을 찾아 줘. 라우터, 세션 처리, 테스트가 어디 있는지 알려 줘." },
      { who: "tool", text: 'Grep  "session" src/  → 14건' },
      { who: "tool", text: "Read  src/auth/session.ts" },
      {
        who: "claude",
        text: "관련 파일은 src/routes/auth.ts, src/auth/session.ts, test/auth.test.ts 셋입니다. 세션은 아직 메모리에만 저장합니다.",
      },
    ],
  },
  {
    id: "b",
    parent: "s1",
    model: "opus",
    label: "Plan — 작업 순서 설계",
    status: "done",
    start: 40,
    end: 400,
    tools: [["Task", 2], ["Read", 7]],
    mcp: [["github", "search_code", 2]],
    skills: ["writing-plans"],
    hooks: [["PreToolUse", 9, 1]],
    talk: [
      { who: "user", text: "찾은 파일을 바탕으로 로그인 구현 순서를 세워 줘." },
      { who: "tool", text: "Task  general-purpose — 초안 작성" },
      { who: "tool", text: "Task  Explore — 예시 조사" },
      { who: "claude", text: "1) 비밀번호 해시 2) 로그인 라우트 3) 쿠키 세션 4) 테스트 순서로 진행합니다." },
    ],
  },
  {
    id: "b1",
    parent: "b",
    model: "sonnet",
    label: "general-purpose — 초안 작성",
    status: "done",
    start: 120,
    end: 380,
    tools: [["Read", 5], ["Write", 2], ["Edit", 4]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", text: "계획의 1~3단계 초안 코드를 작성해 줘." },
      { who: "tool", text: "Write  src/auth/password.ts" },
      { who: "tool", text: "Edit  src/routes/auth.ts" },
      { who: "claude", text: "해시와 로그인 라우트 초안을 만들었습니다. 쿠키 옵션은 검토가 필요합니다." },
    ],
  },
  {
    id: "b2",
    parent: "b",
    model: "sonnet",
    label: "Explore — 예시 조사",
    status: "done",
    start: 130,
    end: 260,
    tools: [["WebSearch", 2], ["Read", 3]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", text: "쿠키 세션 설정 예시를 찾아 줘." },
      { who: "tool", text: "WebSearch  express cookie session sameSite" },
      { who: "claude", text: "httpOnly, secure, sameSite=lax를 함께 쓰는 예시가 많습니다." },
    ],
  },
  {
    id: "c",
    parent: "s1",
    model: "sonnet",
    label: "general-purpose — 테스트 작성",
    status: "running",
    start: 420,
    end: null,
    tools: [["Read", 4], ["Write", 1], ["Bash", 3]],
    mcp: [],
    skills: [],
    hooks: [["PostToolUse", 4, 1]],
    talk: [
      { who: "user", text: "로그인 성공·실패, 세션 만료 테스트를 작성하고 돌려 줘." },
      { who: "tool", text: "Write  test/login.test.ts" },
      { who: "tool", text: "Bash  npm test  → 2개 실패" },
      { who: "claude", text: "실패한 두 테스트를 고치는 중입니다." },
    ],
  },
  {
    id: "d",
    parent: "s1",
    model: "sonnet",
    label: "code-reviewer — 변경 검토",
    status: "running",
    start: 600,
    end: null,
    tools: [["Read", 6], ["Grep", 2]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", text: "이번 변경을 검토하고 보안 문제가 있으면 알려 줘." },
      { who: "tool", text: "Read  src/routes/auth.ts" },
      { who: "claude", text: "쿠키 설정을 보는 중입니다." },
    ],
  },
  {
    id: "s0",
    parent: null,
    model: "sonnet",
    label: "README 정리",
    status: "ended",
    start: -5400,
    end: -4300,
    tools: [["Task", 1], ["Edit", 3]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", text: "README의 설치 부분을 정리해 줘." },
      { who: "tool", text: "Task  Explore — 문서 구조 파악" },
      { who: "claude", text: "설치 표를 OS별로 나눴습니다." },
    ],
  },
  {
    id: "e",
    parent: "s0",
    model: "haiku",
    label: "Explore — 문서 구조 파악",
    status: "done",
    start: -5350,
    end: -5200,
    tools: [["Glob", 2], ["Read", 4]],
    mcp: [],
    skills: [],
    hooks: [],
    talk: [
      { who: "user", text: "docs 폴더 구조를 알려 줘." },
      { who: "claude", text: "docs 아래에 설계 문서 3개와 계획 9개가 있습니다." },
    ],
  },
];

const byId = (id: string) => NODES.find((n) => n.id === id) as PNode;
const kids = (id: string) => NODES.filter((n) => n.parent === id);
const descendants = (id: string): PNode[] => kids(id).flatMap((c) => [c, ...descendants(c.id)]);
const rootOf = (n: PNode): PNode => (n.parent ? rootOf(byId(n.parent)) : n);
const endOf = (n: PNode) => n.end ?? NOW;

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
  session: string;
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
    session: root.label,
    agents: subs.length,
    peak,
    depth: Math.max(0, ...subs.map(depthOf)),
    models,
    running,
    done: subs.length - running,
  };
}
