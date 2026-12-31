// 노드의 대화를 창 안에서 읽는 패널: 열기, 새 내용 따라가기, 검색.
import { invoke, tauri } from "./backend";
import { debounce } from "./debounce";
import { el, hasModifier } from "./dom";
import { nodeTitle } from "./format";
import { t } from "./i18n";
import { conversationHtml } from "./render";
import { sampleConversation } from "./sample";
import type { ConversationChange, Entry, Node } from "./types";
import { shortcut } from "./view";

const convEl = el("conv");
const convTitleEl = el("conv-title");
const convBodyEl = el("conv-body");
const convSearchEl = el("conv-search") as HTMLInputElement;
const convCountEl = el("conv-count");
/** 마지막으로 연 대화 요청 번호. 늦게 도착한 이전 결과는 버린다. */
let convSeq = 0;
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

export function isConversationOpen(): boolean {
  return !convEl.hidden;
}

export function focusConversation(): void {
  convBodyEl.focus();
}

/** 글자를 단축키가 아니라 검색어로 받는 자리인지. */
export function isSearchBox(target: EventTarget | null): boolean {
  return target === convSearchEl;
}

/** 노드의 대화를 창 안 패널로 연다. */
export async function openConversation(project: string, n: Node): Promise<void> {
  const seq = ++convSeq;
  const opened: NonNullable<typeof conv> = { project, id: n.id, entries: null };
  conv = opened;
  convTitleEl.textContent = t("conv.title", { title: nodeTitle(n) });
  convSearch.cancel();
  convSearchEl.value = "";
  convHit = 0;
  drawConversation();
  convEl.hidden = false;
  convBodyEl.focus();
  if (tauri) {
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
export async function pollConversation(): Promise<void> {
  const c = conv;
  if (!tauri || convPolling || !c || !Array.isArray(c.entries)) return;
  const seq = convSeq;
  convPolling = true;
  try {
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

export function closeConversation(): void {
  convSeq++;
  convSearch.cancel();
  conv = null;
  convEl.hidden = true;
  convBodyEl.innerHTML = "";
  if (tauri) void invoke("close_conversation");
}

/** 다음(1)이나 이전(-1) 일치로 간다. */
function moveHit(step: 1 | -1): void {
  convHit += step;
  showHit(true);
}

/** 대화 보기의 키. 스크롤은 브라우저에 맡긴다. */
export function conversationKey(e: KeyboardEvent): void {
  // 한글을 조합하는 중의 Enter와 Esc는 입력기가 쓴다
  if (e.isComposing) return;
  const typing = e.target === convSearchEl;
  const pressed = shortcut(e);
  const find = pressed === "f" && (e.ctrlKey || e.metaKey) && !e.altKey;
  if (!find && hasModifier(e)) return;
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

el("btn-conv-close").addEventListener("click", closeConversation);
convSearchEl.addEventListener("input", () => convSearch.call());
