import type { Activity, HookCount, Node, TokenUsage } from "./types";

/** "claude-opus-5-5" → "opus". 알파벳이 들어간 첫 조각을 쓴다. */
export function shortModel(m: string): string {
  const s = m.startsWith("claude-") ? m.slice("claude-".length) : m;
  return s.split("-").find((p) => /\p{L}/u.test(p)) ?? s;
}

/** "claude-haiku-4-5-20251001" → "haiku-4-5". 버전은 남기고 날짜는 뗀다. */
export function versionedModel(m: string): string {
  return m.replace(/^claude-/, "").replace(/-\d{8}$/, "");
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
  // 딱 절반인 값도 core와 같게 0.1 단위의 정수로 반올림한다
  const tenths = (unit: number) => (Math.round(n / (unit / 10)) / 10).toFixed(1);
  return n < 999_950 ? `${tenths(1e3)}k` : `${tenths(1e6)}M`;
}

/** 상세 패널에 PR을 접지 않고 보여주는 최대 수 (core PR_ROWS). */
export const PR_ROWS = 3;

/** "#10 제목". 제목을 모르면 주소 (제목이 있을 때는 core display::pr_label과 같음). */
export function prLabel(url: string, title?: string): string {
  if (title === undefined) return url.replace(/^https:\/\//, "");
  const number = /\/pull\/(\d+)$/.exec(url)?.[1];
  return number ? `#${number} ${title}` : title;
}

/** "API 기준 $15.38". 빠진 비용이 있으면 "API 기준 $15.38 이상" (core display::format_cost와 같음). */
export function formatCost(c: { usd: number; partial: boolean }): string {
  return `API 기준 $${(Math.round(c.usd * 100) / 100).toFixed(2)}${c.partial ? " 이상" : ""}`;
}

/** 토큰 한 줄. 쓴 것이 없으면 null. core display::token_line과 같은 모양. */
export function tokenLine(t: TokenUsage | undefined): string | null {
  if (!t || (t.input === 0 && t.output === 0 && t.cache_read === 0 && t.cache_creation === 0)) return null;
  const f = formatTokens;
  return `입력 ${f(t.input)} · 출력 ${f(t.output)} · 캐시 읽기 ${f(t.cache_read)} · 캐시 쓰기 ${f(t.cache_creation)}`;
}

/** 묶음 하나에 보여주는 줄 수 (core SECTION_ROWS). */
export const SECTION_ROWS = 5;

export interface SectionRow {
  name: string;
  /** 훅의 "실패 1, 차단 2". 없으면 빈 문자열 */
  bad: string;
  count: number;
}

export interface Section {
  label: string;
  total: number;
  rows: SectionRow[];
}

/** 상세 패널의 활동 묶음들. core display::activity_sections와 같은 규칙. */
export function activitySections(a: Activity | undefined): Section[] {
  if (!a) return [];
  const counts = (m: Record<string, number>) => Object.entries(m).map(([name, count]) => ({ name, bad: "", count }));
  const mcp = Object.entries(a.mcp).flatMap(([server, tools]) =>
    counts(tools).map((r) => ({ ...r, name: `${server} · ${r.name}` })),
  );
  const hooks = Object.entries(a.hooks).map(([name, h]) => ({
    name,
    bad: [h.failed > 0 ? `실패 ${h.failed}` : "", h.blocked > 0 ? `차단 ${h.blocked}` : ""].filter(Boolean).join(", "),
    count: h.ok + h.failed + h.blocked,
  }));
  const all: [string, SectionRow[]][] = [["도구", counts(a.tools)], ["MCP", mcp], ["스킬", counts(a.skills)], ["훅", hooks]];
  return all.filter(([, rows]) => rows.length > 0).map(([label, rows]) => section(label, rows));
}

function section(label: string, rows: SectionRow[]): Section {
  const sum = (list: SectionRow[]) => list.reduce((n, r) => n + r.count, 0);
  // 실패나 차단이 있는 훅은 묶여 숨지 않게 앞에 둔다
  rows.sort(
    (x, y) =>
      Number(x.bad === "") - Number(y.bad === "") ||
      y.count - x.count ||
      (x.name < y.name ? -1 : x.name > y.name ? 1 : 0),
  );
  const total = sum(rows);
  if (rows.length > SECTION_ROWS) {
    const rest = rows.splice(SECTION_ROWS - 1);
    rows.push({ name: `그 밖 ${rest.length}종`, bad: "", count: sum(rest) });
  }
  return { label, total, rows };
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
