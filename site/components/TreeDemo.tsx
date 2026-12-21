"use client";

import { useEffect, useState, type KeyboardEvent } from "react";
import { DEMO_STEPS, demoRows, demoSummary, timelineRows } from "../lib/demo";

const STEP_MS = 1400;
/** 움직임 줄이기 설정일 때 보여줄 단계 (모든 가지가 보이는 순간) */
const STILL_STEP = 5;

type View = "tree" | "timeline" | "summary";
const VIEWS: [View, string][] = [
  ["tree", "트리"],
  ["timeline", "타임라인"],
  ["summary", "요약"],
];

function Tree({ step }: { step: number }) {
  return (
    <>
      {demoRows(step).map((r) => (
        <div key={r.id} className={`demo-row${r.fresh ? " fresh" : ""}`}>
          <span className="demo-tree">{r.prefix}</span>
          <span className={`demo-status ${r.status}`}>{r.status === "running" ? "●" : "✓"}</span>
          <span className={`model ${r.model}`}>[{r.model}]</span>
          <span className="demo-label">{r.label}</span>
          <span className="demo-time">{r.elapsed}</span>
        </div>
      ))}
    </>
  );
}

function Timeline({ step }: { step: number }) {
  const rows = timelineRows(step);
  if (rows.length === 0) return <p className="demo-empty">아직 서브에이전트가 없습니다</p>;
  return (
    <>
      {rows.map((r) => (
        <div key={r.id} className="demo-row">
          <span className="tl-name">
            <span className="demo-tree">{r.prefix}</span>
            <span className={`model ${r.model}`}>[{r.model}]</span>
            {r.label.split(" — ")[0]}
          </span>
          <span className="tl-track">
            <span
              className={`tl-bar ${r.model}${r.status === "running" ? " running" : ""}`}
              style={{ left: `${r.from * 100}%`, width: `${(r.to - r.from) * 100}%` }}
            />
          </span>
        </div>
      ))}
    </>
  );
}

function Summary({ step }: { step: number }) {
  const s = demoSummary(step);
  const max = Math.max(1, ...s.models.map((m) => m.count));
  return (
    <div className="demo-summary">
      <div>
        서브에이전트 <b>{s.agents}</b> · 동시 최대 <b>{s.peak}</b> · 깊이 <b>{s.depth}</b>
      </div>
      {s.models.map((m) => (
        <div key={m.model} className="sum-model">
          <span className={`model ${m.model}`}>{m.model}</span>
          <span className={`sum-bar ${m.model}`} style={{ width: `${(m.count / max) * 10}ch` }} />
          <span>{m.count}</span>
        </div>
      ))}
      <div>
        <span className="demo-status running">●</span>실행 중 {s.running} · <span className="demo-status done">✓</span>완료{" "}
        {s.done}
      </div>
    </div>
  );
}

/** 실제 TUI처럼 생긴 화면. 서브에이전트가 생기고 끝나는 모습을 반복하고, 탭이나 v 키로 보기를 바꾼다. */
export function TreeDemo() {
  // 서버와 첫 클라이언트 렌더가 같도록 0으로 시작하고, 움직임 줄이기 설정이면 effect에서 전체 트리로 바꾼다.
  const [step, setStep] = useState(0);
  const [view, setView] = useState<View>("tree");

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setStep(STILL_STEP);
      return;
    }
    const t = setInterval(() => setStep((s) => (s + 1) % DEMO_STEPS), STEP_MS);
    return () => clearInterval(t);
  }, []);

  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key !== "v" && e.key !== "V" && e.code !== "KeyV") return;
    e.preventDefault();
    setView((v) => VIEWS[(VIEWS.findIndex(([k]) => k === v) + 1) % VIEWS.length][0]);
  };

  return (
    <figure className="demo" tabIndex={0} onKeyDown={onKey} aria-label="Agentree 화면 데모. 탭이나 v 키로 보기를 바꿉니다.">
      <div className="demo-bar">
        <span>Agentree · ~/work/my-app</span>
        <div className="demo-tabs" role="tablist" aria-label="보기">
          {VIEWS.map(([k, name]) => (
            <button
              key={k}
              id={`demo-tab-${k}`}
              type="button"
              role="tab"
              aria-controls="demo-panel"
              tabIndex={view === k ? 0 : -1}
              aria-selected={view === k}
              className={view === k ? "on" : ""}
              onClick={() => setView(k)}
            >
              {name}
            </button>
          ))}
        </div>
      </div>
      <div className="demo-body" role="tabpanel" id="demo-panel" aria-labelledby={`demo-tab-${view}`}>
        {view === "tree" && <Tree step={step} />}
        {view === "timeline" && <Timeline step={step} />}
        {view === "summary" && <Summary step={step} />}
      </div>
      <div className="demo-help">↑↓ 이동  ←→ 접기/펼치기  Enter 대화  a 전체/활성  v 보기  q 종료</div>
    </figure>
  );
}
