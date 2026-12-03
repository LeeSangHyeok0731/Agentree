import { elapsedMs, formatDuration, modelColor, shortModel, statusLabel, statusSymbol } from "./format";
import { layoutForest, type Placed } from "./layout";
import type { Node } from "./types";
import { isFlashing, selectedNode, visibleForest, type View } from "./view";

const NODE_H = 24;

export function esc(s: string): string {
  return s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

function nodeWidth(label: string): number {
  return Math.max(56, [...label].length * 8 + 16);
}

function clip(s: string, max: number): string {
  const cs = [...s];
  return cs.length > max ? cs.slice(0, max).join("") + "…" : s;
}

function shortOf(n: Node): string {
  return n.model ? shortModel(n.model) : "?";
}

function nodeSvg(p: Placed, v: View, now: number): string {
  const n = p.v.node;
  const short = shortOf(n);
  const color = modelColor(short);
  const label = `${statusSymbol(n)} ${short}`;
  const w = nodeWidth(label);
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
    parts.push(`<text class="title" x="${p.x}" y="${p.y + NODE_H + 13}" text-anchor="middle">${esc(clip(n.title, 10))}</text>`);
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
      const y1 = par.y + NODE_H;
      const mid = (y1 + p.y) / 2;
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

export function headerHtml(project: string, v: View, onTop: boolean): string {
  const short = project.split(/[\\/]/).filter(Boolean).slice(-2).join("/");
  return (
    `<span title="${esc(project)}">Agentree · ${esc(short)}</span>` +
    `<span class="buttons">` +
    `<button id="btn-active">${v.activeOnly ? "활성만" : "전체"}</button>` +
    `<button id="btn-top" class="${onTop ? "on" : ""}">📌</button>` +
    `</span>`
  );
}

export function statusHtml(v: View): string {
  const w = v.snapshot.warnings;
  return `<span>↑↓ 이동  ←→ 접기/펼치기  a 전체/활성  t 항상 위</span><span>${w > 0 ? `경고 ${w}` : ""}</span>`;
}

