import type { Activity, HookCount, Node, TokenUsage } from "./types";

/** "claude-opus-5-5" → "opus". 알파벳이 들어간 첫 조각을 쓴다. */
export function shortModel(m: string): string {
  const s = m.startsWith("claude-") ? m.slice("claude-".length) : m;
  return s.split("-").find((p) => /\p{L}/u.test(p)) ?? s;
}

/** ● 실행 중, ◐ 입력 대기, ✓ 완료, ○ 종료, ? 알 수 없음 또는 부모 불명 */
export function statusSymbol(n: Node): string {
  if (n.orphan) return "?";
  if (n.waiting) return "◐";
  switch (n.status) {
    case "Running":
      return "●";
    case "Done":
      return "✓";
    case "Ended":
      return "○";
    case "Unknown":
      return "?";
  }
}

/** 상세 패널용 상태 이름. */
export function statusLabel(n: Node): string {
  if (n.waiting) return "입력 대기";
  switch (n.status) {
    case "Running":
      return "실행 중";
    case "Done":
      return "완료";
    case "Ended":
      return "종료";
    case "Unknown":
      return "알 수 없음";
  }
}

/** 실행 중이면 now까지, 아니면 마지막 활동 시각까지의 경과 시간(ms). */
export function elapsedMs(n: Node, now: number): number | null {
  if (n.started_at === null) return null;
  const start = Date.parse(n.started_at);
  if (Number.isNaN(start)) return null;
  let end = now;
  if (n.status !== "Running") {
    const last = n.last_active_at === null ? NaN : Date.parse(n.last_active_at);
    end = Number.isNaN(last) ? start : last;
  }
  return Math.max(0, end - start);
}

/** 1시간 미만은 "1m 43s", 이상은 "2h 05m". */
export function formatDuration(ms: number): string {
  const secs = Math.max(0, Math.floor(ms / 1000));
  const two = (n: number) => String(n).padStart(2, "0");
  if (secs >= 3600) {
    return `${Math.floor(secs / 3600)}h ${two(Math.floor((secs % 3600) / 60))}m`;
  }
  return `${Math.floor(secs / 60)}m ${two(secs % 60)}s`;
}

const COLORS: Record<string, string> = {
  opus: "#c678dd",
  sonnet: "#56b6c2",
  haiku: "#98c379",
  fable: "#e5c07b",
};

export function modelColor(short: string): string {
  return COLORS[short] ?? "#9aa0a6";
}

/** 1000 미만은 그대로, 그 이상은 "12.3k", "4.5M". core display::format_tokens와 같은 규칙. */
export function formatTokens(n: number): string {
  if (n < 1000) return String(n);
  return n < 999_950 ? `${(n / 1e3).toFixed(1)}k` : `${(n / 1e6).toFixed(1)}M`;
}

/** 토큰 한 줄. 쓴 것이 없으면 null. core display::token_line과 같은 모양. */
export function tokenLine(t: TokenUsage | undefined): string | null {
  if (!t || (t.input === 0 && t.output === 0 && t.cache_read === 0 && t.cache_creation === 0)) return null;
  const f = formatTokens;
  return `입력 ${f(t.input)} · 출력 ${f(t.output)} · 캐시 읽기 ${f(t.cache_read)} · 캐시 쓰기 ${f(t.cache_creation)}`;
}

function counts(m: Record<string, number>): string {
  return Object.entries(m)
    .sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0))
    .map(([k, n]) => `${k} ${n}`)
    .join(" · ");
}

/** 상세 패널의 활동 줄들. core display::activity_lines와 같은 규칙. */
export function activityLines(a: Activity | undefined): [string, string][] {
  if (!a) return [];
  const out: [string, string][] = [];
  if (Object.keys(a.tools).length) out.push(["도구", counts(a.tools)]);
  for (const server of Object.keys(a.mcp).sort()) {
    out.push(["MCP", `${server}: ${counts(a.mcp[server]!)}`]);
  }
  if (Object.keys(a.skills).length) out.push(["스킬", counts(a.skills)]);
  const total = (h: HookCount) => h.ok + h.failed + h.blocked;
  const hooks = Object.entries(a.hooks).sort(
    (x, y) => total(y[1]) - total(x[1]) || (x[0] < y[0] ? -1 : x[0] > y[0] ? 1 : 0),
  );
  if (hooks.length) {
    const text = hooks
      .map(([event, h]) => {
        const bad: string[] = [];
        if (h.failed > 0) bad.push(`실패 ${h.failed}`);
        if (h.blocked > 0) bad.push(`차단 ${h.blocked}`);
        return `${event} ${total(h)}` + (bad.length ? ` (${bad.join(", ")})` : "");
      })
      .join(" · ");
    out.push(["훅", text]);
  }
  return out;
}

/** 세션이 속한 폴더의 이름. 여러 폴더를 함께 볼 때만 있다 (core project_name과 같음). */
export function projectName(n: Node): string | null {
  return n.project?.split(/[\\/]/).filter(Boolean).at(-1) ?? null;
}

/** 대화 보기 제목에 쓸 노드 이름 (TUI node_title과 같음). */
export function nodeTitle(n: Node): string {
  if (n.kind === "Session") return n.title ?? "세션";
  if (n.agent_type && n.description) return `${n.agent_type} — ${n.description}`;
  return n.agent_type ?? n.description ?? "서브에이전트";
}
