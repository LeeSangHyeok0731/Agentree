// 타임라인과 요약 보기 계산. core의 stats.rs와 같은 규칙.
import { shortModel, statusSymbol } from "./format";
import type { Node, TokenUsage } from "./types";

export type Span = [number, number]; // [시작ms, 끝ms]

/** 노드가 활동한 구간. 끝은 실행 중이면 now, 아니면 마지막 활동 시각. */
export function interval(n: Node, now: number): Span | null {
  if (n.started_at === null) return null;
  const start = Date.parse(n.started_at);
  if (Number.isNaN(start)) return null;
  let end = now;
  if (n.status !== "Running") {
    const last = n.last_active_at === null ? NaN : Date.parse(n.last_active_at);
    end = Number.isNaN(last) ? start : last;
  }
  return [start, Math.max(start, end)];
}

function walk(nodes: Node[], depth: number, f: (n: Node, depth: number) => void): void {
  for (const n of nodes) {
    if (n.kind === "Subagent") f(n, depth);
    walk(n.children, depth + 1, f);
  }
}

/** 세션 타임라인 범위: 서브에이전트들의 최소 시작 ~ 최대 끝. 없으면 세션 자신의 구간. */
export function timeRange(session: Node, now: number): Span | null {
  let range: Span | null = null;
  walk(session.children, 1, (n) => {
    const iv = interval(n, now);
    if (!iv) return;
    range = range === null ? iv : [Math.min(range[0], iv[0]), Math.max(range[1], iv[1])];
  });
  return range ?? interval(session, now);
}

/** 범위 안에서 구간의 위치를 0~1 비율로. 범위 밖이면 null. 아주 짧아도 보이게 최소 폭을 준다. */
export function barFraction(range: Span, span: Span, minWidth = 0.01): { left: number; width: number } | null {
  const [rs, re] = range;
  const s = Math.max(span[0], rs);
  const e = Math.min(span[1], re);
  if (e < s) return null;
  const total = re - rs;
  if (total <= 0) return { left: 0, width: 1 };
  const left = Math.min((s - rs) / total, 1 - minWidth);
  const width = Math.max((e - s) / total, minWidth);
  return { left, width: Math.min(width, 1 - left) };
}

export interface SessionStats {
  agents: number;
  maxConcurrent: number;
  maxDepth: number;
  /** [짧은 모델 이름, 수]. 많은 순, 같으면 이름순. */
  models: [string, number][];
  running: number;
  done: number;
  ended: number;
  unknown: number;
  /** 세션 자신과 모든 자손이 쓴 토큰 */
  tokens: TokenUsage;
}

/** 노드와 모든 자손이 쓴 토큰의 합. */
export function totalTokens(n: Node): TokenUsage {
  const sum: TokenUsage = { input: 0, output: 0, cache_read: 0, cache_creation: 0, ...n.tokens };
  for (const c of n.children) {
    const t = totalTokens(c);
    sum.input += t.input;
    sum.output += t.output;
    sum.cache_read += t.cache_read;
    sum.cache_creation += t.cache_creation;
  }
  return sum;
}

/** 세션의 모든 자손 서브에이전트 통계 (필터와 상관없이). */
export function sessionStats(session: Node, now: number): SessionStats {
  const st: SessionStats = { agents: 0, maxConcurrent: 0, maxDepth: 0, models: [], running: 0, done: 0, ended: 0, unknown: 0, tokens: totalTokens(session) };
  const models = new Map<string, number>();
  const edges: [number, number][] = [];
  walk(session.children, 1, (n, depth) => {
    st.agents += 1;
    st.maxDepth = Math.max(st.maxDepth, depth);
    const m = n.model ? shortModel(n.model) : "?";
    models.set(m, (models.get(m) ?? 0) + 1);
    const sym = statusSymbol(n);
    if (sym === "●") st.running += 1;
    else if (sym === "✓") st.done += 1;
    else if (sym === "○") st.ended += 1;
    else st.unknown += 1;
    const iv = interval(n, now);
    if (iv) edges.push([iv[0], 1], [iv[1], -1]);
  });
  // 같은 시각이면 끝(-1)을 먼저: 맞닿은 구간은 겹친 것으로 세지 않는다
  edges.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  let cur = 0;
  for (const [, d] of edges) {
    cur += d;
    st.maxConcurrent = Math.max(st.maxConcurrent, cur);
  }
  st.models = [...models].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  return st;
}
