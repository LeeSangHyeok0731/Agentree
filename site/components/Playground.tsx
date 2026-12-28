"use client";

import { useTranslations } from "next-intl";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import {
  START,
  elapsedOf,
  keyOf,
  nodeOf,
  press,
  rows,
  select,
  summary,
  timeline,
  toggle,
  type PKey,
  type PNode,
  type PState,
  type TRow,
  type Talk as Line,
} from "../lib/playground";
import { labelOf } from "../lib/sample";
import type ko from "../messages/ko.json";
import { Help } from "./Help";
import { rich } from "./rich";

const MARK = { running: "●", done: "✓", ended: "○" } as const;

/** 키 표. 키가 null이면 데모에서는 동작하지 않는 키(설명만). */
const KEY_ROWS: { keys: [string, PKey | null][]; desc: keyof typeof ko.play.keys }[] = [
  { keys: [["↑", "up"], ["↓", "down"]], desc: "move" },
  { keys: [["←", "left"], ["→", "right"]], desc: "fold" },
  { keys: [["a", "all"]], desc: "all" },
  { keys: [["v", "view"]], desc: "view" },
  { keys: [["Enter", "enter"], ["Esc", "esc"]], desc: "talk" },
  { keys: [["q", "reset"]], desc: "quit" },
  { keys: [["g", null]], desc: "language" },
  { keys: [["o", null], ["t", null]], desc: "desktop" },
  { keys: [["c", null], ["u", null]], desc: "update" },
];

function Summary({ s }: { s: PState }) {
  const t = useTranslations();
  const m = summary(s);
  const max = Math.max(1, ...m.models.map((x) => x.count));
  return (
    <div className="pg-sum">
      <div>
        {t(`sample.${m.session}`)} · {t.rich("term.stats", { ...rich, agents: m.agents, peak: m.peak, depth: m.depth })}
      </div>
      {m.models.map((x) => (
        <div key={x.model} className="sum-model">
          <span className={`model ${x.model}`}>{x.model}</span>
          <span className={`sum-bar ${x.model}`} style={{ width: `${(x.count / max) * 10}ch` }} />
          <span>{x.count}</span>
        </div>
      ))}
      <div>{t("play.counts", { running: m.running, done: m.done })}</div>
    </div>
  );
}

function List({
  s,
  onPick,
  onToggle,
}: {
  s: PState;
  onPick: (id: string) => void;
  onToggle: (id: string) => void;
}) {
  const t = useTranslations("sample");
  const tl = s.view === "timeline";
  const list: TRow[] = tl ? timeline(s) : rows(s).map((r) => ({ ...r, bar: null }));
  return (
    <>
      {list.map((r) => (
        <div
          key={r.node.id}
          className={`pg-row${tl ? " tl" : ""}${r.node.id === s.cursor ? " sel" : ""}`}
          onClick={() => onPick(r.node.id)}
          onDoubleClick={() => onToggle(r.node.id)}
        >
          <span className="demo-tree">{r.prefix}</span>
          <span className={`demo-status ${r.node.status}`}>{MARK[r.node.status]}</span>
          <span className={`model ${r.node.model}`}>[{r.node.model}]</span>
          <span className="demo-label">
            {labelOf(r.node, t)}
            {r.collapsed ? ` (+${r.hidden})` : ""}
          </span>
          {tl ? (
            r.bar && (
              <span className="tl-track">
                <span
                  className={`tl-bar ${r.node.model}${r.node.status === "running" ? " running" : ""}`}
                  style={{ left: `${r.bar.from * 100}%`, width: `${(r.bar.to - r.bar.from) * 100}%` }}
                />
              </span>
            )
          ) : (
            <span className="demo-time">{r.elapsed}</span>
          )}
        </div>
      ))}
    </>
  );
}

function Detail({ n }: { n: PNode }) {
  const t = useTranslations();
  return (
    <div className="pg-detail">
      <div>
        <span className={`model ${n.model}`}>[{n.model}]</span>
        {labelOf(n, (task) => t(`sample.${task}`))}
      </div>
      <div className="dim">
        {t(`term.${n.status}`)} · {elapsedOf(n)}
      </div>
      <div>
        <span className="dim">{t("term.tools")} </span>
        {n.tools.map(([tool, c]) => `${tool} ${c}`).join(" · ")}
      </div>
      {n.mcp.length > 0 && (
        <div>
          <span className="dim">MCP </span>
          {n.mcp.map(([server, tool, c]) => `${server}: ${tool} ${c}`).join(" · ")}
        </div>
      )}
      {n.skills.length > 0 && (
        <div>
          <span className="dim">{t("term.skills")} </span>
          {n.skills.join(", ")}
        </div>
      )}
      {n.hooks.length > 0 && (
        <div>
          <span className="dim">{t("term.hooks")} </span>
          {n.hooks
            .map(([event, count, failed]) => t(failed ? "play.hookFailed" : "play.hook", { event, n: count, failed }))
            .join(" · ")}
        </div>
      )}
    </div>
  );
}

function Talk({ n }: { n: PNode }) {
  const t = useTranslations();
  const label = (node: PNode) => labelOf(node, (task) => t(`sample.${task}`));
  const who = { user: t("term.user"), claude: "Claude", tool: t("term.tools") };
  const line = (l: Line) => {
    if ("say" in l) return t(`talk.${l.say}`);
    return "spawn" in l ? `Task  ${label(nodeOf(l.spawn))}` : l.text;
  };
  return (
    <div className="pg-talk">
      <div className="pg-talk-head">
        <span className={`model ${n.model}`}>[{n.model}]</span>
        {label(n)} · {t("play.talk")}
      </div>
      {n.talk.map((l, i) => (
        <div key={i} className={`pg-msg ${l.who}`}>
          <span className="pg-who">{who[l.who]}</span>
          <span>{line(l)}</span>
        </div>
      ))}
    </div>
  );
}

/** 키보드와 마우스로 직접 움직여 보는 TUI 데모. 화면에 포커스가 있을 때만 키를 받는다. */
export function Playground() {
  const t = useTranslations();
  const [s, setS] = useState<PState>(START);
  const [lit, setLit] = useState<PKey | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const screen = useRef<HTMLDivElement>(null);

  useEffect(() => () => clearTimeout(timer.current), []);

  const act = (k: PKey) => {
    setS((cur) => press(cur, k));
    setLit(k);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setLit(null), 600);
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const k = keyOf(e.key, e.code);
    if (!k) return;
    e.preventDefault();
    act(k);
  };

  const list = rows(s);
  const cur = (list.find((r) => r.node.id === s.cursor) ?? list[0]).node;

  return (
    <div className="pg">
      <div
        ref={screen}
        className="pg-screen"
        tabIndex={0}
        onKeyDown={onKey}
        aria-label={t("play.label")}
      >
        <div className="pg-bar">
          <span>Agentree · ~/work/my-app</span>
          <span className="dim">
            {t(s.showAll ? "term.all" : "term.running")} · {t(`term.${s.view}`)}
          </span>
        </div>
        <div className="pg-body">
          {s.talk ? (
            <Talk n={cur} />
          ) : (
            <>
              {s.view === "summary" && <Summary s={s} />}
              <List s={s} onPick={(id) => setS((c) => select(c, id))} onToggle={(id) => setS((c) => toggle(c, id))} />
            </>
          )}
        </div>
        {!s.talk && <Detail n={cur} />}
        <div className="pg-help">
          <Help text={t(s.talk ? "play.helpTalk" : "play.help")} />
          <span className="pg-hint" aria-hidden="true">
            {t("play.hint")}
          </span>
        </div>
      </div>

      <table className="keys pg-keys">
        <tbody>
          {KEY_ROWS.map((row) => {
            const on = row.keys.some(([, k]) => k !== null && k === lit);
            const off = row.keys.every(([, k]) => k === null);
            return (
              <tr key={row.desc} className={on ? "lit" : off ? "off" : undefined}>
                <td>
                  {row.keys.map(([label, k]) =>
                    k ? (
                      <button
                        key={label}
                        type="button"
                        className="kbd"
                        onClick={() => {
                          act(k);
                          screen.current?.focus({ preventScroll: true });
                        }}
                      >
                        {label}
                      </button>
                    ) : (
                      <kbd key={label}>{label}</kbd>
                    ),
                  )}
                </td>
                <td>{t(`play.keys.${row.desc}`)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
