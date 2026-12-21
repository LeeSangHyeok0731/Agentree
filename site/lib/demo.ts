import { formatElapsed } from "./format";

export type Model = "opus" | "sonnet" | "haiku";

interface DemoNode {
  id: string;
  parent: string | null;
  model: Model;
  label: string;
  /** 생기는 단계 */
  start: number;
  /** 끝나는 단계. 세션은 끝나지 않는다. */
  end: number | null;
}

export interface DemoRow {
  id: string;
  /** TUI와 같은 가지 그림 ("├─ ", "   └─ " 등) */
  prefix: string;
  model: Model;
  label: string;
  status: "running" | "done";
  elapsed: string;
  /** 이 단계에서 막 생겼다 (강조) */
  fresh: boolean;
}

// 가짜 데이터: 세션 하나가 서브에이전트를 띄우고, 그 안에서 다시 둘을 띄운다.
const NODES: DemoNode[] = [
  { id: "s", parent: null, model: "opus", label: "로그인 기능 추가", start: 0, end: null },
  { id: "a", parent: "s", model: "haiku", label: "Explore — 관련 파일 탐색", start: 1, end: 6 },
  { id: "b", parent: "s", model: "opus", label: "Plan — 작업 순서 설계", start: 2, end: 9 },
  { id: "c", parent: "b", model: "sonnet", label: "general-purpose — 초안 작성", start: 3, end: 8 },
  { id: "d", parent: "b", model: "sonnet", label: "Explore — 예시 조사", start: 4, end: 7 },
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
      label: node.label,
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
