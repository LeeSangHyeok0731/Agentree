import "./style.css";
import { detailHtml, headerHtml, statusHtml, treeHtml } from "./render";
import { SAMPLE_PROJECT, fakeTick, sampleSnapshot } from "./sample";
import type { Update } from "./types";
import { applyUpdate, handleKey, newView, toggleCollapse, type Key, type View } from "./view";

const tauri = "__TAURI_INTERNALS__" in window;
const el = (id: string) => document.getElementById(id)!;
const headerEl = el("header");
const treeEl = el("tree");
const detailEl = el("detail");
const statusEl = el("status");

let view: View = newView({ sessions: [], warnings: 0 }, !new URLSearchParams(location.search).has("all"));
let project = "";
let onTop = false;
let lastTree = "";
let lastSelected: string | null = null;

function setHtml(target: HTMLElement, html: string): void {
  if (target.innerHTML !== html) target.innerHTML = html;
}

function draw(): void {
  const now = Date.now();
  const tree = treeHtml(view, now);
  if (tree !== lastTree) {
    treeEl.innerHTML = tree;
    lastTree = tree;
  }
  if (view.selected !== lastSelected) {
    lastSelected = view.selected;
    const sel = treeEl.querySelector<SVGGElement>(".node .sel")?.parentElement;
    sel?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
  setHtml(headerEl, headerHtml(project, view, onTop));
  setHtml(detailEl, detailHtml(view, now));
  setHtml(statusEl, statusHtml(view));
}

function update(u: Update): void {
  project = u.project;
  applyUpdate(view, u, Date.now());
  draw();
}

async function toggleTop(): Promise<void> {
  const next = !onTop;
  if (tauri) {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().setAlwaysOnTop(next);
  }
  onTop = next;
  draw();
}

async function closeWindow(): Promise<void> {
  if (!tauri) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  await getCurrentWindow().close();
}

const KEYS: Record<string, Key> = {
  ArrowUp: "up", k: "up",
  ArrowDown: "down", j: "down",
  ArrowLeft: "left", h: "left",
  ArrowRight: "right", l: "right",
  a: "toggleActive",
};

window.addEventListener("keydown", (e) => {
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  const key = KEYS[e.key];
  if (key) {
    handleKey(view, key);
    draw();
  } else if (e.key === "t") {
    void toggleTop();
  } else if (e.key === "q" || e.key === "Escape") {
    if (!tauri) return;
    void closeWindow();
  } else {
    return;
  }
  e.preventDefault();
});

function nodeId(e: Event): string | null {
  return (e.target as Element).closest<SVGGElement>("[data-id]")?.dataset.id ?? null;
}

treeEl.addEventListener("click", (e) => {
  const id = nodeId(e);
  if (id === null) return;
  view.selected = id;
  draw();
});
treeEl.addEventListener("dblclick", (e) => {
  const id = nodeId(e);
  if (id === null) return;
  toggleCollapse(view, id);
  draw();
});
headerEl.addEventListener("click", (e) => {
  const id = (e.target as Element).closest("button")?.id;
  if (id === "btn-active") {
    handleKey(view, "toggleActive");
    draw();
  } else if (id === "btn-top") {
    void toggleTop();
  }
});

setInterval(draw, 1000);

async function start(): Promise<void> {
  if (tauri) {
    // 이벤트 등록을 먼저 해야 get_state와의 사이에 온 갱신을 놓치지 않는다.
    const { listen } = await import("@tauri-apps/api/event");
    const { invoke } = await import("@tauri-apps/api/core");
    let gotEvent = false;
    await listen<Update>("tree", (e) => {
      gotEvent = true;
      update(e.payload);
    });
    const first = await invoke<Update>("get_state");
    if (!gotEvent) {
      view = newView(first.snapshot, view.activeOnly);
      update(first);
    }
  } else {
    const snap = sampleSnapshot();
    view = newView(snap, view.activeOnly);
    project = SAMPLE_PROJECT;
    draw();
    let seq = 0;
    setInterval(() => update(fakeTick(view.snapshot, ++seq)), 3000);
  }
}
void start();
