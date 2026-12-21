"use client";

import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import {
  START,
  elapsedOf,
  keyOf,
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
} from "../lib/playground";

const MARK = { running: "●", done: "✓", ended: "○" } as const;
const STATUS = { running: "실행 중", done: "완료", ended: "종료" } as const;
const VIEW = { tree: "트리", timeline: "타임라인", summary: "요약" } as const;
const WHO = { user: "지시", claude: "Claude", tool: "도구" } as const;

/** 키 표. 키가 null이면 데모에서는 동작하지 않는 키(설명만). */
const KEY_ROWS: { keys: [string, PKey | null][]; desc: string }[] = [
  { keys: [["↑", "up"], ["↓", "down"]], desc: "이동 (j k)" },
  { keys: [["←", "left"], ["→", "right"]], desc: "접기 / 펼치기 (h l)" },
  { keys: [["a", "all"]], desc: "실행 중인 것만 / 전체" },
  { keys: [["v", "view"]], desc: "트리 → 타임라인 → 요약" },
  { keys: [["Enter", "enter"], ["Esc", "esc"]], desc: "대화 보기 / 닫기" },
  { keys: [["q", "reset"]], desc: "종료 (데모에서는 처음으로)" },
  { keys: [["o", null], ["t", null]], desc: "폴더 고르기 / 항상 위 (데스크톱)" },
  { keys: [["c", null], ["u", null]], desc: "업데이트 확인 / 설치 (TUI)" },
];

function Summary({ s }: { s: PState }) {
  const m = summary(s);
  const max = Math.max(1, ...m.models.map((x) => x.count));
  return (
    <div className="pg-sum">
      <div>
        {m.session} · 서브에이전트 <b>{m.agents}</b> · 동시 최대 <b>{m.peak}</b> · 깊이 <b>{m.depth}</b>
      </div>
      {m.models.map((x) => (
        <div key={x.model} className="sum-model">
          <span className={`model ${x.model}`}>{x.model}</span>
          <span className={`sum-bar ${x.model}`} style={{ width: `${(x.count / max) * 10}ch` }} />
          <span>{x.count}</span>
        </div>
      ))}
      <div>
        실행 중 {m.running} · 끝남 {m.done}
      </div>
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
            {r.node.label}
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
  return (
    <div className="pg-detail">
      <div>
        <span className={`model ${n.model}`}>[{n.model}]</span>
        {n.label}
      </div>
      <div className="dim">
        {STATUS[n.status]} · {elapsedOf(n)}
      </div>
      <div>
        <span className="dim">도구 </span>
        {n.tools.map(([t, c]) => `${t} ${c}`).join(" · ")}
      </div>
      {n.mcp.length > 0 && (
        <div>
          <span className="dim">MCP </span>
          {n.mcp.map(([server, tool, c]) => `${server}: ${tool} ${c}`).join(" · ")}
        </div>
      )}
      {n.skills.length > 0 && (
        <div>
          <span className="dim">스킬 </span>
          {n.skills.join(", ")}
        </div>
      )}
      {n.hooks.length > 0 && (
        <div>
          <span className="dim">훅 </span>
          {n.hooks.map(([e, r, f]) => `${e} ${r}회${f ? ` (실패 ${f})` : ""}`).join(" · ")}
        </div>
      )}
    </div>
  );
}

function Talk({ n }: { n: PNode }) {
  return (
    <div className="pg-talk">
      <div className="pg-talk-head">
        <span className={`model ${n.model}`}>[{n.model}]</span>
        {n.label} · 대화
      </div>
      {n.talk.map((t, i) => (
        <div key={i} className={`pg-msg ${t.who}`}>
          <span className="pg-who">{WHO[t.who]}</span>
          <span>{t.text}</span>
        </div>
      ))}
    </div>
  );
}

/** 키보드와 마우스로 직접 움직여 보는 TUI 데모. 화면에 포커스가 있을 때만 키를 받는다. */
export function Playground() {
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
        aria-label="Agentree 조작 데모. 화살표, a, v, Enter, Esc, q 키를 쓸 수 있습니다."
      >
        <div className="pg-bar">
          <span>Agentree · ~/work/my-app</span>
          <span className="dim">
            {s.showAll ? "전체" : "실행 중"} · {VIEW[s.view]}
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
          {s.talk ? "Esc 닫기  q 처음으로" : "↑↓ 이동  ←→ 접기/펼치기  a 전체/활성  v 보기  Enter 대화  q 처음으로"}
        </div>
        <span className="pg-hint" aria-hidden="true">
          클릭한 뒤 키를 눌러 보세요
        </span>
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
                <td>{row.desc}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
