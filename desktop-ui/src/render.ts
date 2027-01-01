import { PR_ROWS, TOKEN_KEYS, activitySections, elapsedMs, formatCost, formatDuration, formatTokens, modelColor, nodeTitle, prLabel, projectName, shortModel, statusLabel, statusSymbol, tokenLine, versionedModel, type Section } from "./format";
import { LANGS, lang, t, type Key } from "./i18n";
import { ALL_PROJECTS, type Entry, type Node, type UpdateState } from "./types";
import { barFraction, interval, sessionStats, timeRange, totalTokens, type SessionStats, type Span } from "./stats";
import { BOX_H, BOX_W, layout, type Placed } from "./topdown";
import { MODES, isFlashing, modeLabel, rows, selectedNode, selectedSession, visibleForest, type Row, type View, shownPrs } from "./view";

export function esc(s: string): string {
  return s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

/** HTML에 넣을 번역 문구. 번역과 값을 함께 이스케이프한다. */
function tr(key: Key, args?: Record<string, string | number>): string {
  return esc(t(key, args));
}

export function shortOf(n: Node): string {
  return n.model ? shortModel(n.model) : "?";
}

/** 상태 기호 색 클래스 (TUI의 status_style과 같은 구분). */
export function statusClass(n: Node): string {
  if (n.orphan) return "st-unknown";
  if (n.waiting) return "st-waiting";
  return `st-${n.status.toLowerCase()}`;
}

/**
 * 걸린 시간. 시작 시각을 모르면 null.
 * 실행 중이면 시작 시각만 두고 글자는 fillTimes가 채운다. HTML이 매초 바뀌면 화면을 통째로 다시 만들게 된다.
 */
export function elapsedHtml(n: Node, now: number): string | null {
  const ms = elapsedMs(n, now);
  if (ms === null) return null;
  return n.status === "Running" ? `<span data-since="${Date.parse(n.started_at!)}"></span>` : formatDuration(ms);
}

/** 실행 중인 노드의 시간 글자를 지금에 맞춘다. */
export function fillTimes(root: ParentNode, now: number): void {
  for (const e of root.querySelectorAll<HTMLElement>("[data-since]")) {
    const text = formatDuration(now - Number(e.dataset.since));
    if (e.textContent !== text) e.textContent = text;
  }
}

/** 타임라인 행의 막대 칸. 세션 행에는 범위의 시작 시각과 길이를 쓴다. */
function trackHtml(r: Row, range: Span | null, now: number): string {
  if (!range) return `<span class="track"></span>`;
  if (r.prefix === "") {
    const d = new Date(range[0]);
    const start = [d.getHours(), d.getMinutes(), d.getSeconds()].map((x) => String(x).padStart(2, "0")).join(":");
    return `<span class="track axis">${start} · ${formatDuration(range[1] - range[0])}</span>`;
  }
  const iv = interval(r.v.node, now);
  const f = iv && barFraction(range, iv);
  const bar = f
    ? `<span class="bar ${statusClass(r.v.node)}" style="left:${(f.left * 100).toFixed(2)}%;width:${(f.width * 100).toFixed(2)}%"></span>`
    : "";
  return `<span class="track">${bar}</span>`;
}

/** 새 노드 강조. 다시 그려도 이어지도록 지난 시간만큼 앞당긴다. */
function flashHtml(v: View, id: string, now: number): string {
  if (!isFlashing(v, id, now)) return "";
  return `<span class="flash" style="animation-delay:${-Math.max(0, now - (v.flash.get(id) ?? now))}ms"></span>`;
}

function rowHtml(r: Row, v: View, now: number, range: Span | null = null): string {
  const n = r.v.node;
  const short = shortOf(n);
  const timeline = v.mode === "timeline";
  const cls = ["row", timeline ? "tl" : "", v.selected === n.id ? "sel" : ""].filter(Boolean).join(" ");
  const flash = flashHtml(v, n.id, now);
  // 접힘 표시는 제목보다 앞에 두어 긴 제목에 밀려 잘리지 않게 한다
  const more = r.v.collapsed ? ` <span class="more">▸${r.v.hidden}</span>` : "";
  // 세션은 제목, 서브에이전트는 "역할 — 설명" (--dump와 같은 모양)
  let title = "";
  if (n.kind === "Session") {
    const project = projectName(n);
    if (project) title = ` <span class="proj">${esc(project)}</span>${n.title ? " ·" : ""}`;
    if (n.title) title += ` ${esc(n.title)}`;
  } else if (timeline) {
    // 타임라인은 이름 칸이 좁아 설명(없으면 역할) 하나만
    const name = n.description ?? n.agent_type;
    if (name) title += ` ${esc(name)}`;
  } else {
    if (n.agent_type) title += ` ${esc(n.agent_type)}`;
    if (n.description) title += ` <span class="desc">— ${esc(n.description)}</span>`;
  }
  const elapsed = elapsedHtml(n, now);
  const time = elapsed === null ? "" : `<span class="time">${elapsed}</span>`;
  return (
    `<div class="${cls}" data-id="${esc(n.id)}">${flash}<span class="main">` +
    `<span class="prefix">${r.prefix}</span>` +
    `<span class="${statusClass(n)}">${esc(statusSymbol(n))}</span> ` +
    `<span style="color:${modelColor(short)}">[${esc(short)}]</span>${more}${title}` +
    `</span>${timeline ? trackHtml(r, range, now) : time}</div>`
  );
}

export function treeHtml(v: View, now: number, all = false): string {
  const list = rows(visibleForest(v));
  if (list.length === 0) {
    const msg =
      v.snapshot.sessions.length === 0
        ? all ? "empty.all" : "empty.folder"
        : "empty.active";
    return `<div class="empty">${tr(msg)}</div>`;
  }
  if (v.mode === "topdown") return topdownHtml(v, now);
  let range: Span | null = null;
  const body = list
    .map((r) => {
      if (r.prefix === "") range = v.mode === "timeline" ? timeRange(r.v.node, now) : null;
      return rowHtml(r, v, now, range);
    })
    .join("");
  const session = v.mode === "summary" ? selectedSession(v) : null;
  return (session ? summaryHtml(sessionStats(session, now)) : "") + body;
}

function boxHtml(b: Placed, v: View, now: number): string {
  const n = b.v.node;
  const short = shortOf(n);
  const project = projectName(n);
  const name = n.kind === "Session" ? (project ? `${project} · ` : "") + (n.title ?? t("node.session")) : (n.description ?? n.agent_type ?? t("node.subagent"));
  const more = b.v.collapsed ? ` <span class="more">▸${b.v.hidden}</span>` : "";
  return (
    `<div class="box${v.selected === n.id ? " sel" : ""}" data-id="${esc(n.id)}" title="${esc(nodeTitle(n))}" ` +
    `style="left:${b.x}px;top:${b.y}px;width:${BOX_W}px;height:${BOX_H}px">${flashHtml(v, n.id, now)}` +
    `<div class="who"><span class="${statusClass(n)}">${esc(statusSymbol(n))}</span> ` +
    `<span style="color:${modelColor(short)}">${esc(short)}</span>${more}</div>` +
    `<div class="name">${esc(name)}</div></div>`
  );
}

/** 나무 보기: 세션을 맨 위에 두고 상자와 선으로 아래로 펼친다. */
function topdownHtml(v: View, now: number): string {
  const l = layout(visibleForest(v));
  return (
    `<div class="topdown" style="width:${l.width}px;height:${l.height}px">` +
    `<svg width="${l.width}" height="${l.height}"><path d="${l.lines.join("")}"/></svg>` +
    `${l.boxes.map((b) => boxHtml(b, v, now)).join("")}</div>`
  );
}

/** 요약 블록: 에이전트 수·동시 최대·깊이, 모델별 막대, 상태별 수. */
export function summaryHtml(st: SessionStats): string {
  const most = Math.max(1, st.models[0]?.[1] ?? 1);
  const models = st.models.length
    ? st.models
        .map(
          ([name, count]) =>
            `<span style="color:${modelColor(name)}">${esc(name)} ` +
            `<span class="mbar" style="width:${Math.max(4, (count / most) * 60).toFixed(0)}px"></span></span> ${count}`,
        )
        .join("  ")
    : `<span class="dim">${tr("summary.no_subagents")}</span>`;
  const status = [`<span class="st-running">●</span> ${st.running}`];
  for (const [sym, count, cls] of [["✓", st.done, "st-done"], ["○", st.ended, "st-ended"], ["?", st.unknown, "st-unknown"]] as const) {
    if (count > 0) status.push(`<span class="${cls}">${sym}</span> ${count}`);
  }
  const tokens = tokenLine(st.tokens);
  return (
    `<div class="summary">` +
    `<div><span class="dim">${tr("summary.agents")}</span> ${st.agents} <span class="dim">· ${tr("summary.max_concurrent")}</span> ${st.maxConcurrent} <span class="dim">· ${tr("summary.depth")}</span> ${st.maxDepth}</div>` +
    `<div>${models}</div><div>${status.join("  ")}</div>` +
    (tokens ? `<div class="tokens"><span class="dim">${tr("tokens.title")}</span> ${esc(tokens)}</div>` : "") +
    `</div>`
  );
}

/** 표 한 줄: 이름은 왼쪽(길면 자름), 숫자는 오른쪽 끝. */
function tableRow(name: string, numbers: string[], cls = "", bad = ""): string {
  return (
    `<div class="tr ${cls}"><span class="name" title="${esc(name)}">${esc(name)}</span>` +
    (bad ? `<span class="bad">${esc(bad)}</span>` : "") +
    `${numbers.map((x) => `<span class="num">${esc(x)}</span>`).join("")}</div>`
  );
}

function sectionTable(s: Section): string {
  const rows = s.rows.map((r) => tableRow(r.name, [String(r.count)], "", r.bad)).join("");
  return `<div class="table">${tableRow(s.label, [String(s.total)], "head")}${rows}</div>`;
}

/** 토큰 표. 하위 서브에이전트까지 더한 합계는 자식이 있을 때만 옆 칸에 둔다. */
function tokenTable(n: Node): string {
  const all = totalTokens(n);
  if (tokenLine(all) === null) return "";
  const own = n.tokens;
  const withTotal = n.children.length > 0;
  const rows = TOKEN_KEYS.map(([label, k]) => {
    const mine = formatTokens(own?.[k] ?? 0);
    return tableRow(t(label), withTotal ? [mine, formatTokens(all[k])] : [mine]);
  }).join("");
  // 컨텍스트는 노드마다 따로인 값이라 합계 칸은 비운다
  const context = n.context == null ? "" : tableRow(t("tokens.context"), withTotal ? [formatTokens(n.context), ""] : [formatTokens(n.context)]);
  return `<div class="table">${tableRow(t("tokens.title"), withTotal ? [t("tokens.own"), t("tokens.total")] : [], "head")}${rows}${context}</div>`;
}

/**
 * titles: PR 주소 → GitHub에서 읽은 제목. 읽지 못했으면 null이고, 아직 답을 받지 못했으면 없다.
 * copied: 방금 링크를 복사한 PR의 주소.
 */
export function detailHtml(v: View, now: number, titles: ReadonlyMap<string, string | null> = new Map(), copied: string | null = null): string {
  const n = selectedNode(v);
  if (!n) return "";
  const row = (label: Key, value: string, cls = "") =>
    `<div class="fact"><span class="label">${tr(label)}</span><span class="value ${cls}" title="${esc(value)}">` +
    `<bdi>${esc(value)}</bdi></span></div>`;
  const dash = (s: string | null) => s ?? "-";
  const model = n.model ?? t("status.unknown");
  const rows: string[] = [];
  if (n.kind === "Session") {
    rows.push(row("detail.title", dash(n.title)));
    if (n.project) rows.push(row("detail.folder", n.project, "tail"));
    rows.push(row("detail.model", model));
    if (n.model_history.length > 1) {
      rows.push(row("detail.history", n.model_history.map(versionedModel).join(" → "), "tail"));
    }
  } else {
    rows.push(row("detail.description", dash(n.description)), row("detail.role", dash(n.agent_type)), row("detail.model", model));
  }
  rows.push(row("detail.status", statusLabel(n) + (n.orphan ? ` · ${t("status.orphan")}` : "")));
  rows.push(
    `<div class="fact"><span class="label">${tr("detail.time")}</span><span class="value">${elapsedHtml(n, now) ?? "-"}</span></div>`,
  );
  if (n.cost) rows.push(row("detail.cost", formatCost(n.cost)));
  const prs = n.prs ?? [];
  const foldable = prs.length > PR_ROWS;
  const open = v.prsOpen.has(n.id);
  if (foldable) {
    rows.push(
      `<div class="fact"><span class="label">PR</span><button id="btn-prs" class="value link" aria-expanded="${open}" ` +
        `title="${tr(open ? "tip.prs_open" : "tip.prs_closed")}">${tr("detail.prs", { n: prs.length })} ${open ? "▾" : "▸"}</button></div>`,
    );
  }
  for (const url of shownPrs(v)) {
    const title = titles.get(url);
    const failed = title === null;
    const label = failed ? prLabel(url, undefined) : prLabel(url, title ?? t("detail.pr_loading"));
    const tip = tr(url === copied ? "tip.copied" : "tip.copy_link");
    const copy = failed
      ? `<button class="copy" data-copy="${esc(url)}" title="${tip}" aria-label="${tip}">${url === copied ? "✅" : "📋"}</button>`
      : "";
    // 제목은 앞이, 주소는 번호가 있는 끝이 중요하다
    rows.push(
      `<div class="fact"><span class="label">${foldable ? "" : "PR"}</span><span class="pr-row">` +
        `<button class="link pr" data-pr="${esc(url)}" title="${esc(title ? `${title}\n${url}` : url)}">` +
        `<span class="value ${failed ? "tail" : ""}"><bdi>${esc(label)}</bdi></span><span class="go">↗</span></button>${copy}</span></div>`,
    );
  }
  return (
    `<div class="facts">${rows.join("")}</div>` +
    `<div class="tables">${tokenTable(n)}${activitySections(n.activity).map(sectionTable).join("")}</div>` +
    `<button id="btn-conv" class="conv">${tr("detail.conversation")}</button>`
  );
}

/** 연 폴더가 없을 때 트리 자리에 보이는 안내. 켠 직후 기록을 읽는 동안에는 고르라고 하지 않는다. */
export function pickHtml(loading: boolean): string {
  if (loading) return `<div class="empty">${tr("conv.loading")}</div>`;
  return (
    `<div class="empty">${tr("pick.hint")}` +
    `<br><br><button id="btn-pick">${tr("pick.button")}</button> ` +
    `<button id="btn-pick-all">${tr("header.all_projects")}</button></div>`
  );
}

export function headerHtml(project: string, settingsOpen = false): string {
  const all = project === ALL_PROJECTS;
  const short = project.split(/[\\/]/).filter(Boolean).slice(-2).join("/");
  const label = all ? t("header.all_short") : project === "" ? t("pick.button") : short;
  const tip = all ? t("tip.all") : project === "" ? t("tip.pick") : t("tip.folder", { path: project });
  return (
    `<button id="btn-folder" class="folder" title="${esc(tip)}">📁 ${esc(label)}</button>` +
    `<button id="btn-settings" class="${settingsOpen ? "on" : ""}" title="${tr("tip.settings")}" aria-label="${tr("tip.settings")}" aria-haspopup="dialog" aria-expanded="${settingsOpen}">⚙</button>`
  );
}

/** 설정 창의 내용. version은 앱의 버전이고, 아직 모르면 빈 문자열. */
export function settingsHtml(project: string, v: View, notify: boolean, version: string): string {
  const all = project === ALL_PROJECTS;
  const pick = (id: string, label: string, on: boolean) =>
    `<button id="${id}" class="${on ? "on" : ""}" aria-pressed="${on}">${esc(label)}</button>`;
  const row = (label: Key, key: string, control: string) =>
    `<div class="set"><span class="label">${tr(label)}</span><span class="picks" role="group" aria-label="${tr(label)}">${control}</span><kbd>${key}</kbd></div>`;
  const action = (id: string, label: Key, key: string, note = "") =>
    `<button id="${id}" class="set act"><span class="label">${tr(label)}</span><span class="note">${esc(note)}</span><kbd>${key}</kbd></button>`;
  return (
    row("settings.view", "v", MODES.map((m) => pick(`mode-${m}`, modeLabel(m), v.mode === m)).join("")) +
    row("list.title", "a", pick("show-active", t("filter.active"), v.activeOnly) + pick("show-all", t("filter.all"), !v.activeOnly)) +
    row("settings.scope", "p", pick("scope-folder", t("settings.folder"), !all && project !== "") + pick("scope-all", t("header.all_short"), all)) +
    row("settings.notify", "n", pick("btn-notify", t(notify ? "settings.on" : "settings.off"), notify)) +
    row(
      "lang.title",
      "g",
      `<button id="btn-lang" aria-haspopup="listbox" aria-expanded="${v.langMenu !== null}">${esc(LANGS.find((l) => l.code === lang())!.name)} ▾</button>`,
    ) +
    `<hr>` +
    action("btn-pip", "settings.pip", "t") +
    action("btn-check", "settings.check", "c", version && `v${version}`)
  );
}

/** 언어 목록. 닫혀 있으면 빈 문자열. 지금 언어를 못 읽어도 알아보도록 이름은 각 언어로 적는다. */
export function langMenuHtml(v: View): string {
  if (v.langMenu === null) return "";
  return LANGS.map(({ code, name }, i) => {
    const now = code === lang();
    return (
      `<div id="lang-${code}" class="${i === v.langMenu ? "sel" : ""}" role="option" aria-selected="${now}" data-lang="${code}" lang="${code}">` +
      `<span class="mark" aria-hidden="true">${now ? "✓" : ""}</span>${esc(name)}</div>`
    );
  }).join("");
}

export function statusHtml(v: View, error = ""): string {
  const w = v.snapshot.warnings;
  const right = error
    ? `<span class="error" title="${esc(error)}">${esc(error)}</span>`
    : `<span>${w > 0 ? tr("footer.warnings", { n: w }) : ""}</span>`;
  return `<button id="btn-help">${tr("help.hint")}</button>${right}`;
}

/** 도움말 화면에 보여줄 단축키. */
const HELP: [Key, [string, Key][]][] = [
  [
    "help.section_list",
    [
      ["↑ ↓ (k j)", "help.move"],
      ["← → (h l)", "help.fold"],
      ["Enter", "help.open"],
      ["a", "help.active"],
      ["v", "help.view"],
      ["o", "help.folder"],
      ["p", "help.projects"],
      ["r", "help.prs"],
      ["t", "help.pip"],
      ["n", "help.notify"],
      ["g", "help.language"],
      ["s", "help.settings"],
      ["c", "help.check_update"],
      ["u", "help.update"],
      ["q", "help.quit"],
    ],
  ],
  [
    "help.section_topdown",
    [
      ["↑ ↓ (k j)", "help.topdown_move"],
      ["← → (h l)", "help.topdown_beside"],
      ["Space", "help.topdown_fold"],
    ],
  ],
  [
    "help.section_conversation",
    [
      ["/", "help.find"],
      ["Ctrl+F", "help.find"],
      ["n / Enter", "help.next_match"],
      ["Shift+n", "help.prev_match"],
      ["q / Esc", "help.conversation_close"],
    ],
  ],
];

export function helpHtml(): string {
  return HELP.map(
    ([title, keys]) => `<h2>${tr(title)}</h2><dl>${keys.map(([k, d]) => `<dt>${esc(k)}</dt><dd>${tr(d)}</dd>`).join("")}</dl>`,
  ).join("");
}

/** 도구 결과는 이 줄 수까지만 보여준다 (TUI와 같음). */
export const RESULT_LINES = 8;

function hhmmss(iso: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}

/** 이스케이프하면서, 검색어와 같은 부분(대소문자 무시)을 <mark>로 감싼다. */
export function markHtml(text: string, query: string): string {
  if (query === "") return esc(text);
  const re = new RegExp(query.replace(/[.*+?^${}()|[\]\\/]/g, "\\$&"), "giu");
  let html = "";
  let at = 0;
  for (const m of text.matchAll(re)) {
    html += `${esc(text.slice(at, m.index))}<mark>${esc(m[0])}</mark>`;
    at = m.index + m[0].length;
  }
  return html + esc(text.slice(at));
}

/** 대화 보기 본문. entries가 문자열이면 읽지 못한 이유, null이면 읽는 중. */
export function conversationHtml(entries: Entry[] | string | null, query = ""): string {
  if (entries === null) return `<div class="empty">${tr("conv.loading")}</div>`;
  if (typeof entries === "string") return `<div class="empty error">${esc(entries)}</div>`;
  if (entries.length === 0) return `<div class="empty">${tr("conv.empty")}</div>`;
  const mark = (s: string) => markHtml(s, query);
  const cut = `<div class="cut">${tr("conv.cut")}</div>`;
  return entries
    .map((e) => {
      const err = e.error ? " err" : "";
      switch (e.kind) {
        case "user":
        case "assistant": {
          const who = e.kind === "user" ? `▶ ${tr("conv.user")}` : "◆ Claude";
          return (
            `<div class="turn ${e.kind}"><div class="who">${who}<span class="at">${hhmmss(e.at)}</span></div>` +
            `<div class="text">${mark(e.text)}</div>${e.truncated ? cut : ""}</div>`
          );
        }
        case "tool_call":
          return (
            `<div class="call"><span class="tool">⚙ ${mark(e.label)}</span> ` +
            `<span class="input">${mark(e.text.split("\n")[0] ?? "")}</span></div>`
          );
        case "tool_result": {
          const lines = (e.text || t("conv.no_result")).split("\n");
          const more = lines.length > RESULT_LINES || e.truncated;
          return `<div class="result${err}">${mark(lines.slice(0, RESULT_LINES).join("\n"))}${more ? cut : ""}</div>`;
        }
        case "hook":
          return `<div class="hook err">⚠ ${tr("conv.hook")} ${mark(e.label)} ${mark(e.text.split("\n")[0] ?? "")}</div>`;
        case "interrupt":
          return `<div class="hook err">⏹ ${mark(e.text)}</div>`;
        case "compact":
          return `<div class="compact">${mark(e.text)}</div>`;
        case "omitted":
          return `<div class="omitted">… ${esc(e.text)}</div>`;
      }
    })
    .join("");
}


/** 헤더 아래 업데이트 막대. 알릴 것이 없으면 빈 문자열. */
export function updateBarHtml(u: UpdateState): string {
  switch (u.kind) {
    case "none":
      return "";
    case "available":
      return `<span>${tr("update.available", { version: u.version })}</span><button id="btn-update">${tr("update.button")} (u)</button>`;
    case "downloading":
      return `<span>${u.percent === null ? tr("update.downloading") : tr("update.downloading_percent", { percent: Math.floor(u.percent) })}</span>`;
    case "installing":
      return `<span>${tr("update.installing_app")}</span>`;
    case "error":
      return `<span class="error" title="${esc(u.message)}">${tr("update.failed", { reason: u.message })}</span><button id="btn-update">${tr("update.retry")} (u)</button>`;
    case "checking":
      return `<span>${tr("update.checking")}</span>`;
    case "latest":
      return `<span>${tr("update.latest", { version: u.version })}</span>`;
    case "disabled":
      return `<span>${tr("update.disabled")}</span>`;
    case "check-error":
      return `<span class="error" title="${esc(u.message)}">${tr("update.check_failed", { reason: u.message })}</span><button id="btn-recheck">${tr("update.check_again")} (c)</button>`;
  }
}
