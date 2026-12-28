import { formatElapsed } from "./format";
import type { Label } from "./sample";

export type Model = "opus" | "sonnet" | "haiku";

interface DemoNode extends Label {
  id: string;
  parent: string | null;
  model: Model;
  /** 생기는 단계 */
  start: number;
  /** 끝나는 단계. 세션은 끝나지 않는다. */
  end: number | null;
}

export interface DemoRow extends Label {
  id: string;
  /** TUI와 같은 가지 그림 ("├─ ", "   └─ " 등) */
  prefix: string;
  model: Model;
  status: "running" | "done";
  elapsed: string;
  /** 이 단계에서 막 생겼다 (강조) */
  fresh: boolean;
}

// 가짜 데이터: 세션 하나가 서브에이전트를 띄우고, 그 안에서 다시 둘을 띄운다.
const NODES: DemoNode[] = [
  { id: "s", parent: null, model: "opus", kind: null, task: "login", start: 0, end: null },
  { id: "a", parent: "s", model: "haiku", kind: "Explore", task: "find", start: 1, end: 6 },
  { id: "b", parent: "s", model: "opus", kind: "Plan", task: "plan", start: 2, end: 9 },
  { id: "c", parent: "b", model: "sonnet", kind: "general-purpose", task: "draft", start: 3, end: 8 },
  { id: "d", parent: "b", model: "sonnet", kind: "Explore", task: "examples", start: 4, end: 7 },
];

/** 한 바퀴의 단계 수. 마지막 두 단계는 모두 끝난 모습을 잠깐 보여준다. */
export const DEMO_STEPS = 12;
/** 한 단계가 데모 안에서 흐르는 시간(초) */
const STEP_SECONDS = 9;

export function demoRows(step: number): DemoRow[] {
  const visible = NODES.filter((n) => n.start <= step);
  const rows: DemoRow[] = [];
  const walk = (node: DemoNode, lastFlags: boolean[]) => {
    const prefix =
      lastFlags.length === 0
        ? ""
        : lastFlags
            .slice(0, -1)
            .map((last) => (last ? "   " : "│  "))
            .join("") + (lastFlags.at(-1) ? "└─ " : "├─ ");
    const done = node.end !== null && node.end <= step;
    const until = done ? (node.end as number) : step;
    rows.push({
      id: node.id,
      prefix,
      model: node.model,
      kind: node.kind,
      task: node.task,
      status: done ? "done" : "running",
      elapsed: formatElapsed((until - node.start) * STEP_SECONDS),
      fresh: node.start === step,
    });
    const children = visible.filter((c) => c.parent === node.id);
    children.forEach((c, i) => walk(c, [...lastFlags, i === children.length - 1]));
  };
  for (const root of visible.filter((n) => n.parent === null)) walk(root, []);
  return rows;
}

export interface TimelineRow extends Label {
  id: string;
  prefix: string;
  model: Model;
  status: "running" | "done";
  /** 막대 시작 위치 (0~1) */
  from: number;
  /** 막대 끝 위치 (0~1) */
  to: number;
}

const endAt = (n: DemoNode, step: number) => (n.end !== null && n.end <= step ? n.end : step);
const subagents = (step: number) => NODES.filter((n) => n.parent !== null && n.start <= step);

/** 타임라인 보기: 첫 서브에이전트가 시작한 때부터 마지막이 끝난(또는 지금) 때까지를 0~1로 놓는다. 세션 줄은 뺀다. */
export function timelineRows(step: number): TimelineRow[] {
  const subs = subagents(step);
  if (subs.length === 0) return [];
  const begin = Math.min(...subs.map((n) => n.start));
  const span = Math.max(Math.max(...subs.map((n) => endAt(n, step))) - begin, 1);
  return demoRows(step)
    .filter((r) => r.id !== "s")
    .map((r) => {
      const n = NODES.find((x) => x.id === r.id) as DemoNode;
      return {
        id: r.id,
        prefix: r.prefix,
        model: r.model,
        kind: r.kind,
        task: r.task,
        status: r.status,
        from: (n.start - begin) / span,
        to: (endAt(n, step) - begin) / span,
      };
    });
}

export interface DemoSummary {
  agents: number;
  /** 동시에 돈 최대 개수 */
  peak: number;
  /** 세션 아래 가장 깊은 중첩 */
  depth: number;
  models: { model: Model; count: number }[];
  running: number;
  done: number;
}

/** 요약 보기: TUI 요약처럼 서브에이전트 수, 동시 최대, 깊이, 모델별·상태별 수. */
export function demoSummary(step: number): DemoSummary {
  const subs = subagents(step);
  let peak = 0;
  for (let t = 0; t <= step; t++) {
    peak = Math.max(peak, subs.filter((n) => n.start <= t && (n.end === null || n.end > t)).length);
  }
  const depthOf = (n: DemoNode): number =>
    n.parent === null ? 0 : 1 + depthOf(NODES.find((x) => x.id === n.parent) as DemoNode);
  const models = (["opus", "sonnet", "haiku"] as Model[])
    .map((model) => ({ model, count: subs.filter((n) => n.model === model).length }))
    .filter((m) => m.count > 0);
  const done = subs.filter((n) => n.end !== null && n.end <= step).length;
  return {
    agents: subs.length,
    peak,
    depth: subs.reduce((m, n) => Math.max(m, depthOf(n)), 0),
    models,
    running: subs.length - done,
    done,
  };
}
