import { elapsedMs, formatDuration, modelColor, shortModel, statusLabel, statusSymbol } from "./format";
import { boxWidth, clip, layoutForest, NODE_H, TITLE_MAX, type Placed } from "./layout";
import type { Node } from "./types";
import { isFlashing, selectedNode, visibleForest, type View } from "./view";

export function esc(s: string): string {
  return s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

function shortOf(n: Node): string {
  return n.model ? shortModel(n.model) : "?";
}

function nodeSvg(p: Placed, v: View, now: number): string {
  const n = p.v.node;
  const short = shortOf(n);
  const color = modelColor(short);
  const w = boxWidth(p.v);
  const x0 = p.x - w / 2;
  const cls = ["node", n.status === "Running" ? "running" : "", n.status === "Done" || n.status === "Ended" ? "finished" : ""]
    .filter(Boolean)
    .join(" ");
  const parts: string[] = [];
  if (isFlashing(v, n.id, now)) {
    const delay = -Math.max(0, now - (v.flash.get(n.id) ?? now));
    parts.push(`<rect class="flash" x="${x0}" y="${p.y}" width="${w}" height="${NODE_H}" rx="6" style="animation-delay:${delay}ms"/>`);
  }
  parts.push(`<rect class="box" x="${x0}" y="${p.y}" width="${w}" height="${NODE_H}" rx="6" stroke="${color}"/>`);
  parts.push(
    `<text x="${p.x}" y="${p.y + 16}" text-anchor="middle" fill="${color}"><tspan class="sym">${esc(statusSymbol(n))}</tspan> ${esc(short)}</text>`,
  );
  if (v.selected === n.id) {
    parts.push(`<rect class="sel" x="${x0 - 3}" y="${p.y - 3}" width="${w + 6}" height="${NODE_H + 6}" rx="8"/>`);
  }
  if (n.kind === "Session" && n.title) {
    parts.push(`<text class="title" x="${p.x}" y="${p.y + NODE_H + 13}" text-anchor="middle">${esc(clip(n.title, TITLE_MAX))}</text>`);
  }
  if (p.v.collapsed) {
    parts.push(`<text class="more" x="${x0 + w - 2}" y="${p.y + NODE_H + 12}" text-anchor="end">+${p.v.hidden}</text>`);
  }
  return `<g class="${cls}" data-id="${esc(n.id)}">${parts.join("")}</g>`;
}

export function treeHtml(v: View, now: number): string {
  const forest = visibleForest(v);
  if (forest.length === 0) {
    const msg =
      v.snapshot.sessions.length === 0
        ? "이 폴더에서 실행된 Claude Code 세션이 없습니다."
        : "실행 중인 세션이 없습니다. a 키를 누르면 전체 세션을 봅니다.";
    return `<div class="empty">${msg}</div>`;
  }
  const layout = layoutForest(forest);
  const pos = new Map(layout.nodes.map((p) => [p.v.node.id, p]));
  const links = layout.nodes
    .filter((p) => p.parentId !== null)
    .map((p) => {
      const par = pos.get(p.parentId!)!;
      // 세션 제목이 상자 아래에 있으면 선은 제목 밑에서 시작한다
      const titled = par.v.node.kind === "Session" && !!par.v.node.title;
      const y1 = par.y + NODE_H + (titled ? 18 : 0);
      const mid = Math.max(y1 + 4, (par.y + NODE_H + p.y) / 2);
      return `<path class="link" d="M${par.x},${y1} V${mid} H${p.x} V${p.y}"/>`;
    })
    .join("");
  const nodes = layout.nodes.map((p) => nodeSvg(p, v, now)).join("");
  return `<svg width="${layout.width}" height="${layout.height + 16}" xmlns="http://www.w3.org/2000/svg">${links}${nodes}</svg>`;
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

