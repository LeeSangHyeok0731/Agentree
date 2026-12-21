# 직접 해 보기(조작 데모) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 사이트의 "키" 구역을 키보드·마우스로 직접 조작할 수 있는 TUI 데모로 바꾼다.

**Architecture:** 상태 변화는 `site/lib/playground.ts`의 순수 함수(상태 + 키 → 다음 상태)로 두고 Vitest로 검사한다. 화면은 `site/components/Playground.tsx`(client). 문구는 `site/app/page.tsx`, 모양은 `site/app/globals.css`.

**Tech Stack:** Next.js 16 정적 내보내기, React 19, TypeScript, Vitest.

Spec: `docs/superpowers/specs/2026-12-21-site-redesign-design.md`의 "추가: 직접 해 보기".

## Global Constraints

- 한국어만, README체. 아래 문구를 그대로 쓴다.
- 서버 렌더와 첫 클라이언트 렌더가 같아야 한다(상태는 `START`에서 시작).
- 색은 기존 CSS 변수(`--panel`, `--border`, `--line`, `--dim`, `--accent`, `--opus`, `--sonnet`, `--haiku`)만 쓴다.
- 커밋 메시지는 한국어 `type(scope): 내용`, 공동저자 줄 없음.
- 명령은 `site/` 안에서: `npm test`, `npx tsc --noEmit`, `npm run build`.

---

### Task 1: 조작 상태 함수

**Files:**
- Create: `site/lib/playground.ts`
- Create: `site/test/playground.test.ts`

**Interfaces:**
- Consumes: `formatElapsed(seconds)` (`site/lib/format.ts`), `type Model` (`site/lib/demo.ts`)
- Produces: `START`, `press`, `select`, `toggle`, `keyOf`, `rows`, `timeline`, `summary`, `elapsedOf`, 타입 `PState`, `PKey`, `PNode`, `PRow`, `TRow`, `PSummary`

- [ ] **Step 1: 실패하는 테스트** — `site/test/playground.test.ts`

```ts
import { describe, expect, it } from "vitest";
import { START, keyOf, press, rows, select, summary, timeline, toggle, type PKey, type PState } from "../lib/playground";

const run = (keys: PKey[], s: PState = START) => keys.reduce(press, s);
const ids = (s: PState) => rows(s).map((r) => r.node.id);

describe("rows", () => {
  it("처음에는 실행 중인 세션만, TUI와 같은 가지로 보인다", () => {
    expect(rows(START).map((r) => r.prefix + r.node.id)).toEqual([
      "s1",
      "├─ a",
      "├─ b",
      "│  ├─ b1",
      "│  └─ b2",
      "├─ c",
      "└─ d",
    ]);
  });

  it("전체 보기에서는 끝난 세션도 보인다", () => {
    expect(ids(run(["all"]))).toEqual(["s1", "a", "b", "b1", "b2", "c", "d", "s0", "e"]);
  });
});

describe("press", () => {
  it("위아래로 움직이고 끝에서 멈춘다", () => {
    expect(run(["down", "down"]).cursor).toBe("b");
    expect(run(["up"]).cursor).toBe("s1");
    expect(run(Array<PKey>(20).fill("down")).cursor).toBe("d");
  });

  it("←는 접고, 이미 접혔거나 자식이 없으면 부모로 간다. →는 펼친다", () => {
    const folded = run(["down", "down", "left"]);
    expect(folded.collapsed).toEqual(["b"]);
    expect(ids(folded)).toEqual(["s1", "a", "b", "c", "d"]);
    expect(rows(folded).find((r) => r.node.id === "b")?.hidden).toBe(2);
    expect(press(folded, "left").cursor).toBe("s1");
    expect(ids(press(folded, "right"))).toContain("b1");
    expect(run(["down", "left"]).cursor).toBe("s1");
  });

  it("전체 보기를 끄면, 안 보이게 된 줄에 있던 커서는 맨 위로 간다", () => {
    const onE = select(run(["all"]), "e");
    expect(press(onE, "all").cursor).toBe("s1");
  });

  it("v는 트리 → 타임라인 → 요약 → 트리", () => {
    expect(run(["view"]).view).toBe("timeline");
    expect(run(["view", "view"]).view).toBe("summary");
    expect(run(["view", "view", "view"]).view).toBe("tree");
  });

  it("대화가 열려 있으면 Esc로 닫고 q로 처음으로 가며, 다른 키는 무시한다", () => {
    const open = run(["down", "enter"]);
    expect(open.talk).toBe(true);
    expect(press(open, "down")).toBe(open);
    expect(press(open, "esc").talk).toBe(false);
    expect(press(open, "reset")).toEqual(START);
  });
});

describe("toggle", () => {
  it("더블클릭은 자식이 있으면 접고 펼치고, 없으면 고르기만 한다", () => {
    expect(toggle(START, "b").collapsed).toEqual(["b"]);
    expect(toggle(toggle(START, "b"), "b").collapsed).toEqual([]);
    expect(toggle(START, "a")).toEqual({ ...START, cursor: "a" });
  });
});

describe("keyOf", () => {
  it("화살표, vim 키, 한글 자판", () => {
    expect(keyOf("ArrowUp", "ArrowUp")).toBe("up");
    expect(keyOf("K", "KeyK")).toBe("up");
    expect(keyOf("ㅓ", "KeyJ")).toBe("down");
    expect(keyOf("Enter", "Enter")).toBe("enter");
    expect(keyOf("Escape", "Escape")).toBe("esc");
    expect(keyOf("x", "KeyX")).toBeNull();
  });
});

describe("timeline / summary", () => {
  it("세션 줄은 막대가 없고, 서브에이전트는 자기 세션 범위 안에서 그린다", () => {
    const t = timeline(START);
    expect(t[0].bar).toBeNull();
    expect(t[1].bar?.from).toBe(0);
    expect(t[1].bar?.to).toBeCloseTo(140 / 740);
    expect(t.at(-1)?.bar?.to).toBe(1);
  });

  it("요약은 커서가 있는 세션 기준", () => {
    expect(summary(START)).toEqual({
      session: "로그인 기능 추가",
      agents: 6,
      peak: 4,
      depth: 2,
      models: [
        { model: "opus", count: 1 },
        { model: "sonnet", count: 4 },
        { model: "haiku", count: 1 },
      ],
      running: 2,
      done: 4,
    });
    expect(summary(select(run(["all"]), "e"))).toMatchObject({ session: "README 정리", agents: 1 });
  });
});
```

- [ ] **Step 2: 실패 확인** — `npm test` → `../lib/playground`가 없어 실패.

- [ ] **Step 3: 구현** — `site/lib/playground.ts`

```ts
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
```

- [ ] **Step 4: 통과 확인** — `npm test`, `npx tsc --noEmit`.

- [ ] **Step 5: 커밋**

```bash
git add site/lib/playground.ts site/test/playground.test.ts
git commit -m "feat(site): 조작 데모의 상태와 키 처리"
```

---

### Task 2: 조작 데모 화면과 "직접 해 보기" 구역

**Files:**
- Create: `site/components/Playground.tsx`
- Modify: `site/app/page.tsx`
- Modify: `site/app/globals.css`

**Interfaces:**
- Consumes: Task 1의 모든 export

- [ ] **Step 1: `site/components/Playground.tsx`**

```tsx
"use client";

import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import {
  START,
  elapsedOf,
  keyOf,
  press,
  rows,
  select,
  summary,
  timeline,
  toggle,
  type PKey,
  type PNode,
  type PState,
  type TRow,
} from "../lib/playground";

const MARK = { running: "●", done: "✓", ended: "○" } as const;
const STATUS = { running: "실행 중", done: "완료", ended: "종료" } as const;
const VIEW = { tree: "트리", timeline: "타임라인", summary: "요약" } as const;
const WHO = { user: "지시", claude: "Claude", tool: "도구" } as const;

/** 키 표. 키가 null이면 데모에서는 동작하지 않는 키(설명만). */
const KEY_ROWS: { keys: [string, PKey | null][]; desc: string }[] = [
  { keys: [["↑", "up"], ["↓", "down"]], desc: "이동 (j k)" },
  { keys: [["←", "left"], ["→", "right"]], desc: "접기 / 펼치기 (h l)" },
  { keys: [["a", "all"]], desc: "실행 중인 것만 / 전체" },
  { keys: [["v", "view"]], desc: "트리 → 타임라인 → 요약" },
  { keys: [["Enter", "enter"], ["Esc", "esc"]], desc: "대화 보기 / 닫기" },
  { keys: [["q", "reset"]], desc: "종료 (데모에서는 처음으로)" },
  { keys: [["o", null], ["t", null]], desc: "폴더 고르기 / 항상 위 (데스크톱)" },
  { keys: [["c", null], ["u", null]], desc: "업데이트 확인 / 설치 (TUI)" },
];

function Summary({ s }: { s: PState }) {
  const m = summary(s);
  const max = Math.max(1, ...m.models.map((x) => x.count));
  return (
    <div className="pg-sum">
      <div>
        {m.session} · 서브에이전트 <b>{m.agents}</b> · 동시 최대 <b>{m.peak}</b> · 깊이 <b>{m.depth}</b>
      </div>
      {m.models.map((x) => (
        <div key={x.model} className="sum-model">
          <span className={`model ${x.model}`}>{x.model}</span>
          <span className={`sum-bar ${x.model}`} style={{ width: `${(x.count / max) * 10}ch` }} />
          <span>{x.count}</span>
        </div>
      ))}
      <div>
        실행 중 {m.running} · 끝남 {m.done}
      </div>
    </div>
  );
}

function List({
  s,
  onPick,
  onToggle,
}: {
  s: PState;
  onPick: (id: string) => void;
  onToggle: (id: string) => void;
}) {
  const tl = s.view === "timeline";
  const list: TRow[] = tl ? timeline(s) : rows(s).map((r) => ({ ...r, bar: null }));
  return (
    <>
      {list.map((r) => (
        <div
          key={r.node.id}
          className={`pg-row${tl ? " tl" : ""}${r.node.id === s.cursor ? " sel" : ""}`}
          onClick={() => onPick(r.node.id)}
          onDoubleClick={() => onToggle(r.node.id)}
        >
          <span className="demo-tree">{r.prefix}</span>
          <span className={`demo-status ${r.node.status}`}>{MARK[r.node.status]}</span>
          <span className={`model ${r.node.model}`}>[{r.node.model}]</span>
          <span className="demo-label">
            {r.node.label}
            {r.collapsed ? ` (+${r.hidden})` : ""}
          </span>
          {tl ? (
            r.bar && (
              <span className="tl-track">
                <span
                  className={`tl-bar ${r.node.model}${r.node.status === "running" ? " running" : ""}`}
                  style={{ left: `${r.bar.from * 100}%`, width: `${(r.bar.to - r.bar.from) * 100}%` }}
                />
              </span>
            )
          ) : (
            <span className="demo-time">{r.elapsed}</span>
          )}
        </div>
      ))}
    </>
  );
}

function Detail({ n }: { n: PNode }) {
  return (
    <div className="pg-detail">
      <div>
        <span className={`model ${n.model}`}>[{n.model}]</span>
        {n.label}
      </div>
      <div className="dim">
        {STATUS[n.status]} · {elapsedOf(n)}
      </div>
      <div>
        <span className="dim">도구 </span>
        {n.tools.map(([t, c]) => `${t} ${c}`).join(" · ")}
      </div>
      {n.mcp.length > 0 && (
        <div>
          <span className="dim">MCP </span>
          {n.mcp.map(([server, tool, c]) => `${server}: ${tool} ${c}`).join(" · ")}
        </div>
      )}
      {n.skills.length > 0 && (
        <div>
          <span className="dim">스킬 </span>
          {n.skills.join(", ")}
        </div>
      )}
      {n.hooks.length > 0 && (
        <div>
          <span className="dim">훅 </span>
          {n.hooks.map(([e, r, f]) => `${e} ${r}회${f ? ` (실패 ${f})` : ""}`).join(" · ")}
        </div>
      )}
    </div>
  );
}

function Talk({ n }: { n: PNode }) {
  return (
    <div className="pg-talk">
      <div className="pg-talk-head">
        <span className={`model ${n.model}`}>[{n.model}]</span>
        {n.label} · 대화
      </div>
      {n.talk.map((t, i) => (
        <div key={i} className={`pg-msg ${t.who}`}>
          <span className="pg-who">{WHO[t.who]}</span>
          <span>{t.text}</span>
        </div>
      ))}
    </div>
  );
}

/** 키보드와 마우스로 직접 움직여 보는 TUI 데모. 화면에 포커스가 있을 때만 키를 받는다. */
export function Playground() {
  const [s, setS] = useState<PState>(START);
  const [lit, setLit] = useState<PKey | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const screen = useRef<HTMLDivElement>(null);

  useEffect(() => () => clearTimeout(timer.current), []);

  const act = (k: PKey) => {
    setS((cur) => press(cur, k));
    setLit(k);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setLit(null), 600);
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const k = keyOf(e.key, e.code);
    if (!k) return;
    e.preventDefault();
    act(k);
  };

  const list = rows(s);
  const cur = (list.find((r) => r.node.id === s.cursor) ?? list[0]).node;

  return (
    <div className="pg">
      <div
        ref={screen}
        className="pg-screen"
        tabIndex={0}
        onKeyDown={onKey}
        aria-label="Agentree 조작 데모. 화살표, a, v, Enter, Esc, q 키를 쓸 수 있습니다."
      >
        <div className="pg-bar">
          <span>Agentree · ~/work/my-app</span>
          <span className="dim">
            {s.showAll ? "전체" : "실행 중"} · {VIEW[s.view]}
          </span>
        </div>
        <div className="pg-body">
          {s.talk ? (
            <Talk n={cur} />
          ) : (
            <>
              {s.view === "summary" && <Summary s={s} />}
              <List s={s} onPick={(id) => setS((c) => select(c, id))} onToggle={(id) => setS((c) => toggle(c, id))} />
            </>
          )}
        </div>
        {!s.talk && <Detail n={cur} />}
        <div className="pg-help">
          {s.talk ? "Esc 닫기  q 처음으로" : "↑↓ 이동  ←→ 접기/펼치기  a 전체/활성  v 보기  Enter 대화  q 처음으로"}
        </div>
        <span className="pg-hint" aria-hidden="true">
          클릭한 뒤 키를 눌러 보세요
        </span>
      </div>

      <table className="keys pg-keys">
        <tbody>
          {KEY_ROWS.map((row) => {
            const on = row.keys.some(([, k]) => k !== null && k === lit);
            const off = row.keys.every(([, k]) => k === null);
            return (
              <tr key={row.desc} className={on ? "lit" : off ? "off" : undefined}>
                <td>
                  {row.keys.map(([label, k]) =>
                    k ? (
                      <button
                        key={label}
                        type="button"
                        className="kbd"
                        onClick={() => {
                          act(k);
                          screen.current?.focus({ preventScroll: true });
                        }}
                      >
                        {label}
                      </button>
                    ) : (
                      <kbd key={label}>{label}</kbd>
                    ),
                  )}
                </td>
                <td>{row.desc}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
```

- [ ] **Step 2: `site/app/page.tsx`**
  1. import 줄 추가: `import { Playground } from "../components/Playground";`
  2. `const KEYS: [string, string][] = [ ... ];` 블록 전체를 지운다.
  3. nav의 `<a href="#use">쓰는 법</a>` 다음 줄에 `<a href="#try">해 보기</a>`를 넣는다.
  4. `<h2>키</h2>`로 시작하는 `<section className="block"> ... </section>` 전체(키 표 포함)를 아래로 바꾼다.

```tsx
      <section id="try" className="block">
        <h2>직접 해 보기</h2>
        <p>
          아래 화면은 실제 TUI와 같은 키로 움직입니다. 화면을 클릭한 뒤 화살표로 줄을 고르고, Enter로 그 에이전트의 대화를
          열어 보세요. 오른쪽 표의 키를 눌러도 됩니다. 줄을 클릭하면 고르고, 더블클릭하면 접히거나 펼쳐집니다(데스크톱 앱도
          같습니다).
        </p>
        <Playground />
      </section>
```

- [ ] **Step 3: `site/app/globals.css`** — `/* 키, 질문 */` 줄 바로 앞에 붙인다.

```css
/* 직접 해 보기 */
.pg { display: grid; grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr); gap: 28px; align-items: start; }
.pg-screen { position: relative; background: var(--panel); border: 1px solid var(--border); border-radius: 10px; font-family: var(--mono); font-size: 13px; overflow: hidden; cursor: pointer; }
.pg-screen:focus { outline: 2px solid var(--accent); outline-offset: 3px; cursor: default; }
.pg-bar { display: flex; justify-content: space-between; gap: 12px; padding: 8px 14px; border-bottom: 1px solid var(--border); font-weight: 700; }
.pg-bar .dim { font-weight: 400; }
.pg-body { min-height: 236px; padding: 10px 8px; }
.pg-row { display: flex; padding: 0 6px; border-radius: 4px; white-space: pre; line-height: 1.75; cursor: pointer; user-select: none; }
.pg-row:hover { background: rgba(215, 218, 224, 0.05); }
.pg-row.sel { background: rgba(215, 218, 224, 0.12); }
.pg-row.tl .demo-label { flex: 0 0 38%; }
.pg-row .tl-track { margin-left: 12px; }
.demo-status.ended { color: var(--dim); }
.pg-sum { display: grid; gap: 4px; margin: 0 6px 8px; padding-bottom: 8px; border-bottom: 1px solid var(--border); }
.pg-detail { display: grid; gap: 2px; min-height: 112px; padding: 10px 14px; border-top: 1px solid var(--border); font-size: 12px; }
.pg-detail .model { margin-right: 1ch; }
.pg-talk { display: grid; gap: 8px; padding: 4px 6px; }
.pg-talk-head { padding-bottom: 6px; border-bottom: 1px solid var(--border); font-weight: 700; }
.pg-msg { display: grid; grid-template-columns: 7ch minmax(0, 1fr); gap: 1ch; }
.pg-who { color: var(--dim); }
.pg-msg.user .pg-who { color: var(--sonnet); }
.pg-msg.claude .pg-who { color: var(--opus); }
.pg-msg.tool { color: var(--dim); }
.pg-help { padding: 6px 14px; border-top: 1px solid var(--border); color: var(--dim); font-size: 12px; white-space: pre; overflow: hidden; }
.pg-hint { position: absolute; right: 12px; top: 44px; padding: 3px 10px; border: 1px solid var(--line); border-radius: 999px; background: var(--bg); color: var(--dim); font-size: 12px; pointer-events: none; }
.pg-screen:focus .pg-hint { display: none; }
.pg-keys { margin: 0; }
.pg-keys tr { transition: background-color 0.3s; }
.pg-keys tr.lit { background: rgba(152, 195, 121, 0.16); }
.pg-keys tr.off { opacity: 0.55; }
.pg-keys td:first-child { width: auto; white-space: nowrap; }
.pg-keys kbd, .kbd { margin-right: 6px; }
.kbd { padding: 2px 8px; border: 1px solid var(--line); border-radius: 4px; background: var(--panel); color: var(--fg); font-family: var(--mono); font-size: 0.88em; cursor: pointer; }
.kbd:hover { border-color: var(--fg); }
@media (prefers-reduced-motion: reduce) { .pg-keys tr { transition: none; } }
@media (max-width: 900px) { .pg { grid-template-columns: minmax(0, 1fr); } }
```

- [ ] **Step 4: 확인** — `npm test`, `npx tsc --noEmit`, `npm run build` 통과. `grep -c '직접 해 보기' out/index.html` ≥ 1, `grep -c 'pg-screen' out/index.html` ≥ 1.

- [ ] **Step 5: 커밋**

```bash
git add site/components/Playground.tsx site/app/page.tsx site/app/globals.css
git commit -m "feat(site): 키로 직접 움직여 보는 데모 구역"
```

---

### Task 3 (controller): 브라우저에서 키·클릭을 직접 눌러 보고 배포

- [ ] 로컬에서 화면 클릭 → ↓↓ ← → a v Enter Esc q, 줄 클릭·더블클릭, 키 표 버튼을 눌러 본다. 페이지가 키로 스크롤되지 않는지 본다.
- [ ] `git push origin main`, Site 워크플로 성공, 배포 주소에서 "직접 해 보기" 확인.
