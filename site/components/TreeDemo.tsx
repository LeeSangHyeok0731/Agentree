"use client";

import { useTranslations } from "next-intl";
import { useEffect, useState, type KeyboardEvent } from "react";
import { DEMO_STEPS, demoRows, demoSummary, timelineRows } from "../lib/demo";
import { labelOf } from "../lib/sample";
import { Help } from "./Help";
import { rich } from "./rich";

const STEP_MS = 1400;
/** 움직임 줄이기 설정일 때 보여줄 단계 (모든 가지가 보이는 순간) */
const STILL_STEP = 5;

const VIEWS = ["tree", "timeline", "summary"] as const;
type View = (typeof VIEWS)[number];

function Tree({ step }: { step: number }) {
  const t = useTranslations("sample");
  return (
    <>
      {demoRows(step).map((r) => (
        <div key={r.id} className={`demo-row${r.fresh ? " fresh" : ""}`}>
          <span className="demo-tree">{r.prefix}</span>
          <span className={`demo-status ${r.status}`}>{r.status === "running" ? "●" : "✓"}</span>
          <span className={`model ${r.model}`}>[{r.model}]</span>
          <span className="demo-label">{labelOf(r, t)}</span>
          <span className="demo-time">{r.elapsed}</span>
        </div>
      ))}
    </>
  );
}

function Timeline({ step }: { step: number }) {
  const t = useTranslations("demo");
  const rows = timelineRows(step);
  if (rows.length === 0) return <p className="demo-empty">{t("empty")}</p>;
  return (
    <>
      {rows.map((r) => (
        <div key={r.id} className="demo-row">
          <span className="tl-name">
            <span className="demo-tree">{r.prefix}</span>
            <span className={`model ${r.model}`}>[{r.model}]</span>
            {r.kind}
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
  const t = useTranslations("term");
  const s = demoSummary(step);
  const max = Math.max(1, ...s.models.map((m) => m.count));
  return (
    <div className="demo-summary">
      <div>{t.rich("stats", { ...rich, agents: s.agents, peak: s.peak, depth: s.depth })}</div>
      {s.models.map((m) => (
        <div key={m.model} className="sum-model">
          <span className={`model ${m.model}`}>{m.model}</span>
          <span className={`sum-bar ${m.model}`} style={{ width: `${(m.count / max) * 10}ch` }} />
          <span>{m.count}</span>
        </div>
      ))}
      <div>
        <span className="demo-status running">●</span>
        {t("running")} {s.running} · <span className="demo-status done">✓</span>
        {t("done")} {s.done}
      </div>
    </div>
  );
}

/** 실제 TUI처럼 생긴 화면. 서브에이전트가 생기고 끝나는 모습을 반복하고, 탭이나 v 키로 보기를 바꾼다. */
export function TreeDemo() {
  const t = useTranslations();
  // 서버와 첫 클라이언트 렌더가 같도록 0으로 시작하고, 움직임 줄이기 설정이면 effect에서 전체 트리로 바꾼다.
  const [step, setStep] = useState(0);
  const [view, setView] = useState<View>("tree");

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setStep(STILL_STEP);
      return;
    }
    const timer = setInterval(() => setStep((s) => (s + 1) % DEMO_STEPS), STEP_MS);
    return () => clearInterval(timer);
  }, []);

  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key !== "v" && e.key !== "V" && e.code !== "KeyV") return;
    e.preventDefault();
    setView((v) => VIEWS[(VIEWS.indexOf(v) + 1) % VIEWS.length]);
  };

  return (
    <figure className="demo" tabIndex={0} onKeyDown={onKey} aria-label={t("demo.label")}>
      <div className="demo-bar">
        <span>Agentree · ~/work/my-app</span>
        <div className="demo-tabs" role="tablist" aria-label={t("demo.views")}>
          {VIEWS.map((k) => (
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
              {t(`term.${k}`)}
            </button>
          ))}
        </div>
      </div>
      <div className="demo-body" role="tabpanel" id="demo-panel" aria-labelledby={`demo-tab-${view}`}>
        {view === "tree" && <Tree step={step} />}
        {view === "timeline" && <Timeline step={step} />}
        {view === "summary" && <Summary step={step} />}
      </div>
      <div className="demo-help">
        <Help text={t("demo.help")} />
      </div>
    </figure>
  );
}
