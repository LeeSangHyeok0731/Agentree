import { elapsedMs, formatDuration, modelColor, shortModel, statusLabel, statusSymbol } from "./format";
import type { Node } from "./types";
import { isFlashing, rows, selectedNode, visibleForest, type Row, type View } from "./view";

export function esc(s: string): string {
  return s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

function shortOf(n: Node): string {
  return n.model ? shortModel(n.model) : "?";
}

/** 상태 기호 색 클래스 (TUI의 status_style과 같은 구분). */
function statusClass(n: Node): string {
  if (n.orphan) return "st-unknown";
  return `st-${n.status.toLowerCase()}`;
}

function rowHtml(r: Row, v: View, now: number): string {
  const n = r.v.node;
  const short = shortOf(n);
  const cls = ["row", v.selected === n.id ? "sel" : ""].filter(Boolean).join(" ");
  const flash = isFlashing(v, n.id, now)
    ? `<span class="flash" style="animation-delay:${-Math.max(0, now - (v.flash.get(n.id) ?? now))}ms"></span>`
    : "";
  // 접힘 표시는 제목보다 앞에 두어 긴 제목에 밀려 잘리지 않게 한다
  const more = r.v.collapsed ? ` <span class="more">▸${r.v.hidden}</span>` : "";
  // 세션은 제목, 서브에이전트는 "역할 — 설명" (--dump와 같은 모양)
  let title = "";
  if (n.kind === "Session") {
    if (n.title) title = ` ${esc(n.title)}`;
  } else {
    if (n.agent_type) title += ` ${esc(n.agent_type)}`;
    if (n.description) title += ` <span class="desc">— ${esc(n.description)}</span>`;
  }
  const ms = elapsedMs(n, now);
  const time = ms === null ? "" : `<span class="time">${formatDuration(ms)}</span>`;
  return (
    `<div class="${cls}" data-id="${esc(n.id)}">${flash}<span class="main">` +
    `<span class="prefix">${r.prefix}</span>` +
    `<span class="${statusClass(n)}">${esc(statusSymbol(n))}</span> ` +
    `<span style="color:${modelColor(short)}">[${esc(short)}]</span>${more}${title}` +
    `</span>${time}</div>`
  );
}

export function treeHtml(v: View, now: number): string {
  const list = rows(visibleForest(v));
  if (list.length === 0) {
    const msg =
      v.snapshot.sessions.length === 0
        ? "이 폴더에서 실행된 Claude Code 세션이 없습니다."
        : "실행 중인 세션이 없습니다. a 키를 누르면 전체 세션을 봅니다.";
    return `<div class="empty">${msg}</div>`;
  }
  return list.map((r) => rowHtml(r, v, now)).join("");
}

export function detailHtml(v: View, now: number): string {
  const n = selectedNode(v);
  if (!n) return "";
  const row = (label: string, value: string) =>
    `<div><span class="label">${label}</span>${esc(value)}</div>`;
  const dash = (s: string | null) => s ?? "-";
  const model = n.model ?? "알 수 없음";
  const rows: string[] = [];
  if (n.kind === "Session") {
    rows.push(row("제목", dash(n.title)), row("모델", model));
    if (n.model_history.length > 1) {
      rows.push(row("이력", n.model_history.map(shortModel).join(" → ")));
    }
  } else {
    rows.push(row("모델", model), row("역할", dash(n.agent_type)), row("설명", dash(n.description)));
  }
  rows.push(row("상태", statusLabel(n) + (n.orphan ? " · 부모 불명" : "")));
  const ms = elapsedMs(n, now);
  rows.push(row("시간", ms === null ? "-" : formatDuration(ms)));
  return rows.join("");
}

/** 폴더를 아직 고르지 않았을 때 트리 자리에 보이는 안내. */
export function pickHtml(): string {
  return (
    `<div class="empty">보여줄 폴더를 고르세요. Claude Code를 실행한 폴더를 고르면 그 세션들이 나타납니다.` +
    `<br><br><button id="btn-pick">폴더 선택</button></div>`
  );
}

export function headerHtml(project: string, v: View, onTop: boolean): string {
  const short = project.split(/[\\/]/).filter(Boolean).slice(-2).join("/");
  const label = project === "" ? "폴더 선택" : short;
  const tip = project === "" ? "감시할 폴더 고르기 (o)" : `${project} (o: 다른 폴더)`;
  return (
    `<button id="btn-folder" class="folder" title="${esc(tip)}">📁 ${esc(label)}</button>` +
    `<span class="buttons">` +
    `<button id="btn-active">${v.activeOnly ? "활성만" : "전체"}</button>` +
    `<button id="btn-top" class="${onTop ? "on" : ""}">📌</button>` +
    `</span>`
  );
}

export function statusHtml(v: View, error = ""): string {
  const w = v.snapshot.warnings;
  const right = error
    ? `<span class="error" title="${esc(error)}">${esc(error)}</span>`
    : `<span>${w > 0 ? `경고 ${w}` : ""}</span>`;
  return `<span>↑↓ 이동  ←→ 접기  a 전체/활성  o 폴더  t 위</span>${right}`;
}

