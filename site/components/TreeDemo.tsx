"use client";

import { useEffect, useState } from "react";
import { DEMO_STEPS, demoRows } from "../lib/demo";

const STEP_MS = 1400;
/** 움직임 줄이기 설정일 때 보여줄 단계 (모든 가지가 보이는 순간) */
const STILL_STEP = 5;

/** 실제 TUI처럼 생긴 트리. 서브에이전트가 생기고 끝나는 모습을 반복한다. */
export function TreeDemo() {
  const [step, setStep] = useState(STILL_STEP);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    setStep(0);
    const t = setInterval(() => setStep((s) => (s + 1) % DEMO_STEPS), STEP_MS);
    return () => clearInterval(t);
  }, []);

  return (
    <figure className="demo" aria-label="Agentree 터미널 화면 데모">
      <div className="demo-bar">
        <span>Agentree · ~/work/my-app</span>
        <span className="demo-tag">데모</span>
      </div>
      <div className="demo-body" role="presentation">
        {demoRows(step).map((r) => (
          <div key={r.id} className={`demo-row${r.fresh ? " fresh" : ""}`}>
            <span className="demo-tree">{r.prefix}</span>
            <span className={`demo-status ${r.status}`}>{r.status === "running" ? "●" : "✓"}</span>{" "}
            <span className={`model ${r.model}`}>[{r.model}]</span> <span className="demo-label">{r.label}</span>
            <span className="demo-time">{r.elapsed}</span>
          </div>
        ))}
      </div>
      <div className="demo-help">↑↓ 이동  ←→ 접기/펼치기  Enter 대화  a 전체/활성  v 보기  q 종료</div>
    </figure>
  );
}
