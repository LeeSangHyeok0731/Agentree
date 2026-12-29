import "./style.css";
import { copyText } from "./clipboard";
import { debounce } from "./debounce";
import { nodeTitle } from "./format";
import { LANGS, changeLang, isLang, lang, setLang, t, type Key as TextKey, type Lang } from "./i18n";
import { conversationHtml, detailHtml, fillTimes, headerHtml, helpHtml, langMenuHtml, pickHtml, statusHtml, treeHtml, updateBarHtml } from "./render";
import { SAMPLE_PROJECT, SAMPLE_VERSION, fakeTick, sampleConversation, sampleSnapshot, sampleTitles } from "./sample";
import { applyEvents, classify } from "./patch";
import { pipHtml } from "./pip";
import { inside } from "./topdown";
import { afterCheck, nextCheck } from "./updates";
import { ALL_PROJECTS, type ConversationChange, type Entry, type Message, type Update, type UpdateState } from "./types";
import { applyUpdate, handleKey, langMenuKey, newView, openLangMenu, selectedNode, selectedSession, shortcut, showProject, shownPrs, startedWaiting, toggleCollapse, togglePrs, type Key, type View } from "./view";

const tauri = "__TAURI_INTERNALS__" in window;
const el = (id: string) => document.getElementById(id)!;
const headerEl = el("header");
const langEl = el("lang-menu");
const updateEl = el("updatebar");
const treeEl = el("tree");
const detailEl = el("detail");
const statusEl = el("status");
const convEl = el("conv");
const convTitleEl = el("conv-title");
const convBodyEl = el("conv-body");
const convSearchEl = el("conv-search") as HTMLInputElement;
const convCountEl = el("conv-count");
const helpEl = el("help");
const helpBodyEl = el("help-body");
const capsEl = el("caps");
const pipEl = el("pip");
const pipBodyEl = el("pip-body");
/** 마지막으로 연 대화 요청 번호. 늦게 도착한 이전 결과는 버린다. */
let convSeq = 0;

let view: View = newView({ sessions: [], warnings: 0 }, !new URLSearchParams(location.search).has("all"));
let project = "";
/** 아래 줄에 보일 오류. 언어를 바꾸면 다시 쓰도록 문구 대신 만드는 함수를 둔다. */
let error: (() => string) | null = null;
/** 쓸 언어를 알았는지. 그 전에는 다른 언어가 잠깐 보이지 않게 아무것도 그리지 않는다. */
let ready = false;
/** 앱이 켠 뒤 처음 보여줄 폴더를 읽는 중인지. */
let loading = true;
let pip = false;
/** 창을 바꾸는 중. 그동안 다시 누른 것은 무시한다. */
let pipBusy = false;
const NOTIFY_KEY = "notify";
/** 입력 대기 알림. 켜고 끈 것을 기억한다. */
let notify = localStorage.getItem(NOTIFY_KEY) === "1";
/** PR 주소 → GitHub에서 읽은 제목. 읽지 못했으면 null이고, 아직 답을 받지 못했으면 없다. */
const prTitles = new Map<string, string | null>();
/** 제목을 물어본 PR과 그 시각(ms). */
const titlesAsked = new Map<string, number>();
const TITLE_RETRY_MS = 60_000;
/** 방금 링크를 복사한 PR의 주소. 복사했다는 표시를 잠깐 보여준다. */
let copiedPr: string | null = null;
let copiedTimer: ReturnType<typeof setTimeout> | undefined;
const COPIED_SHOWN_MS = 1500;
let lastTree = "";
let lastSelected: string | null = null;
let lastMode = view.mode;
let updState: UpdateState = { kind: "none" };
/** check()가 돌려준 새 버전. 내려받기를 다시 시도할 때도 쓴다. */
let pendingUpdate: import("@tauri-apps/plugin-updater").Update | null = null;
/** 스스로 새 버전을 확인할 시각(ms). 켠 직후의 첫 확인이 정한다. */
let checkAt = Infinity;

/** 자리마다 마지막으로 그린 HTML. innerHTML은 브라우저가 고쳐 돌려주므로 비교할 수 없다. */
const drawn = new Map<HTMLElement, string>();

/** 바뀐 때만 다시 그려서 버튼의 포커스와 누르던 자리를 지킨다. */
function setHtml(target: HTMLElement, html: string): void {
  if (drawn.get(target) === html) return;
  target.innerHTML = html;
  drawn.set(target, html);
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
  if (!ready) return;
  const now = Date.now();
  pipEl.hidden = !pip;
  if (pip) {
    setHtml(pipBodyEl, pipHtml(view.snapshot, now));
    fillTimes(pipBodyEl, now);
    return;
  }
  // Tauri에서 아직 연 폴더가 없으면 트리 대신 읽는 중이거나 폴더를 고르라는 안내
  const tree = tauri && project === "" ? pickHtml(loading) : treeHtml(view, now, project === ALL_PROJECTS);
  let reveal = view.selected !== lastSelected || view.mode !== lastMode;
  if (tree !== lastTree) {
    // 새 노드 때문에 나무가 밀려도, 보이던 선택 상자는 계속 보이게 한다
    const wasInside = view.mode === "topdown" && selectedInside();
    treeEl.innerHTML = tree;
    lastTree = tree;
    reveal ||= wasInside && !selectedInside();
  }
  fillTimes(treeEl, now);
  lastSelected = view.selected;
  lastMode = view.mode;
  if (reveal) revealSelected();
  setHtml(headerEl, headerHtml(project, view, notify));
  drawLangMenu();
  setHtml(updateEl, updateBarHtml(updState));
  setHtml(detailEl, detailHtml(view, now, prTitles, copiedPr));
  fillTimes(detailEl, now);
  setHtml(statusEl, statusHtml(view, error?.()));
  void askTitles(now);
}

function drawLangMenu(): void {
  setHtml(langEl, langMenuHtml(view));
  langEl.hidden = view.langMenu === null;
  if (view.langMenu !== null) langEl.setAttribute("aria-activedescendant", `lang-${LANGS[view.langMenu]!.code}`);
}

function update(u: Update): void {
  if (u.project !== project) {
    project = u.project;
    view = showProject(view, u.snapshot);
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
    title: t("pick.dialog"),
    defaultPath: project === ALL_PROJECTS ? undefined : project || undefined,
  });
  if (typeof dir !== "string") return; // 취소
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    await invoke("open_project", { path: dir });
    error = null;
  } catch (e) {
    error = () => t("error.open_folder", { reason: String(e) });
  }
  draw();
}

/** 폴더 하나 보기와 켜져 있는 모든 프로젝트 보기를 오간다. */
async function toggleAll(): Promise<void> {
  if (!tauri) return;
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    const shown = await invoke<boolean>("show_all", { on: project !== ALL_PROJECTS });
    error = null;
    // 돌아갈 폴더가 없으면 고르게 한다
    if (!shown) await pickFolder();
  } catch (e) {
    error = () => t("error.open_projects", { reason: String(e) });
  }
  draw();
}

/** 열려 있는 대화. entries가 null이면 읽는 중, 문자열이면 읽지 못한 이유. */
let conv: { project: string; id: string; entries: Entry[] | string | null } | null = null;
/** 지금 보고 있는 일치의 번호 (0부터). */
let convHit = 0;

function convMarks(): NodeListOf<HTMLElement> {
  return convBodyEl.querySelectorAll("mark");
}

/** 지금 일치를 표시하고 수를 적는다. move면 그 자리로 스크롤한다. */
function showHit(move: boolean): void {
  const marks = convMarks();
  convHit = marks.length === 0 ? 0 : (convHit + marks.length) % marks.length;
  convBodyEl.querySelector("mark.cur")?.classList.remove("cur");
  marks[convHit]?.classList.add("cur");
  if (move) marks[convHit]?.scrollIntoView({ block: "center" });
  convCountEl.textContent = convSearchEl.value === "" ? "" : marks.length ? `${convHit + 1}/${marks.length}` : t("conv.no_match");
}

function drawConversation(): void {
  convBodyEl.innerHTML = conversationHtml(conv?.entries ?? null, convSearchEl.value);
  showHit(false);
}

/** 검색 표시만 벗긴다. 다시 그리면 화면 밖 항목의 높이를 새로 어림하느라 보던 자리가 밀린다. */
function clearMarks(): void {
  for (const m of convMarks()) {
    const parent = m.parentNode;
    m.replaceWith(...m.childNodes);
    parent?.normalize();
  }
  showHit(false);
}

/** 바뀐 검색어로 표시를 다시 하고 첫 일치로 간다. 일치가 없으면 보던 자리를 그대로 둔다. */
function searchConversation(): void {
  convHit = 0;
  const html = conversationHtml(conv?.entries ?? null, convSearchEl.value);
  if (html.includes("<mark>")) {
    convBodyEl.innerHTML = html;
    showHit(true);
  } else {
    clearMarks();
  }
}
/** 긴 대화는 한 글자마다 다시 그리면 입력이 밀린다. */
const convSearch = debounce(searchConversation, 150);

/** 선택한 노드의 대화를 창 안 패널로 연다. */
async function openConversation(): Promise<void> {
  const n = selectedNode(view);
  if (!n) return;
  const seq = ++convSeq;
  const opened: NonNullable<typeof conv> = { project: selectedSession(view)?.project ?? project, id: n.id, entries: null };
  conv = opened;
  convTitleEl.textContent = t("conv.title", { title: nodeTitle(n) });
  convSearch.cancel();
  convSearchEl.value = "";
  convHit = 0;
  drawConversation();
  convEl.hidden = false;
  convBodyEl.focus();
  if (tauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      opened.entries = await invoke<Entry[]>("get_conversation", { project: opened.project, id: opened.id });
    } catch (e) {
      opened.entries = String(e);
    }
  } else {
    opened.entries = sampleConversation();
  }
  if (seq !== convSeq) return;
  drawConversation();
  convBodyEl.scrollTop = 0;
}

let convPolling = false;
/** 열어 둔 대화에 새로 붙은 내용을 반영한다. 맨 아래를 보고 있었으면 따라 내려간다. */
async function pollConversation(): Promise<void> {
  const c = conv;
  if (!tauri || convPolling || !c || !Array.isArray(c.entries)) return;
  const seq = convSeq;
  convPolling = true;
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    const change = await invoke<ConversationChange>("poll_conversation", { project: c.project, id: c.id });
    if (seq !== convSeq || change.kind === "same") return;
    const atEnd = convBodyEl.scrollHeight - convBodyEl.scrollTop - convBodyEl.clientHeight < 8;
    if (change.kind === "appended" && c.entries.length > 0) {
      // 뒤에만 붙여서, 글자를 선택해 둔 것이 풀리지 않게 한다
      c.entries.push(...change.entries);
      convBodyEl.insertAdjacentHTML("beforeend", conversationHtml(change.entries, convSearchEl.value));
      showHit(false);
    } else {
      const top = convBodyEl.scrollTop;
      c.entries = change.entries;
      drawConversation();
      convBodyEl.scrollTop = top;
    }
    if (atEnd) convBodyEl.scrollTop = convBodyEl.scrollHeight;
  } catch {
    // 잠깐 읽지 못하면 보던 내용을 그대로 두고 다음에 다시 읽는다
  } finally {
    convPolling = false;
  }
}

function closeConversation(): void {
  convSeq++;
  convSearch.cancel();
  conv = null;
  convEl.hidden = true;
  convBodyEl.innerHTML = "";
  if (tauri) void import("@tauri-apps/api/core").then(({ invoke }) => invoke("close_conversation"));
}

/** 다음(1)이나 이전(-1) 일치로 간다. */
function moveHit(step: 1 | -1): void {
  convHit += step;
  showHit(true);
}

/** 대화 보기의 키. 스크롤은 브라우저에 맡긴다. */
function conversationKey(e: KeyboardEvent): void {
  // 한글을 조합하는 중의 Enter와 Esc는 입력기가 쓴다
  if (e.isComposing) return;
  const typing = e.target === convSearchEl;
  const pressed = shortcut(e.key);
  const find = pressed === "f" && (e.ctrlKey || e.metaKey) && !e.altKey;
  if (!find && (e.ctrlKey || e.metaKey || e.altKey)) return;
  const searching = convSearchEl.value !== "";
  if (find || (!typing && e.key === "/")) {
    convSearchEl.focus();
    convSearchEl.select();
  } else if ((e.key === "Escape" && (searching || typing)) || (pressed === "q" && searching && !typing)) {
    convSearch.cancel();
    convSearchEl.value = "";
    clearMarks();
    convBodyEl.focus();
  } else if (searching && (e.key === "Enter" || (!typing && pressed === "n"))) {
    // 입력하자마자 누르면 첫 일치로 간다
    if (!convSearch.flush()) moveHit(e.shiftKey ? -1 : 1);
  } else if (!typing && (e.key === "Escape" || pressed === "q" || e.key === "Enter")) {
    // 누르고 있던 Enter의 반복 입력이 방금 연 대화를 닫지 않게 한다
    if (!(e.key === "Enter" && e.repeat)) closeConversation();
  } else {
    return;
  }
  e.preventDefault();
}

/** "최신 버전입니다"를 보여주는 시간. */
const LATEST_SHOWN_MS = 5000;

/**
 * 새 버전이 있는지 확인한다. 켤 때와 켜 둔 동안의 확인은 실패해도 조용히 넘어가고,
 * 버튼으로 확인하면(manual) 진행 상태와 최신 여부, 실패를 보여준다.
 */
async function checkUpdate(manual = false): Promise<void> {
  if (updState.kind === "downloading" || updState.kind === "installing" || updState.kind === "checking") return;
  if (!tauri) {
    if (manual) showBriefly({ kind: "latest", version: SAMPLE_VERSION });
    return;
  }
  if (manual) {
    updState = { kind: "checking" };
    draw();
  }
  checkAt = nextCheck(Date.now(), false);
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    if (await invoke<boolean>("update_disabled")) {
      checkAt = Infinity;
      if (manual) showBriefly({ kind: "disabled" });
      return;
    }
    const { check } = await import("@tauri-apps/plugin-updater");
    const u = await check();
    checkAt = nextCheck(Date.now(), true);
    if (u) {
      const next = afterCheck(updState, u.version);
      if (!next) return;
      pendingUpdate = u;
      updState = next;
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

/** 실행 상황만 보이는 작은 창과 보통 창을 오간다. */
async function togglePip(): Promise<void> {
  if (pipBusy) return;
  pipBusy = true;
  try {
    if (pip) {
      if (tauri) await (await import("./pipWindow")).leavePip();
      pip = false;
    } else {
      if (!convEl.hidden) closeConversation();
      // 창이 줄어드는 동안 큰 화면이 찌그러져 보이지 않게 먼저 그린다
      pip = true;
      draw();
      if (tauri) await (await import("./pipWindow")).enterPip();
    }
    error = null;
  } catch (e) {
    pip = false;
    error = () => t("error.change_window", { reason: e instanceof Error ? e.message : String(e) });
  } finally {
    pipBusy = false;
  }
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

/** 보이는 PR 가운데 제목을 모르는 것을 GitHub에 묻는다. 못 읽으면 주소를 보여주고 나중에 다시 묻는다. */
async function askTitles(now: number): Promise<void> {
  const urls = shownPrs(view).filter((u) => prTitles.get(u) == null && now - (titlesAsked.get(u) ?? -Infinity) >= TITLE_RETRY_MS);
  if (urls.length === 0) return;
  for (const u of urls) titlesAsked.set(u, now);
  let titles: Record<string, string> = sampleTitles;
  if (tauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      titles = await invoke<Record<string, string>>("pr_titles", { urls });
    } catch {
      titles = {};
    }
  }
  for (const url of urls) prTitles.set(url, titles[url] ?? null);
  draw();
}

/** PR 링크를 클립보드에 넣는다. */
async function copyPr(url: string): Promise<void> {
  try {
    await copyText(url);
    error = null;
    copiedPr = url;
    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => {
      copiedPr = null;
      draw();
    }, COPIED_SHOWN_MS);
  } catch (e) {
    error = () => t("error.copy_link", { reason: e instanceof Error ? e.message : String(e) });
  }
  draw();
}

/** PR을 브라우저로 연다. */
async function openPr(url: string): Promise<void> {
  if (!tauri) return;
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    await invoke("open_pr", { url });
    error = null;
  } catch (e) {
    error = () => t("error.open_pr", { reason: String(e) });
  }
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
  v: "cycleView",
  " ": "fold",
};

/** 매번 그리지 않는 문구(index.html, 도움말)를 지금 언어로 채운다. */
function fillText(): void {
  document.documentElement.lang = lang();
  for (const e of document.querySelectorAll<HTMLElement>("[data-t]")) e.textContent = t(e.dataset.t as TextKey);
  for (const e of document.querySelectorAll<HTMLElement>("[data-t-title]")) e.title = t(e.dataset.tTitle as TextKey);
  for (const e of document.querySelectorAll<HTMLElement>("[data-t-label]")) e.ariaLabel = t(e.dataset.tLabel as TextKey);
  convSearchEl.placeholder = t(convSearchEl.dataset.tPlaceholder as TextKey);
  helpBodyEl.innerHTML = helpHtml();
}

/** 언어 목록을 닫으면 포커스를 돌려줄 요소의 id. 목록을 열 때 정한다. */
let langBack = "";

/** 언어 목록을 연다. 포커스는 목록에 두고 고른 줄은 aria-activedescendant로 알린다. */
function showLangMenu(back: string): void {
  langBack = back;
  openLangMenu(view);
  draw();
  langEl.focus();
}

/** 고른 언어로 모두 다시 그린다. 저장하지 못했으면 아래 줄에 알린다. */
async function chooseLang(code: Lang): Promise<void> {
  const done = changeLang(code, async (cmd, args) => {
    if (!tauri) return code;
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke(cmd, args);
  });
  fillText();
  draw();
  const reason = await done;
  error = reason === null ? null : () => reason;
  fillText();
  draw();
}

/** 언어 목록이 열려 있을 때의 키. 가려진 화면의 단축키는 막는다. */
function langKey(e: KeyboardEvent): void {
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  // 목록을 연 키를 길게 눌러도 바로 고르거나 닫지 않는다
  const moves = e.key === "ArrowUp" || e.key === "ArrowDown";
  if (!e.repeat || moves) {
    const code = langMenuKey(view, shortcut(e.key));
    if (code) void chooseLang(code);
    else draw();
    if (view.langMenu === null) document.getElementById(langBack)?.focus();
    else langEl.querySelector(".sel")?.scrollIntoView({ block: "nearest" });
  }
  // Tab은 목록을 닫고 다음 버튼으로 넘어간다
  if (e.key !== "Tab") e.preventDefault();
}

function openHelp(): void {
  helpEl.hidden = false;
  helpBodyEl.scrollTop = 0;
  helpBodyEl.focus();
}

/** 도움말을 닫고 보던 화면으로 돌아간다. */
function closeHelp(): void {
  helpEl.hidden = true;
  if (convEl.hidden) helpBodyEl.blur();
  else convBodyEl.focus();
}

/** Caps Lock 상태는 키보드나 마우스 이벤트가 올 때만 알 수 있다. */
function showCaps(e: KeyboardEvent | MouseEvent): void {
  capsEl.hidden = !e.getModifierState("CapsLock");
}
// Caps Lock 키 자체는 뗄 때 바뀐 상태가 확실하다
for (const type of ["keydown", "keyup", "mousemove", "mousedown"] as const) {
  window.addEventListener(type, showCaps, { capture: true });
}

window.addEventListener("keydown", (e) => {
  if (!ready) return;
  const pressed = shortcut(e.key);
  if (pip) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    // 길게 눌러 반복되는 키로는 창을 거듭 바꾸지 않는다
    if (!e.repeat && (pressed === "t" || e.key === "Escape")) void togglePip();
    // 아래에 가려진 화면이 키를 받지 않게 한다
    e.preventDefault();
    return;
  }
  if (view.langMenu !== null) {
    langKey(e);
    return;
  }
  if (!helpEl.hidden) {
    // 스크롤 키는 브라우저에 맡기고, 가려진 화면의 단축키는 막는다
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (!["?", "Escape", "Enter", "q"].includes(pressed)) return;
    if (!e.repeat) closeHelp();
    e.preventDefault();
    return;
  }
  if (pressed === "?" && e.target !== convSearchEl && !e.ctrlKey && !e.metaKey && !e.altKey) {
    openHelp();
    e.preventDefault();
    return;
  }
  if (!convEl.hidden) {
    conversationKey(e);
    return;
  }
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  if ((e.key === "Enter" || e.key === " ") && document.activeElement?.id === "btn-lang") {
    // 🌐 버튼은 키보드로도 눌러야 하므로 대화 열기와 접기 대신 브라우저에 맡긴다
    if (e.repeat) e.preventDefault();
    return;
  }
  if (e.key === "Enter") {
    // 언어를 고르느라 누르고 있던 Enter가 대화까지 열지 않게 한다
    if (!e.repeat) void openConversation();
    e.preventDefault();
    return;
  }
  // Space는 나무 보기에서만 쓴다. 다른 보기에서는 포커스된 버튼을 누르는 기본 동작을 남긴다
  const key = e.key === " " && view.mode !== "topdown" ? undefined : KEYS[pressed];
  if (key) {
    handleKey(view, key);
    draw();
  } else if (pressed === "o") {
    void pickFolder();
  } else if (pressed === "p") {
    void toggleAll();
  } else if (pressed === "t") {
    if (!e.repeat) void togglePip();
  } else if (pressed === "r") {
    togglePrs(view);
    draw();
  } else if (pressed === "n") {
    toggleNotify();
  } else if (pressed === "g") {
    if (!e.repeat) showLangMenu(document.activeElement?.id ?? "");
  } else if (pressed === "q") {
    // 대화 보기를 닫으려고 길게 누른 q가 이어져 앱이 닫히면 안 된다
    if (!tauri || e.repeat) return;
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
  const target = e.target as Element;
  if (target.closest("#btn-conv")) void openConversation();
  const pr = target.closest<HTMLElement>("[data-pr]")?.dataset.pr;
  if (pr) void openPr(pr);
  const copy = target.closest<HTMLElement>("[data-copy]")?.dataset.copy;
  if (copy) void copyPr(copy);
  if (target.closest("#btn-prs")) {
    togglePrs(view);
    draw();
  }
});
el("btn-conv-close").addEventListener("click", closeConversation);
convSearchEl.addEventListener("input", () => convSearch.call());
updateEl.addEventListener("click", (e) => {
  const target = e.target as Element;
  if (target.closest("#btn-update")) void installUpdate();
  else if (target.closest("#btn-recheck")) void checkUpdate(true);
});
statusEl.addEventListener("click", (e) => {
  if ((e.target as Element).closest("#btn-help")) openHelp();
});
el("btn-help-close").addEventListener("click", closeHelp);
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
  } else if (id === "btn-all") {
    void toggleAll();
  } else if (id === "btn-pip") {
    void togglePip();
  } else if (id === "btn-notify") {
    toggleNotify();
  } else if (id === "btn-lang") {
    // 마우스로 열었으면(detail이 0이 아님) 닫은 뒤 Enter가 다시 대화를 열도록 포커스를 돌려주지 않는다
    showLangMenu(e.detail === 0 ? id : "");
  } else if (id === "btn-check") {
    void checkUpdate(true);
  }
});

langEl.addEventListener("click", (e) => {
  const code = (e.target as Element).closest<HTMLElement>("[data-lang]")?.dataset.lang;
  if (!code || !isLang(code)) return;
  view.langMenu = null;
  void chooseLang(code);
});
// 바깥을 누르면 닫는다. 누른 버튼이 새로 그려지기 전에 먼저 처리한다
window.addEventListener("click", (e) => {
  const target = e.target as Element;
  if (view.langMenu === null || target.closest("#lang-menu")) return;
  view.langMenu = null;
  draw();
  // 🌐를 다시 누른 것은 닫기만 한다
  if (target.closest("#btn-lang")) e.stopPropagation();
}, { capture: true });

/** 누른 자리. 조금 움직인 뒤에 창을 끌어야 더블클릭이 산다. */
let pressed: { x: number; y: number } | null = null;
pipEl.addEventListener("mousedown", (e) => {
  const onButton = (e.target as Element).closest("button") !== null;
  pressed = e.button === 0 && !onButton ? { x: e.clientX, y: e.clientY } : null;
});
pipEl.addEventListener("mousemove", (e) => {
  if (!pressed) return;
  if ((e.buttons & 1) === 0) {
    pressed = null;
  } else if (Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) > 3) {
    pressed = null;
    if (tauri) void import("./pipWindow")
      .then((w) => w.dragWindow())
      // 끌기에 실패하면 창이 안 움직일 뿐이라 따로 알리지 않는다
      .catch(() => {});
  }
});
pipEl.addEventListener("dblclick", (e) => {
  if (!(e.target as Element).closest("button")) void togglePip();
});
el("btn-pip-exit").addEventListener("click", () => void togglePip());

/** 앱이 정한 언어(저장한 선택이나 컴퓨터의 언어). 읽지 못하면 영어를 쓴다. */
async function appLanguage(): Promise<string> {
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("get_language");
  } catch {
    return "en";
  }
}

/** 1초마다 하는 일. */
function tick(): void {
  draw();
  void pollConversation();
  if (Date.now() >= checkAt) void checkUpdate();
}

async function start(): Promise<void> {
  if (tauri) {
    const code = await appLanguage();
    setLang(isLang(code) ? code : "en");
  }
  fillText();
  ready = true;
  setInterval(tick, 1000);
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
        loading = step.loading;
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
