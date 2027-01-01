import "./style.css";
import { invoke, tauri } from "./backend";
import { copyText } from "./clipboard";
import { closeConversation, conversationKey, focusConversation, isConversationOpen, isSearchBox, openConversation, pollConversation } from "./conversation";
import { el, hasModifier, setHtml } from "./dom";
import { LANGS, changeLang, isLang, lang, setLang, t, type Key as TextKey, type Lang } from "./i18n";
import { applyEvents } from "./patch";
import { pipHtml } from "./pip";
import { askTitles, prTitles } from "./prTitles";
import { detailHtml, fillTimes, headerHtml, helpHtml, langMenuHtml, pickHtml, settingsHtml, statusHtml, treeHtml, updateBarHtml } from "./render";
import { SAMPLE_PROJECT, SAMPLE_VERSION, fakeTick, sampleSnapshot } from "./sample";
import { ALL_KEY, NOTIFY_KEY, isOn, remember, rememberMode, savedMode } from "./remembered";
import { receiver } from "./sync";
import { inside } from "./topdown";
import { ALL_PROJECTS, type Message, type StartOptions, type Update } from "./types";
import { checkUpdate, checkWhenDue, installUpdate, onUpdateChange, updateState } from "./updater";
import { canInstall } from "./updates";
import { MODES, applyUpdate, handleKey, langMenuKey, newView, openLangMenu, selectedNode, selectedSession, shortcut, showProject, shownPrs, startedWaiting, toggleCollapse, togglePrs, type Key, type Mode, type View } from "./view";

const headerEl = el("header");
const settingsEl = el("settings");
const langEl = el("lang-menu");
const updateEl = el("updatebar");
const treeEl = el("tree");
const detailEl = el("detail");
const statusEl = el("status");
const helpEl = el("help");
const helpBodyEl = el("help-body");
const capsEl = el("caps");
const pipEl = el("pip");
const pipBodyEl = el("pip-body");
let view: View = newView({ sessions: [], warnings: 0 }, !isOn(ALL_KEY) && !new URLSearchParams(location.search).has("all"));
view.mode = savedMode();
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
/** 입력 대기 알림. 켜고 끈 것을 기억한다. */
let notify = isOn(NOTIFY_KEY);
/** 설정 창이 열려 있는지. */
let settingsOpen = false;
/** 설정 창에 보일 앱의 버전. 알기 전에는 비어 있다. */
let version = tauri ? "" : SAMPLE_VERSION;
/** 방금 링크를 복사한 PR의 주소. 복사했다는 표시를 잠깐 보여준다. */
let copiedPr: string | null = null;
let copiedTimer: ReturnType<typeof setTimeout> | undefined;
const COPIED_SHOWN_MS = 1500;
let lastTree = "";
let lastSelected: string | null = null;
let lastMode = view.mode;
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
  drawSettings();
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
  setHtml(headerEl, headerHtml(project, settingsOpen));
  drawLangMenu();
  setHtml(updateEl, updateBarHtml(updateState()));
  setHtml(detailEl, detailHtml(view, now, prTitles, copiedPr));
  fillTimes(detailEl, now);
  setHtml(statusEl, statusHtml(view, error?.()));
  void askTitles(shownPrs(view), now).then((isNew) => isNew && draw());
}

function drawSettings(): void {
  settingsEl.hidden = !settingsOpen;
  if (!settingsOpen) return;
  // 값을 바꾸면 단추를 새로 그리므로, 키보드로 옮겨 다니던 자리를 되찾아 준다
  const focused = settingsEl.contains(document.activeElement) ? document.activeElement!.id : "";
  setHtml(settingsEl, settingsHtml(project, view, notify, version));
  if (focused && document.activeElement?.id !== focused) document.getElementById(focused)?.focus();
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
  try {
    await invoke("open_project", { path: dir });
    error = null;
  } catch (e) {
    error = () => t("error.open_folder", { reason: String(e) });
  }
  draw();
}

/** 켜져 있는 모든 프로젝트(on)나 마지막에 연 폴더를 보여준다. */
async function showAll(on: boolean): Promise<void> {
  if (!tauri) return;
  try {
    const shown = await invoke<boolean>("show_all", { on });
    error = null;
    // 돌아갈 폴더가 없으면 고르게 한다
    if (!shown) await pickFolder();
  } catch (e) {
    error = () => t("error.open_projects", { reason: String(e) });
  }
  draw();
}

/** 폴더 하나 보기와 켜져 있는 모든 프로젝트 보기를 오간다. */
function toggleAll(): Promise<void> {
  return showAll(project !== ALL_PROJECTS);
}

/** 선택한 노드의 대화를 연다. */
async function openSelected(): Promise<void> {
  const n = selectedNode(view);
  if (n) await openConversation(selectedSession(view)?.project ?? project, n);
}

/** 실행 상황만 보이는 작은 창과 보통 창을 오간다. */
async function togglePip(): Promise<void> {
  if (pipBusy) return;
  pipBusy = true;
  settingsOpen = false;
  try {
    if (pip) {
      if (tauri) await (await import("./pipWindow")).leavePip();
      pip = false;
    } else {
      if (isConversationOpen()) closeConversation();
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
  remember(NOTIFY_KEY, notify);
  draw();
}

/** 실행 중인 것만 / 전체. 고른 것을 기억한다. */
function toggleActive(): void {
  handleKey(view, "toggleActive");
  remember(ALL_KEY, !view.activeOnly);
  draw();
}

/** 보기 방식을 바꾼다. 고른 것을 기억한다. */
function showMode(mode: Mode): void {
  view.mode = mode;
  rememberMode(mode);
  draw();
}

/** 창을 볼 때까지 작업 표시줄 아이콘을 깜빡인다. 이미 보고 있으면 아무 일도 없다. */
async function requestAttention(): Promise<void> {
  if (!tauri) return;
  const { getCurrentWindow, UserAttentionType } = await import("@tauri-apps/api/window");
  await getCurrentWindow().requestUserAttention(UserAttentionType.Critical);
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
  " ": "fold",
};

/** 매번 그리지 않는 문구(index.html, 도움말)를 지금 언어로 채운다. */
function fillText(): void {
  document.documentElement.lang = lang();
  for (const e of document.querySelectorAll<HTMLElement>("[data-t]")) e.textContent = t(e.dataset.t as TextKey);
  for (const e of document.querySelectorAll<HTMLElement>("[data-t-title]")) e.title = t(e.dataset.tTitle as TextKey);
  for (const e of document.querySelectorAll<HTMLElement>("[data-t-label]")) e.ariaLabel = t(e.dataset.tLabel as TextKey);
  for (const e of document.querySelectorAll<HTMLInputElement>("[data-t-placeholder]")) e.placeholder = t(e.dataset.tPlaceholder as TextKey);
  helpBodyEl.innerHTML = helpHtml();
}

/** 설정 창을 닫으면 포커스를 돌려줄 요소의 id. 창을 열 때 정한다. */
let settingsBack = "";

function openSettings(back: string): void {
  settingsBack = back;
  settingsOpen = true;
  draw();
  settingsEl.focus();
  if (tauri && version === "") {
    void import("@tauri-apps/api/app")
      .then(async ({ getVersion }) => {
        version = await getVersion();
        draw();
      })
      // 버전을 읽지 못하면 비워 둔다
      .catch(() => {});
  }
}

/** 설정 창을 키로 닫고, 키보드로 열었으면 보던 자리로 돌아간다. */
function closeSettings(): void {
  settingsOpen = false;
  draw();
  if (settingsBack) document.getElementById(settingsBack)?.focus();
  else settingsEl.blur();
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
  const done = changeLang(code, async (cmd, args) => (tauri ? invoke(cmd, args) : code));
  fillText();
  draw();
  const reason = await done;
  error = reason === null ? null : () => reason;
  fillText();
  draw();
}

/** 언어 목록이 열려 있을 때의 키. 가려진 화면의 단축키는 막는다. */
function langKey(e: KeyboardEvent): void {
  if (hasModifier(e)) return;
  // 목록을 연 키를 길게 눌러도 바로 고르거나 닫지 않는다
  const moves = e.key === "ArrowUp" || e.key === "ArrowDown";
  if (!e.repeat || moves) {
    const code = langMenuKey(view, shortcut(e));
    if (code) void chooseLang(code);
    else draw();
    if (view.langMenu === null) document.getElementById(langBack)?.focus();
    else langEl.querySelector(".sel")?.scrollIntoView({ block: "nearest" });
  }
  // Tab은 목록을 닫고 다음 버튼으로 넘어간다
  if (e.key !== "Tab") e.preventDefault();
}

function openHelp(): void {
  settingsOpen = false;
  draw();
  helpEl.hidden = false;
  helpBodyEl.scrollTop = 0;
  helpBodyEl.focus();
}

/** 도움말을 닫고 보던 화면으로 돌아간다. */
function closeHelp(): void {
  helpEl.hidden = true;
  if (isConversationOpen()) focusConversation();
  else helpBodyEl.blur();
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
  // 맨 위에 떠 있는 화면이 키를 받는다
  if (pip) pipKey(e);
  else if (view.langMenu !== null) langKey(e);
  else if (!helpEl.hidden) helpKey(e);
  else if (shortcut(e) === "?" && !isSearchBox(e.target) && !hasModifier(e)) {
    openHelp();
    e.preventDefault();
  } else if (isConversationOpen()) conversationKey(e);
  else if (settingsOpen) settingsKey(e);
  else mainKey(e);
});

function pipKey(e: KeyboardEvent): void {
  if (hasModifier(e)) return;
  // 길게 눌러 반복되는 키로는 창을 거듭 바꾸지 않는다
  if (!e.repeat && (shortcut(e) === "t" || e.key === "Escape")) void togglePip();
  // 아래에 가려진 화면이 키를 받지 않게 한다
  e.preventDefault();
}

/** 스크롤 키는 브라우저에 맡기고, 가려진 화면의 단축키는 막는다. */
function helpKey(e: KeyboardEvent): void {
  if (hasModifier(e) || !["?", "Escape", "Enter", "q"].includes(shortcut(e))) return;
  if (!e.repeat) closeHelp();
  e.preventDefault();
}

/** 설정 창의 키. 여기 적힌 단축키는 그대로 듣고, 뒤의 트리를 움직이는 키는 막는다. */
function settingsKey(e: KeyboardEvent): void {
  if (hasModifier(e)) return;
  const pressed = shortcut(e);
  if (["Escape", "s", "q"].includes(pressed)) {
    if (!e.repeat) closeSettings();
    e.preventDefault();
  } else if ("vapngtcuo".includes(pressed)) {
    mainKey(e);
  } else if (e.repeat && e.key !== "Tab") {
    // 언어를 고르느라 누르고 있던 Enter가 단추를 거듭 누르지 않게 한다
    e.preventDefault();
  }
  // Tab, Enter, Space는 단추를 옮기고 누르도록 브라우저에 맡긴다
}

/** 위에 덮은 화면이 없을 때의 키. */
function mainKey(e: KeyboardEvent): void {
  if (hasModifier(e)) return;
  const pressed = shortcut(e);
  if ((e.key === "Enter" || e.key === " ") && document.activeElement?.id === "btn-settings") {
    // ⚙ 버튼은 키보드로도 눌러야 하므로 대화 열기와 접기 대신 브라우저에 맡긴다
    if (e.repeat) e.preventDefault();
    return;
  }
  if (e.key === "Enter") {
    // 언어를 고르느라 누르고 있던 Enter가 대화까지 열지 않게 한다
    if (!e.repeat) void openSelected();
    e.preventDefault();
    return;
  }
  // Space는 나무 보기에서만 쓴다. 다른 보기에서는 포커스된 버튼을 누르는 기본 동작을 남긴다
  const key = e.key === " " && view.mode !== "topdown" ? undefined : KEYS[pressed];
  if (key) {
    handleKey(view, key);
    draw();
  } else if (pressed === "s") {
    if (!e.repeat) openSettings(document.activeElement?.id ?? "");
  } else if (pressed === "v") {
    handleKey(view, "cycleView");
    showMode(view.mode);
  } else if (pressed === "a") {
    toggleActive();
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
  } else if (pressed === "c") {
    if (!e.repeat) void checkUpdate(true);
  } else if (pressed === "u") {
    if (!e.repeat && canInstall(updateState())) void installUpdate();
  } else if (pressed === "q") {
    // 대화 보기를 닫으려고 길게 누른 q가 이어져 앱이 닫히면 안 된다
    if (!tauri || e.repeat) return;
    void closeWindow();
  } else {
    return;
  }
  e.preventDefault();
}

function nodeId(e: Event): string | null {
  return (e.target as Element).closest<HTMLElement>("[data-id]")?.dataset.id ?? null;
}

treeEl.addEventListener("click", (e) => {
  if ((e.target as Element).closest("#btn-pick")) {
    void pickFolder();
    return;
  }
  if ((e.target as Element).closest("#btn-pick-all")) {
    void toggleAll();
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
  if (target.closest("#btn-conv")) void openSelected();
  const pr = target.closest<HTMLElement>("[data-pr]")?.dataset.pr;
  if (pr) void openPr(pr);
  const copy = target.closest<HTMLElement>("[data-copy]")?.dataset.copy;
  if (copy) void copyPr(copy);
  if (target.closest("#btn-prs")) {
    togglePrs(view);
    draw();
  }
});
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
  if (id === "btn-folder") void pickFolder();
  // 마우스로 열었으면(detail이 0이 아님) 닫은 뒤 Enter가 다시 대화를 열도록 포커스를 돌려주지 않는다
  else if (id === "btn-settings") openSettings(e.detail === 0 ? id : "");
});

settingsEl.addEventListener("click", (e) => {
  const id = (e.target as Element).closest("button")?.id;
  const mode = MODES.find((m) => id === `mode-${m}`);
  if (mode) {
    showMode(mode);
  } else if (id === "show-active" || id === "show-all") {
    if (view.activeOnly !== (id === "show-active")) toggleActive();
  } else if (id === "scope-folder") {
    if (project === ALL_PROJECTS || project === "") void showAll(false);
  } else if (id === "scope-all") {
    if (project !== ALL_PROJECTS) void showAll(true);
  } else if (id === "btn-notify") {
    toggleNotify();
  } else if (id === "btn-lang") {
    showLangMenu(e.detail === 0 ? id : "");
  } else if (id === "btn-pip") {
    void togglePip();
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
  const inside = (selector: string) => (e.target as Element).closest(selector) !== null;
  const inLang = inside("#lang-menu");
  const closeLang = view.langMenu !== null && !inLang;
  const close = settingsOpen && !inLang && !inside("#settings");
  if (!closeLang && !close) return;
  // 연 단추를 다시 누른 것은 닫기만 한다
  const again = (closeLang && inside("#btn-lang")) || (close && inside("#btn-settings"));
  if (closeLang) view.langMenu = null;
  if (close) settingsOpen = false;
  draw();
  if (again) e.stopPropagation();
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
    return await invoke<string>("get_language");
  } catch {
    return "en";
  }
}

/** 앱을 켤 때 준 인자(--all, --notify)를 따른다. 이번 실행만 켜고 저장하지 않는다. */
async function applyStartOptions(): Promise<void> {
  const o = await invoke<StartOptions>("start_options");
  if (o.all) view.activeOnly = false;
  notify ||= o.notify;
  const reason = o.error;
  if (reason !== null) error = () => reason;
}

/** 1초마다 하는 일. */
function tick(): void {
  draw();
  void pollConversation();
  checkWhenDue(Date.now());
}

async function start(): Promise<void> {
  onUpdateChange(draw);
  if (tauri) {
    const code = await appLanguage();
    setLang(isLang(code) ? code : "en");
    await applyStartOptions();
  }
  fillText();
  ready = true;
  setInterval(tick, 1000);
  if (tauri) {
    // 이벤트 등록을 먼저 해야 get_state와의 사이에 온 갱신을 놓치지 않는다.
    const { listen } = await import("@tauri-apps/api/event");
    const getState = () => invoke<Message>("get_state");
    const receive = receiver(getState, (step) => {
      if (step.kind === "full") {
        loading = step.loading;
        update({ project: step.project, snapshot: step.snapshot, added: [] });
      } else {
        update({ project: step.project, snapshot: applyEvents(view.snapshot, step.events), added: step.added });
      }
    });
    await listen<Message>("tree", (e) => receive(e.payload));
    receive(await getState());
    draw();
    void checkUpdate();
  } else {
    const snap = sampleSnapshot();
    view = showProject(view, snap);
    project = SAMPLE_PROJECT;
    draw();
    let seq = 0;
    setInterval(() => update(fakeTick(view.snapshot, ++seq)), 3000);
  }
}
void start();
