import { elapsedMs, formatDuration, modelColor, projectName, statusSymbol } from "./format";
import { t } from "./i18n";
import { esc, shortOf, statusClass } from "./render";
import type { Snapshot } from "./types";
import { newView, rows, visibleForest, type Row } from "./view";

/** 창의 자리. 물리 픽셀. */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** 처음 크기와 화면 가장자리에서 띄우는 거리 (논리 픽셀). */
const WIDTH = 320;
const HEIGHT = 180;
const MARGIN = 16;
/** 창을 다시 잡을 수 있으려면 화면에 이만큼은 걸쳐야 한다 (물리 픽셀). */
const GRAB = 40;

function pipRow(r: Row, now: number): string {
  const n = r.v.node;
  const short = shortOf(n);
  const project = projectName(n);
  const name = n.kind === "Session" ? (n.title ?? t("node.session")) : (n.description ?? n.agent_type ?? t("node.subagent"));
  const ms = elapsedMs(n, now);
  return (
    `<div class="pip-row${n.waiting ? " waiting" : ""}"><span class="main">` +
    `<span class="prefix">${r.prefix}</span><span class="${statusClass(n)}">${esc(statusSymbol(n))}</span> ` +
    `<span style="color:${modelColor(short)}">[${esc(short)}]</span> ` +
    `${project ? `<span class="proj">${esc(project)}</span> · ` : ""}${esc(name)}</span>` +
    `${ms === null ? "" : `<span class="time">${formatDuration(ms)}</span>`}</div>`
  );
}

/** PiP 본문: 실행 중인 것만. 큰 창의 필터와 접힘은 따르지 않는다. */
export function pipHtml(snapshot: Snapshot, now: number): string {
  const list = rows(visibleForest(newView(snapshot, true)));
  if (list.length === 0) return `<div class="pip-empty">${esc(t("empty.pip"))}</div>`;
  return list.map((r) => pipRow(r, now)).join("");
}

/** 처음 자리: 작업 영역의 오른쪽 아래. */
export function defaultRect(area: Rect, scale: number): Rect {
  const px = (v: number) => Math.round(v * scale);
  const width = px(WIDTH);
  const height = px(HEIGHT);
  return {
    x: area.x + area.width - width - px(MARGIN),
    y: area.y + area.height - height - px(MARGIN),
    width,
    height,
  };
}

/** 크기를 되도록 지키면서 작업 영역 가운데에 둔다. */
export function centerRect(r: Rect, area: Rect): Rect {
  const width = Math.min(r.width, area.width);
  const height = Math.min(r.height, area.height);
  return {
    x: area.x + Math.round((area.width - width) / 2),
    y: area.y + Math.round((area.height - height) / 2),
    width,
    height,
  };
}

/** 저장해 둔 자리를 읽는다. 없거나 깨졌으면 null. */
export function parseRect(text: string | null): Rect | null {
  if (!text) return null;
  try {
    const r = JSON.parse(text) as Partial<Rect> | null;
    if (!r) return null;
    const { x, y, width, height } = r;
    if (![x, y, width, height].every(Number.isFinite) || width! <= 0 || height! <= 0) return null;
    return { x: x!, y: y!, width: width!, height: height! };
  } catch {
    return null;
  }
}

/** 창을 잡을 만큼 어느 모니터에든 걸쳐 있는지. */
export function onScreen(r: Rect, screens: Rect[]): boolean {
  return screens.some(
    (s) =>
      Math.min(r.x + r.width, s.x + s.width) - Math.max(r.x, s.x) >= GRAB &&
      Math.min(r.y + r.height, s.y + s.height) - Math.max(r.y, s.y) >= GRAB,
  );
}
