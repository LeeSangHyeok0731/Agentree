import type { Node } from "./types";

/** "claude-opus-5-5" → "opus". 알파벳이 들어간 첫 조각을 쓴다. */
export function shortModel(m: string): string {
  const s = m.startsWith("claude-") ? m.slice("claude-".length) : m;
  return s.split("-").find((p) => /\p{L}/u.test(p)) ?? s;
}

/** ● 실행 중, ✓ 완료, ○ 종료, ? 알 수 없음 또는 부모 불명 */
export function statusSymbol(n: Node): string {
  if (n.orphan) return "?";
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
