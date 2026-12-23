import "./style.css";
import { nodeTitle } from "./format";
import { conversationHtml, detailHtml, headerHtml, pickHtml, statusHtml, treeHtml, updateBarHtml } from "./render";
import { SAMPLE_PROJECT, fakeTick, sampleConversation, sampleSnapshot } from "./sample";
import { applyEvents, classify } from "./patch";
import { inside } from "./topdown";
import type { Entry, Message, Update, UpdateState } from "./types";
import { applyUpdate, handleKey, newView, selectedNode, startedWaiting, toggleCollapse, type Key, type View } from "./view";

const tauri = "__TAURI_INTERNALS__" in window;
const el = (id: string) => document.getElementById(id)!;
const headerEl = el("header");
const updateEl = el("updatebar");
const treeEl = el("tree");
const detailEl = el("detail");
const statusEl = el("status");
const convEl = el("conv");
const convTitleEl = el("conv-title");
const convBodyEl = el("conv-body");
/** 마지막으로 연 대화 요청 번호. 늦게 도착한 이전 결과는 버린다. */
let convSeq = 0;

let view: View = newView({ sessions: [], warnings: 0 }, !new URLSearchParams(location.search).has("all"));
let project = "";
let error = "";
let onTop = false;
const NOTIFY_KEY = "notify";
/** 입력 대기 알림. 켜고 끈 것을 기억한다. */
let notify = localStorage.getItem(NOTIFY_KEY) === "1";
let lastTree = "";
let lastSelected: string | null = null;
let lastMode = view.mode;
let updState: UpdateState = { kind: "none" };
/** check()가 돌려준 새 버전. 내려받기를 다시 시도할 때도 쓴다. */
let pendingUpdate: import("@tauri-apps/plugin-updater").Update | null = null;

function setHtml(target: HTMLElement, html: string): void {
  if (target.innerHTML !== html) target.innerHTML = html;
}

/** 나무 보기에서 선택한 상자가 창 안에 다 보이는지. */
function selectedInside(): boolean {
  const box = treeEl.querySelector(".box.sel")?.getBoundingClientRect();
  return box !== undefined && inside(box, treeEl.getBoundingClientRect());
}

/** 선택한 줄이나 상자가 보이게 스크롤한다. 상자는 양옆이 보이도록 가로 가운데로 옮긴다. */
function revealSelected(): void {
  if (view.mode !== "topdown") {
    treeEl.querySelector(".row.sel")?.scrollIntoView({ block: "nearest" });
  } else if (!selectedInside()) {
    treeEl.querySelector(".box.sel")?.scrollIntoView({ block: "nearest", inline: "center" });
  }
}

function draw(): void {
  const now = Date.now();
  // Tauri에서 아직 폴더를 고르지 않았으면 트리 대신 폴더 선택 안내
  const tree = tauri && project === "" ? pickHtml() : treeHtml(view, now);
  let reveal = view.selected !== lastSelected || view.mode !== lastMode;
  if (tree !== lastTree) {
    // 새 노드 때문에 나무가 밀려도, 보이던 선택 상자는 계속 보이게 한다
    const wasInside = view.mode === "topdown" && selectedInside();
    treeEl.innerHTML = tree;
    lastTree = tree;
    reveal ||= wasInside && !selectedInside();
  }
  lastSelected = view.selected;
  lastMode = view.mode;
  if (reveal) revealSelected();
  setHtml(headerEl, headerHtml(project, view, onTop, notify));
  setHtml(updateEl, updateBarHtml(updState));
  setHtml(detailEl, detailHtml(view, now));
  setHtml(statusEl, statusHtml(view, error));
}

function update(u: Update): void {
  if (u.project !== project) {
    // 다른 폴더로 바뀌면 접힘·선택·강조를 새로 시작한다 (보기 모드는 유지)
    project = u.project;
    const mode = view.mode;
    view = newView(u.snapshot, view.activeOnly);
    view.mode = mode;
  } else {
    if (notify && startedWaiting(view.snapshot, u.snapshot)) void requestAttention();
    applyUpdate(view, u, Date.now());
  }
  draw();
}

/** 폴더 선택 창을 띄우고, 고른 폴더로 감시 대상을 바꾼다. */
async function pickFolder(): Promise<void> {
  if (!tauri) return;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const dir = await open({
    directory: true,
    title: "Claude Code를 실행한 폴더 선택",
    defaultPath: project || undefined,
  });
  if (typeof dir !== "string") return; // 취소
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    await invoke("open_project", { path: dir });
    error = "";
  } catch (e) {
    error = `폴더를 열지 못했습니다: ${String(e)}`;
  }
  draw();
}

/** 선택한 노드의 대화를 창 안 패널로 연다. */
async function openConversation(): Promise<void> {
  const n = selectedNode(view);
  if (!n) return;
  const seq = ++convSeq;
  convTitleEl.textContent = `대화 · ${nodeTitle(n)}`;
  convBodyEl.innerHTML = conversationHtml(null);
  convEl.hidden = false;
  convBodyEl.focus();
  let result: Entry[] | string;
  if (tauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      result = await invoke<Entry[]>("get_conversation", { project, id: n.id });
    } catch (e) {
      result = String(e);
    }
  } else {
    result = sampleConversation();
  }
  if (seq !== convSeq || convEl.hidden) return;
  convBodyEl.innerHTML = conversationHtml(result);
  convBodyEl.scrollTop = 0;
}

function closeConversation(): void {
  convSeq++;
  convEl.hidden = true;
  convBodyEl.innerHTML = "";
}

/** "최신 버전입니다"를 보여주는 시간. */
const LATEST_SHOWN_MS = 5000;

/**
 * 새 버전이 있는지 확인한다. 켤 때의 확인은 실패해도 조용히 넘어가고,
 * 버튼으로 확인하면(manual) 진행 상태와 최신 여부, 실패를 보여준다.
 */
async function checkUpdate(manual = false): Promise<void> {
  if (updState.kind === "downloading" || updState.kind === "installing" || updState.kind === "checking") return;
  if (!tauri) {
    if (manual) showBriefly({ kind: "latest", version: "개발 화면" });
    return;
  }
  if (manual) {
    updState = { kind: "checking" };
    draw();
  }
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    if (await invoke<boolean>("update_disabled")) {
      if (manual) showBriefly({ kind: "disabled" });
      return;
    }
    const { check } = await import("@tauri-apps/plugin-updater");
    const u = await check();
    if (u) {
      pendingUpdate = u;
      updState = { kind: "available", version: u.version };
      draw();
    } else if (manual) {
      const { getVersion } = await import("@tauri-apps/api/app");
      showBriefly({ kind: "latest", version: await getVersion() });
    }
  } catch (e) {
    if (manual) {
      updState = { kind: "check-error", message: String(e) };
      draw();
    }
  }
}

/** 확인 결과를 잠깐 보여주고 감춘다. */
function showBriefly(shown: UpdateState): void {
  updState = shown;
  draw();
  setTimeout(() => {
    if (updState === shown) {
      updState = { kind: "none" };
      draw();
    }
  }, LATEST_SHOWN_MS);
}

/** 새 버전을 내려받아 설치하고 앱을 다시 켠다. */
async function installUpdate(): Promise<void> {
  const u = pendingUpdate;
  if (!u || updState.kind === "downloading" || updState.kind === "installing") return;
  let total: number | null = null;
  let got = 0;
  updState = { kind: "downloading", percent: null };
  draw();
  try {
    await u.downloadAndInstall((ev) => {
      if (ev.event === "Started") {
        total = ev.data.contentLength ?? null;
      } else if (ev.event === "Progress") {
        got += ev.data.chunkLength;
        updState = { kind: "downloading", percent: total ? Math.min(100, (got / total) * 100) : null };
      } else {
        updState = { kind: "installing" };
      }
      draw();
    });
    // Windows는 설치 프로그램이 앱을 닫고 새 버전을 띄운다. 그 밖에서는 직접 다시 켠다.
    const { relaunch } = await import("@tauri-apps/plugin-process");
    await relaunch();
  } catch (e) {
    updState = { kind: "error", message: String(e) };
    draw();
  }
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

function toggleNotify(): void {
  notify = !notify;
  localStorage.setItem(NOTIFY_KEY, notify ? "1" : "0");
  draw();
}

/** 창을 볼 때까지 작업 표시줄 아이콘을 깜빡인다. 이미 보고 있으면 아무 일도 없다. */
async function requestAttention(): Promise<void> {
  if (!tauri) return;
  const { getCurrentWindow, UserAttentionType } = await import("@tauri-apps/api/window");
  await getCurrentWindow().requestUserAttention(UserAttentionType.Critical);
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
  v: "cycleView",
  " ": "fold",
};

window.addEventListener("keydown", (e) => {
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  if (!convEl.hidden) {
    // 대화 보기에서는 스크롤만 브라우저에 맡기고, 닫기 키만 처리한다
    if (e.key === "Escape" || e.key === "q" || e.key === "Enter") {
      closeConversation();
      e.preventDefault();
    }
    return;
  }
  if (e.key === "Enter") {
    void openConversation();
    e.preventDefault();
    return;
  }
  // Space는 나무 보기에서만 쓴다. 다른 보기에서는 포커스된 버튼을 누르는 기본 동작을 남긴다
  const key = e.key === " " && view.mode !== "topdown" ? undefined : KEYS[e.key];
  if (key) {
    handleKey(view, key);
    draw();
  } else if (e.key === "o") {
    void pickFolder();
  } else if (e.key === "t") {
    void toggleTop();
  } else if (e.key === "n") {
    toggleNotify();
  } else if (e.key === "q" || e.key === "Escape") {
    if (!tauri) return;
    void closeWindow();
  } else {
    return;
  }
  e.preventDefault();
});

function nodeId(e: Event): string | null {
  return (e.target as Element).closest<HTMLElement>("[data-id]")?.dataset.id ?? null;
}

treeEl.addEventListener("click", (e) => {
  if ((e.target as Element).closest("#btn-pick")) {
    void pickFolder();
    return;
  }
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
detailEl.addEventListener("click", (e) => {
  if ((e.target as Element).closest("#btn-conv")) void openConversation();
});
el("btn-conv-close").addEventListener("click", closeConversation);
updateEl.addEventListener("click", (e) => {
  const t = e.target as Element;
  if (t.closest("#btn-update")) void installUpdate();
  else if (t.closest("#btn-recheck")) void checkUpdate(true);
});
headerEl.addEventListener("click", (e) => {
  const id = (e.target as Element).closest("button")?.id;
  if (id === "btn-mode") {
    handleKey(view, "cycleView");
    draw();
  } else if (id === "btn-active") {
    handleKey(view, "toggleActive");
    draw();
  } else if (id === "btn-folder") {
    void pickFolder();
  } else if (id === "btn-top") {
    void toggleTop();
  } else if (id === "btn-notify") {
    toggleNotify();
  } else if (id === "btn-check") {
    void checkUpdate(true);
  }
});

setInterval(draw, 1000);

async function start(): Promise<void> {
  if (tauri) {
    // 이벤트 등록을 먼저 해야 get_state와의 사이에 온 갱신을 놓치지 않는다.
    const { listen } = await import("@tauri-apps/api/event");
    const { invoke } = await import("@tauri-apps/api/core");
    // 순번이 끊기면(get_state 응답 전에 patch가 오는 등) 전체 상태를 다시 받는다.
    // 그동안 온 patch는 모아 두었다가, 순번이 이어지면 차례로 반영한다.
    let lastSeq = -1;
    let resyncing = false;
    const pending = new Map<number, Message>();
    const apply = (msg: Message): void => {
      const step = classify(msg, lastSeq);
      if (step.kind === "full") {
        lastSeq = msg.seq;
        update({ project: step.project, snapshot: step.snapshot, added: [] });
      } else if (step.kind === "patch") {
        lastSeq = msg.seq;
        update({ project: step.project, snapshot: applyEvents(view.snapshot, step.events), added: step.added });
      } else if (step.kind === "resync") {
        pending.set(msg.seq, msg);
        if (!resyncing) {
          resyncing = true;
          void invoke<Message>("get_state")
            .then(receive)
            .finally(() => (resyncing = false));
        }
      }
    };
    const receive = (msg: Message): void => {
      apply(msg);
      for (const seq of pending.keys()) if (seq <= lastSeq) pending.delete(seq);
      for (let next = pending.get(lastSeq + 1); next; next = pending.get(lastSeq + 1)) {
        pending.delete(next.seq);
        apply(next);
      }
    };
    await listen<Message>("tree", (e) => receive(e.payload));
    receive(await invoke<Message>("get_state"));
    draw();
    void checkUpdate();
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
