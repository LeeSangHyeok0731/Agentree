# 다운로드 사이트 개편 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 사이트 문구를 README체로 다시 쓰고, OS별 다운로드 카드·데모 보기 탭·쓰는 장면·자주 묻는 질문을 더한다.

**Architecture:** 기존 `site/`(Next.js 정적 내보내기) 위에서 바꾼다. 데이터 계산은 `lib/`의 순수 함수(테스트 있음), 화면은 `components/`, 문구와 구성은 `app/page.tsx`.

**Tech Stack:** Next.js 16, React 19, TypeScript, Vitest.

Spec: `docs/superpowers/specs/2026-12-21-site-redesign-design.md`

## Global Constraints

- 한국어만. README체: 1인칭 없이 담백한 평서문, 구체적 상황과 숫자. 아래에 적힌 문구를 그대로 쓴다.
- 색: 배경 `#1b1d21`, 글자 `#d7dae0`, 흐린 글자 `#8b9099`, 테두리 `#2d3036`. 모델 색 opus `#c678dd`, sonnet `#56b6c2`, haiku `#98c379`.
- 서버 렌더와 첫 클라이언트 렌더가 같아야 한다(OS 감지·움직임 줄이기는 effect에서).
- `basePath: "/Agentree"`, `output: "export"` 그대로.
- 커밋은 작은 단위, 메시지는 한국어 `type(scope): 내용`. 공동저자 줄을 넣지 않는다.
- 모든 명령은 `site/` 안에서: `npm test`, `npm run build`.

---

### Task 1: 데모에 타임라인·요약 보기

**Files:**
- Modify: `site/lib/demo.ts`
- Modify: `site/test/demo.test.ts`
- Modify: `site/components/TreeDemo.tsx`

**Interfaces:**
- Consumes: `demoRows(step)`, `NODES`, `Model` (같은 파일)
- Produces: `timelineRows(step): TimelineRow[]`, `demoSummary(step): DemoSummary`

- [ ] **Step 1: 실패하는 테스트 추가** — `site/test/demo.test.ts` 끝에 붙이고, 맨 위 import를 `import { DEMO_STEPS, demoRows, demoSummary, timelineRows } from "../lib/demo";`로 바꾼다.

```ts
describe("timelineRows", () => {
  it("서브에이전트가 없으면 비어 있다", () => {
    expect(timelineRows(0)).toEqual([]);
  });

  it("세션 줄은 빼고, 첫 시작부터 마지막 끝까지를 0~1로 놓는다", () => {
    const r = timelineRows(11);
    expect(r.map((x) => x.id)).toEqual(["a", "b", "c", "d"]);
    // 범위는 1단계(a 시작) ~ 9단계(b 끝)
    expect(r[0]).toMatchObject({ from: 0, to: 0.625, status: "done" });
    expect(r[1]).toMatchObject({ from: 0.125, to: 1 });
  });

  it("실행 중인 막대는 지금까지 자란다", () => {
    const b = timelineRows(5).find((x) => x.id === "b");
    // 범위 1~5, b는 2부터 지금(5)까지
    expect(b).toMatchObject({ from: 0.25, to: 1, status: "running" });
  });
});

describe("demoSummary", () => {
  it("처음에는 모두 0", () => {
    expect(demoSummary(0)).toEqual({ agents: 0, peak: 0, depth: 0, models: [], running: 0, done: 0 });
  });

  it("넷이 동시에 돌 때", () => {
    expect(demoSummary(4)).toEqual({
      agents: 4,
      peak: 4,
      depth: 2,
      models: [
        { model: "opus", count: 1 },
        { model: "sonnet", count: 2 },
        { model: "haiku", count: 1 },
      ],
      running: 4,
      done: 0,
    });
  });

  it("다 끝난 뒤에도 동시 최대는 남는다", () => {
    expect(demoSummary(11)).toMatchObject({ agents: 4, peak: 4, running: 0, done: 4 });
  });
});
```

- [ ] **Step 2: 실패 확인** — `npm test` → `timelineRows`/`demoSummary`가 없어 실패.

- [ ] **Step 3: 구현** — `site/lib/demo.ts` 끝에 붙인다.

```ts
export interface TimelineRow {
  id: string;
  prefix: string;
  model: Model;
  label: string;
  status: "running" | "done";
  /** 막대 시작 위치 (0~1) */
  from: number;
  /** 막대 끝 위치 (0~1) */
  to: number;
}

const endAt = (n: DemoNode, step: number) => (n.end !== null && n.end <= step ? n.end : step);
const subagents = (step: number) => NODES.filter((n) => n.parent !== null && n.start <= step);

/** 타임라인 보기: 첫 서브에이전트가 시작한 때부터 마지막이 끝난(또는 지금) 때까지를 0~1로 놓는다. 세션 줄은 뺀다. */
export function timelineRows(step: number): TimelineRow[] {
  const subs = subagents(step);
  if (subs.length === 0) return [];
  const begin = Math.min(...subs.map((n) => n.start));
  const span = Math.max(Math.max(...subs.map((n) => endAt(n, step))) - begin, 1);
  return demoRows(step)
    .filter((r) => r.id !== "s")
    .map((r) => {
      const n = NODES.find((x) => x.id === r.id) as DemoNode;
      return {
        id: r.id,
        prefix: r.prefix,
        model: r.model,
        label: r.label,
        status: r.status,
        from: (n.start - begin) / span,
        to: (endAt(n, step) - begin) / span,
      };
    });
}

export interface DemoSummary {
  agents: number;
  /** 동시에 돈 최대 개수 */
  peak: number;
  /** 세션 아래 가장 깊은 중첩 */
  depth: number;
  models: { model: Model; count: number }[];
  running: number;
  done: number;
}

/** 요약 보기: TUI 요약처럼 서브에이전트 수, 동시 최대, 깊이, 모델별·상태별 수. */
export function demoSummary(step: number): DemoSummary {
  const subs = subagents(step);
  let peak = 0;
  for (let t = 0; t <= step; t++) {
    peak = Math.max(peak, subs.filter((n) => n.start <= t && (n.end === null || n.end > t)).length);
  }
  const depthOf = (n: DemoNode): number =>
    n.parent === null ? 0 : 1 + depthOf(NODES.find((x) => x.id === n.parent) as DemoNode);
  const models = (["opus", "sonnet", "haiku"] as Model[])
    .map((model) => ({ model, count: subs.filter((n) => n.model === model).length }))
    .filter((m) => m.count > 0);
  const done = subs.filter((n) => n.end !== null && n.end <= step).length;
  return {
    agents: subs.length,
    peak,
    depth: subs.reduce((m, n) => Math.max(m, depthOf(n)), 0),
    models,
    running: subs.length - done,
    done,
  };
}
```

- [ ] **Step 4: 통과 확인** — `npm test` → 모두 통과.

- [ ] **Step 5: 보기 탭** — `site/components/TreeDemo.tsx`를 통째로 바꾼다.

```tsx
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
    if (e.key !== "v" && e.key !== "V") return;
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
              type="button"
              role="tab"
              aria-selected={view === k}
              className={view === k ? "on" : ""}
              onClick={() => setView(k)}
            >
              {name}
            </button>
          ))}
        </div>
      </div>
      <div className="demo-body" role="tabpanel">
        {view === "tree" && <Tree step={step} />}
        {view === "timeline" && <Timeline step={step} />}
        {view === "summary" && <Summary step={step} />}
      </div>
      <div className="demo-help">↑↓ 이동  ←→ 접기/펼치기  Enter 대화  a 전체/활성  v 보기  q 종료</div>
    </figure>
  );
}
```

- [ ] **Step 6: 확인** — `npm test`, `npx tsc --noEmit` 통과. (CSS는 Task 3에서.)

- [ ] **Step 7: 커밋**

```bash
git add site/lib/demo.ts site/test/demo.test.ts site/components/TreeDemo.tsx
git commit -m "feat(site): 데모에 타임라인·요약 보기 탭"
```

---

### Task 2: OS별 다운로드 카드

**Files:**
- Modify: `site/lib/release.ts`
- Modify: `site/test/release.test.ts`
- Create: `site/components/DownloadCards.tsx`
- Modify: `site/components/DownloadButton.tsx`
- Delete: `site/components/DownloadTable.tsx`

**Interfaces:**
- Consumes: `LatestRelease`, `Download`, `AssetKind`, `KIND_INFO`, `RELEASES_URL`, `primaryDownload` (`lib/release.ts`), `formatBytes` (`lib/format.ts`), `detectPlatform`, `Platform` (`lib/platform.ts`)
- Produces: `cardFiles(release): CardFiles`, `DownloadCards({ release })`

- [ ] **Step 1: 실패하는 테스트** — `site/test/release.test.ts` import에 `cardFiles`를 더하고 끝에 붙인다.

```ts
describe("cardFiles", () => {
  it("카드마다 들어갈 파일을 나눈다", () => {
    const f = cardFiles(toLatestRelease(RELEASE));
    expect(f.windows?.name).toBe("Agentree_0.3.2_x64-setup.exe");
    expect(f.deb?.name).toBe("Agentree_0.3.2_amd64.deb");
    expect(f.appImage?.name).toBe("Agentree_0.3.2_amd64.AppImage");
    expect(f.cli.map((d) => d.name)).toEqual([
      "agentree-0.3.2-x86_64-windows.zip",
      "agentree-0.3.2-x86_64-linux.tar.gz",
    ]);
  });

  it("Release를 못 읽으면 모두 비어 있다", () => {
    expect(cardFiles(null)).toEqual({ windows: null, deb: null, appImage: null, cli: [] });
  });
});
```

- [ ] **Step 2: 실패 확인** — `npm test`.

- [ ] **Step 3: 구현** — `site/lib/release.ts` 끝에 붙인다.

```ts
/** 다운로드 카드에 들어갈 파일. 없는 파일은 null. */
export interface CardFiles {
  windows: Download | null;
  deb: Download | null;
  appImage: Download | null;
  cli: Download[];
}

export function cardFiles(release: LatestRelease | null): CardFiles {
  const pick = (kind: AssetKind) => release?.downloads.find((d) => d.kind === kind) ?? null;
  return {
    windows: pick("windows-setup"),
    deb: pick("linux-deb"),
    appImage: pick("linux-appimage"),
    cli: release?.downloads.filter((d) => d.kind === "cli-windows" || d.kind === "cli-linux") ?? [],
  };
}
```

- [ ] **Step 4: 통과 확인** — `npm test`.

- [ ] **Step 5: 카드 컴포넌트** — `site/components/DownloadCards.tsx`

```tsx
"use client";

import { useEffect, useState } from "react";
import { formatBytes } from "../lib/format";
import { detectPlatform, type Platform } from "../lib/platform";
import { KIND_INFO, RELEASES_URL, cardFiles, type Download, type LatestRelease } from "../lib/release";

function FileButton({ file, label }: { file: Download | null; label: string }) {
  return (
    <a className="btn primary file-btn" href={file?.url ?? RELEASES_URL}>
      <span>{label}</span>
      {file && (
        <span className="file-meta">
          {file.name} · {formatBytes(file.size)}
        </span>
      )}
    </a>
  );
}

function CopyLine({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // 클립보드를 못 쓰는 브라우저에서는 직접 선택해 복사한다.
    }
  };
  return (
    <div className="copy-line">
      <code>{text}</code>
      <button type="button" onClick={copy}>
        {copied ? "복사됨" : "복사"}
      </button>
    </div>
  );
}

/** Windows / Linux / macOS 카드. 방문자 OS 카드는 감지한 뒤 강조한다(서버 렌더에는 강조 없음). */
export function DownloadCards({ release }: { release: LatestRelease | null }) {
  const [platform, setPlatform] = useState<Platform | null>(null);

  useEffect(() => {
    setPlatform(detectPlatform(navigator.userAgent, navigator.platform));
  }, []);

  const f = cardFiles(release);
  const debName = f.deb?.name ?? "Agentree_<버전>_amd64.deb";
  const mine = (p: Platform) => (platform === p ? " mine" : "");
  const badge = (p: Platform) => platform === p && <span className="badge">내 컴퓨터</span>;

  return (
    <>
      <div className="os-cards">
        <article className={`os-card${mine("windows")}`}>
          <header>
            <h3>Windows</h3>
            {badge("windows")}
          </header>
          <p className="os-note">Windows 10 이상, 64비트</p>
          <FileButton file={f.windows} label="설치 파일 받기" />
          <ol className="os-steps">
            <li>
              받은 파일을 실행합니다. 관리자 권한은 필요 없습니다. &quot;Windows의 PC 보호&quot; 창이 뜨면{" "}
              <b>추가 정보 → 실행</b>을 누르세요. 코드 서명 인증서가 없어서 뜨는 경고입니다.
            </li>
            <li>
              <b>터미널을 새로 열고</b> Claude Code를 쓰는 폴더에서 <code>agentree</code>를 실행합니다. 설치 전에 열어 둔
              터미널은 바뀐 PATH를 모릅니다.
            </li>
            <li>
              데스크톱 앱은 시작 메뉴의 <b>Agentree</b>로 켭니다.
            </li>
          </ol>
        </article>

        <article className={`os-card${mine("linux")}`}>
          <header>
            <h3>Linux</h3>
            {badge("linux")}
          </header>
          <p className="os-note">Debian·Ubuntu 계열, x86_64</p>
          <FileButton file={f.deb} label=".deb 받기" />
          <ol className="os-steps">
            <li>
              받은 폴더에서 설치합니다.
              <CopyLine text={KIND_INFO["linux-deb"].install(debName)} />
            </li>
            <li>
              Claude Code를 쓰는 폴더에서 <code>agentree</code>를 실행합니다.
            </li>
            <li>
              데스크톱 앱은 앱 메뉴의 <b>Agentree</b>로 켭니다.
            </li>
          </ol>
          {f.appImage && (
            <p className="os-alt">
              다른 배포판은 <a href={f.appImage.url}>AppImage</a>({formatBytes(f.appImage.size)})를 받아{" "}
              <code>chmod +x</code> 후 실행하세요. 앱만 들어 있고 <code>agentree</code> 명령은 없습니다.
            </p>
          )}
        </article>

        <article className="os-card off">
          <header>
            <h3>macOS</h3>
          </header>
          <p className="os-note">아직 지원하지 않습니다.</p>
          <p className="os-alt">지금은 Windows와 Linux용 파일만 만들고 있습니다.</p>
        </article>
      </div>

      {f.cli.length > 0 && (
        <details className="cli-only">
          <summary>터미널(TUI)만 쓰기</summary>
          <p>
            앱 없이 <code>agentree</code> 명령만 필요하면 압축 파일을 받아 풀고, 안의 실행 파일을 PATH에 있는 폴더에
            넣으세요. 이렇게 설치해도 TUI는 스스로 업데이트합니다.
          </p>
          <ul>
            {f.cli.map((d) => (
              <li key={d.kind}>
                <a href={d.url}>{d.name}</a> · {formatBytes(d.size)}
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
```

- [ ] **Step 6: 첫 화면 버튼** — `site/components/DownloadButton.tsx`를 통째로 바꾼다.

```tsx
"use client";

import { useEffect, useState } from "react";
import { formatBytes } from "../lib/format";
import { detectPlatform, type Platform } from "../lib/platform";
import { RELEASES_URL, primaryDownload, type LatestRelease } from "../lib/release";

/** 방문자 OS에 맞는 설치 파일 버튼. OS를 알기 전과 설치 파일이 없는 OS는 다운로드 영역으로 보낸다. */
export function DownloadButton({ release }: { release: LatestRelease | null }) {
  const [platform, setPlatform] = useState<Platform | null>(null);

  useEffect(() => {
    setPlatform(detectPlatform(navigator.userAgent, navigator.platform));
  }, []);

  const main = platform ? primaryDownload(release, platform) : null;
  const all = release ? "#download" : RELEASES_URL;

  return (
    <div className="cta">
      <a className="btn primary" href={main ? main.url : all}>
        {main ? (main.kind === "windows-setup" ? "Windows 설치 파일 받기" : "Linux .deb 받기") : "다운로드"}
      </a>
      <a className="btn" href={all}>
        {main ? "다른 OS · 터미널용만" : "모든 파일 보기"}
      </a>
      <p className="cta-meta">
        {main
          ? `${main.name} · ${formatBytes(main.size)}`
          : platform === "other"
            ? "Windows와 Linux(x86_64)를 지원합니다. macOS는 아직 지원하지 않습니다."
            : release
              ? `v${release.version}`
              : "GitHub Releases에서 받을 수 있습니다."}
      </p>
    </div>
  );
}
```

- [ ] **Step 7: 표 지우기** — `git rm site/components/DownloadTable.tsx`. `app/page.tsx`가 아직 이 파일을 쓰므로, 이 Task에서는 `app/page.tsx`의 `DownloadTable` import를 `DownloadCards`로, `<DownloadTable release={release} />`를 `<DownloadCards release={release} />`로만 바꾼다(나머지는 Task 3).

- [ ] **Step 8: 확인** — `npm test`, `npx tsc --noEmit` 통과.

- [ ] **Step 9: 커밋**

```bash
git add site/lib/release.ts site/test/release.test.ts site/components/DownloadCards.tsx site/components/DownloadButton.tsx site/app/page.tsx
git commit -m "feat(site): OS별 다운로드 카드와 설치 단계"
```

---

### Task 3: 문구와 구성 다시 쓰기

**Files:**
- Modify: `site/app/page.tsx` (통째로)
- Modify: `site/app/globals.css` (통째로)

**Interfaces:**
- Consumes: `DownloadButton`, `DownloadCards`, `TreeDemo`, `formatDate`, `REPO_URL`, `RELEASES_URL`, `fetchLatestRelease`

- [ ] **Step 1: `site/app/page.tsx`**

```tsx
import Image from "next/image";
import type { ReactNode } from "react";
import { DownloadButton } from "../components/DownloadButton";
import { DownloadCards } from "../components/DownloadCards";
import { TreeDemo } from "../components/TreeDemo";
import { formatDate } from "../lib/format";
import { REPO_URL, RELEASES_URL, fetchLatestRelease } from "../lib/release";
import logo from "./logo.png";

const KEYS: [string, string][] = [
  ["↑ ↓", "이동"],
  ["← →", "접기 / 펼치기"],
  ["a", "실행 중인 것만 / 전체"],
  ["v", "트리 → 타임라인 → 요약"],
  ["Enter", "대화 보기 (Esc로 닫기)"],
  ["o", "폴더 고르기 (데스크톱)"],
  ["t", "항상 위 (데스크톱)"],
  ["c / u", "업데이트 확인 / 설치 (TUI)"],
  ["q", "종료"],
];

const FAQ: { q: ReactNode; a: ReactNode }[] = [
  {
    q: "macOS에서도 쓸 수 있나요?",
    a: <p>아직은 안 됩니다. 지금은 Windows와 Linux(x86_64)용 파일만 만들고 있습니다.</p>,
  },
  {
    q: "설치할 때 'Windows의 PC 보호' 창이 떠요.",
    a: (
      <p>
        코드 서명 인증서를 쓰지 않아서 Windows SmartScreen이 띄우는 경고입니다. <b>추가 정보 → 실행</b>을 누르면 설치가
        진행됩니다. 설치한 뒤 받는 업데이트 파일은 Agentree가 따로 서명을 확인합니다.
      </p>
    ),
  },
  {
    q: (
      <>
        <code>agentree: command not found</code>가 나와요.
      </>
    ),
    a: (
      <p>
        설치하기 전에 열어 둔 터미널이라 바뀐 PATH를 모르는 경우입니다. 터미널을 새로 여세요. VS Code처럼 터미널을 품은
        프로그램이라면 그 프로그램을 다시 켜야 합니다.
      </p>
    ),
  },
  {
    q: "'세션이 없습니다'만 보여요.",
    a: (
      <p>
        Agentree는 Claude Code를 실행한 바로 그 폴더를 기준으로 세션을 찾습니다. 하위 폴더에서 Claude Code를 실행했다면 그
        하위 폴더를 고르세요. 기본 화면은 실행 중인 세션만 보여주므로 <kbd>a</kbd>를 눌러 지난 세션까지 볼 수도 있습니다.
      </p>
    ),
  },
  {
    q: "실행 중인지는 어떻게 판단하나요?",
    a: (
      <p>
        세션은 Claude Code가 <code>~/.claude/sessions</code>에 남기는 정보로 그 프로세스가 아직 살아 있는지 확인합니다.
        그래서 입력을 기다리며 쉬는 세션도 ●로 남고, Claude Code를 닫으면 2초 안에 ○로 바뀝니다. 서브에이전트는 결과가
        돌아오면 ✓, Esc로 멈췄거나 세션이 끝나면 ○입니다.
      </p>
    ),
  },
  {
    q: "대화 내용이 밖으로 나가나요?",
    a: (
      <p>
        아니요. Agentree는 Claude Code가 이 컴퓨터에 남기는 <code>~/.claude</code> 아래 기록을 읽기만 하고, 바꾸거나 어디로
        보내지 않습니다. 인터넷에 접속하는 건 GitHub에서 새 버전을 확인할 때뿐입니다.
      </p>
    ),
  },
  {
    q: "업데이트는 어떻게 되나요? 끌 수 있나요?",
    a: (
      <>
        <p>
          데스크톱 앱은 켤 때, TUI는 켜져 있는 동안 6시간마다 새 버전을 확인합니다. 새 버전이 있으면 앱은 창 위쪽에 막대를,
          TUI는 아래 줄에 알림을 띄웁니다. 막대를 누르거나 TUI에서 <kbd>u</kbd>를 누르면 서명을 확인한 파일로 바꾼 뒤 다시
          켜집니다. 바로 확인하려면 앱의 ⟳ 버튼이나 TUI의 <kbd>c</kbd>를 누르세요.
        </p>
        <p>
          .deb로 설치했다면 자동으로 바뀌지 않으니 새 .deb를 받아 다시 설치하세요. TUI의 확인을 끄려면 환경 변수{" "}
          <code>AGENTREE_NO_UPDATE=1</code>을 설정합니다.
        </p>
      </>
    ),
  },
  {
    q: "지우려면 어떻게 하나요?",
    a: (
      <p>
        Windows는 <b>설정 → 앱</b>에서 Agentree를 제거합니다. PATH에 넣은 항목도 함께 지워집니다. .deb로 설치했다면{" "}
        <code>sudo apt remove agentree</code>, AppImage와 CLI 압축 파일은 파일을 지우면 됩니다.
      </p>
    ),
  },
];

export default async function Home() {
  const release = await fetchLatestRelease();
  const notesUrl = release?.notesUrl ?? RELEASES_URL;

  return (
    <main>
      <header className="top">
        <a className="brand" href="#">
          <Image src={logo} alt="" width={28} height={28} />
          Agentree
        </a>
        <nav>
          <a href="#use">쓰는 법</a>
          <a href="#faq">질문</a>
          <a href="#download">다운로드</a>
          <a href={REPO_URL}>GitHub</a>
        </nav>
      </header>

      <section className="hero">
        <div className="hero-text">
          <h1>
            Claude Code가 띄운
            <br />
            서브에이전트를 트리로 봅니다
          </h1>
          <p className="lead">
            Claude Code는 큰 일을 나눠 서브에이전트에게 맡기고, 서브에이전트가 또 서브에이전트를 띄우기도 합니다. 터미널만
            봐서는 지금 몇 개가 돌고 있는지, 어느 것이 4분째 안 끝나는지 알기 어렵습니다. Agentree는 Claude Code가 남기는
            기록을 읽어 그 구조를 실시간 트리로 그립니다.
          </p>
          <p className="sub">
            터미널용 <code>agentree</code> 명령과 작은 데스크톱 앱이 함께 설치됩니다. Windows와 Linux를 지원합니다.
          </p>
          <DownloadButton release={release} />
        </div>
        <TreeDemo />
      </section>

      <section id="use" className="block">
        <h2>이렇게 씁니다</h2>
        <div className="scenes">
          <article className="scene">
            <div className="mock mock-split" aria-hidden="true">
              <div>
                <span className="dim">~/work/my-app</span>
                {"\n> 로그인 기능 추가해 줘\n\n"}
                <span className="dim">  서브에이전트 2개 실행 중…</span>
              </div>
              <div>
                <span className="ok">●</span> <span className="model opus">[opus]</span>로그인 기능{"\n"}
                <span className="dim">├─ </span>
                <span className="ok">●</span> <span className="model haiku">[haiku]</span>Explore{"\n"}
                <span className="dim">└─ </span>
                <span className="ok">●</span> <span className="model opus">[opus]</span>Plan
              </div>
            </div>
            <h3>claude 옆에 띄워 두기</h3>
            <p>
              터미널을 둘로 나눠 한쪽에서 <code>claude</code>로 일을 시키고, 다른 쪽에 <code>agentree</code>를 띄워 둡니다.
              Claude가 Explore 에이전트 셋을 동시에 띄우면 세 줄이 생기고, 끝나는 대로 ●가 ✓로 바뀝니다.
            </p>
          </article>

          <article className="scene">
            <div className="mock mock-desk" aria-hidden="true">
              <div className="lines">
                <span style={{ width: "62%" }} />
                <span style={{ width: "80%" }} />
                <span style={{ width: "45%" }} />
                <span style={{ width: "70%" }} />
                <span style={{ width: "55%" }} />
              </div>
              <div className="float">
                <span className="dim">Agentree 📌</span>
                {"\n"}
                <span className="ok">●</span> 로그인 기능{"\n"}
                <span className="dim">├─ ✓</span> Explore{"\n"}
                <span className="dim">└─ </span>
                <span className="ok">●</span> Plan
              </div>
            </div>
            <h3>다른 일 하면서 작은 창으로 보기</h3>
            <p>
              긴 작업을 맡겨 두고 에디터나 브라우저로 넘어갈 때는 데스크톱 앱이 편합니다. <kbd>t</kbd>를 누르면 창이 항상
              위에 떠 있으니, 화면 구석에 작게 두고 ●가 모두 ✓로 바뀌었는지만 보면 됩니다.
            </p>
          </article>

          <article className="scene">
            <div className="mock mock-tl" aria-hidden="true">
              <div>
                <span className="name">Explore</span>
                <i style={{ marginLeft: "0%", width: "36%", background: "var(--haiku)" }} />
              </div>
              <div>
                <span className="name">Plan</span>
                <i style={{ marginLeft: "10%", width: "88%", background: "var(--opus)" }} />
              </div>
              <div>
                <span className="name">  초안</span>
                <i style={{ marginLeft: "22%", width: "50%", background: "var(--sonnet)" }} />
              </div>
              <div>
                <span className="name">  예시</span>
                <i style={{ marginLeft: "32%", width: "24%", background: "var(--sonnet)" }} />
              </div>
              <span className="talk">Enter → 받은 지시 · 답 · 도구 호출</span>
            </div>
            <h3>끝나고 돌아보기</h3>
            <p>
              작업이 끝나면 <kbd>v</kbd>로 타임라인을 엽니다. 몇 개가 동시에 돌았는지, 어느 에이전트가 오래 걸렸는지 막대
              길이로 보입니다. 궁금한 줄에서 <kbd>Enter</kbd>를 누르면 그 에이전트가 받은 지시와 답, 도구 호출을 순서대로
              읽을 수 있습니다.
            </p>
          </article>
        </div>
      </section>

      <section className="block">
        <h2>줄마다 보이는 것</h2>
        <div className="anatomy" aria-label="한 줄의 구성: 상태, 모델, 에이전트 종류와 맡은 일, 경과 시간">
          <span className="dim">└─</span>
          <span className="part">
            <span className="ok">●</span>
            <small>상태</small>
          </span>
          <span className="part">
            <span className="model sonnet">[sonnet]</span>
            <small>모델</small>
          </span>
          <span className="part grow">
            <span>general-purpose — 초안 작성</span>
            <small>에이전트 종류 — 맡은 일</small>
          </span>
          <span className="part">
            <span>2m 15s</span>
            <small>경과 시간</small>
          </span>
        </div>
        <div className="facts">
          <div className="card">
            <h3>상태 기호</h3>
            <ul className="marks">
              <li>
                <b>●</b>실행 중
              </li>
              <li>
                <b>✓</b>완료. 결과가 돌아왔습니다.
              </li>
              <li>
                <b>○</b>종료. Esc로 멈췄거나 세션이 끝났습니다.
              </li>
              <li>
                <b>?</b>알 수 없음, 또는 부모를 찾지 못함
              </li>
            </ul>
          </div>
          <div className="card">
            <h3>상세 패널</h3>
            <p>
              고른 줄의 모델, 상태, 시간과 함께 무엇을 썼는지 보여줍니다. <code>Bash</code>·<code>Read</code> 같은 도구별 호출
              횟수, MCP 서버별로 부른 도구, 부른 스킬, 훅 실행과 실패·차단 횟수까지 나옵니다.
            </p>
          </div>
          <div className="card">
            <h3>대화</h3>
            <p>
              <kbd>Enter</kbd>를 누르면 그 세션이나 서브에이전트의 대화를 처음부터 봅니다. 받은 지시, Claude의 답, 도구 호출과
              결과, 실패한 훅, 중단이 차례로 나옵니다. 긴 도구 결과는 앞부분만 보여줍니다.
            </p>
          </div>
        </div>
      </section>

      <section id="download" className="block">
        <h2>다운로드</h2>
        <p className="release-line">
          {release ? (
            <>
              최신 버전 v{release.version}
              {release.publishedAt && <> · {formatDate(release.publishedAt)}</>} · <a href={notesUrl}>바뀐 점 보기</a>
            </>
          ) : (
            <>
              최신 버전 정보를 불러오지 못했습니다. 버튼은 <a href={RELEASES_URL}>GitHub Releases</a>로 연결됩니다.
            </>
          )}
        </p>
        <DownloadCards release={release} />
        <p className="update-note">
          설치한 뒤에는 앱과 TUI가 새 버전을 알려 줍니다. 업데이트 파일은 서명을 확인한 다음에만 설치합니다.
        </p>
      </section>

      <section className="block">
        <h2>키</h2>
        <p>TUI와 데스크톱 앱이 같은 키를 씁니다. 앱에서는 줄을 클릭해 고르고, 더블클릭해 접거나 펼칠 수도 있습니다.</p>
        <table className="keys">
          <tbody>
            {KEYS.map(([k, v]) => (
              <tr key={k}>
                <td>
                  <kbd>{k}</kbd>
                </td>
                <td>{v}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section id="faq" className="block">
        <h2>자주 묻는 질문</h2>
        <div className="faq">
          {FAQ.map(({ q, a }, i) => (
            <details key={i}>
              <summary>{q}</summary>
              {a}
            </details>
          ))}
        </div>
      </section>

      <footer className="foot">
        <span>Agentree는 Anthropic이 만든 공식 도구가 아닙니다.</span>
        <a href={REPO_URL}>GitHub</a>
        <a href={notesUrl}>릴리스 노트</a>
      </footer>
    </main>
  );
}
```

- [ ] **Step 2: `site/app/globals.css`** — 통째로 바꾼다.

```css
:root {
  --bg: #1b1d21;
  --panel: #202328;
  --fg: #d7dae0;
  --dim: #8b9099;
  --border: #2d3036;
  --line: #4b4f56;
  --accent: #98c379;
  --opus: #c678dd;
  --sonnet: #56b6c2;
  --haiku: #98c379;
  --mono: ui-monospace, "Cascadia Mono", "D2Coding", Consolas, "Malgun Gothic", monospace;
}
* { box-sizing: border-box; }
html { scroll-behavior: smooth; }
@media (prefers-reduced-motion: reduce) { html { scroll-behavior: auto; } }
body {
  margin: 0;
  background: var(--bg);
  color: var(--fg);
  font: 16px/1.65 "Pretendard", "Apple SD Gothic Neo", "Malgun Gothic", system-ui, sans-serif;
  word-break: keep-all;
}
a { color: var(--fg); text-underline-offset: 3px; }
a:hover { color: #fff; }
code, pre, kbd { font-family: var(--mono); font-size: 0.88em; }
main { max-width: 1120px; margin: 0 auto; padding: 0 24px; }
.dim { color: var(--dim); }
.ok { color: var(--accent); }

.top { display: flex; justify-content: space-between; align-items: center; padding: 20px 0; }
.brand { display: flex; align-items: center; gap: 10px; font-weight: 700; text-decoration: none; }
.top nav { display: flex; gap: 20px; font-size: 14px; }
.top nav a { color: var(--dim); text-decoration: none; }
.top nav a:hover { color: var(--fg); }

.hero { display: grid; grid-template-columns: 1fr 1.15fr; gap: 48px; align-items: center; min-height: 80vh; padding: 32px 0 72px; }
.hero h1 { font-size: 38px; line-height: 1.3; margin: 0 0 20px; letter-spacing: -0.02em; }
.lead { color: var(--fg); opacity: 0.85; font-size: 17px; margin: 0 0 16px; max-width: 34em; }
.sub { color: var(--dim); font-size: 15px; margin: 0 0 28px; max-width: 34em; }

.cta { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; }
.btn { display: inline-block; padding: 12px 20px; border: 1px solid var(--line); border-radius: 8px; text-decoration: none; font-weight: 600; font-size: 15px; }
.btn.primary { background: var(--fg); color: var(--bg); border-color: var(--fg); }
.btn.primary:hover { background: #fff; color: var(--bg); }
.btn:focus-visible, a:focus-visible, button:focus-visible, summary:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; }
.cta-meta { flex-basis: 100%; color: var(--dim); font-size: 13px; margin: 4px 0 0; font-family: var(--mono); overflow-wrap: anywhere; }

/* 데모 */
.demo { margin: 0; background: var(--panel); border: 1px solid var(--border); border-radius: 10px; font-family: var(--mono); font-size: 13px; overflow: hidden; }
.demo:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; }
.demo-bar { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 8px 14px; border-bottom: 1px solid var(--border); font-weight: 700; }
.demo-tabs { display: flex; gap: 2px; }
.demo-tabs button { background: none; border: 1px solid transparent; border-radius: 4px; color: var(--dim); font: inherit; font-weight: 400; padding: 1px 8px; cursor: pointer; }
.demo-tabs button:hover { color: var(--fg); }
.demo-tabs button.on { color: var(--fg); border-color: var(--line); }
.demo-body { padding: 12px 14px; min-height: 184px; }
.demo-empty { color: var(--dim); margin: 0; }
.demo-row { display: flex; white-space: pre; line-height: 1.75; border-radius: 4px; transition: background-color 0.6s; }
.demo-row.fresh { background: rgba(152, 195, 121, 0.14); }
.demo-tree { color: var(--line); }
.demo-status, .model { margin-right: 1ch; }
.demo-status.running { color: var(--accent); }
.demo-status.done { color: var(--dim); }
.demo-label { overflow: hidden; text-overflow: ellipsis; }
.demo-time { margin-left: auto; padding-left: 16px; color: var(--dim); }
.demo-help { padding: 6px 14px; border-top: 1px solid var(--border); color: var(--dim); font-size: 12px; white-space: pre; overflow: hidden; }
.model.opus { color: var(--opus); }
.model.sonnet { color: var(--sonnet); }
.model.haiku { color: var(--haiku); }
.tl-name { flex: 0 0 46%; overflow: hidden; text-overflow: ellipsis; }
.tl-track { flex: 1; position: relative; align-self: center; height: 10px; background: var(--border); border-radius: 2px; }
.tl-bar { position: absolute; top: 0; bottom: 0; min-width: 4px; border-radius: 2px; opacity: 0.5; transition: left 0.6s, width 0.6s; }
.tl-bar.running { opacity: 1; }
.tl-bar.opus, .sum-bar.opus { background: var(--opus); }
.tl-bar.sonnet, .sum-bar.sonnet { background: var(--sonnet); }
.tl-bar.haiku, .sum-bar.haiku { background: var(--haiku); }
.demo-summary { display: grid; gap: 8px; line-height: 1.6; }
.sum-model { display: flex; align-items: center; gap: 1ch; }
.sum-model .model { width: 7ch; margin: 0; }
.sum-bar { display: inline-block; height: 10px; border-radius: 2px; transition: width 0.6s; }
@media (prefers-reduced-motion: reduce) { .demo-row, .tl-bar, .sum-bar { transition: none; } }

/* 구역 */
.block { padding: 80px 0; border-top: 1px solid var(--border); }
.block h2 { font-size: 26px; margin: 0 0 24px; letter-spacing: -0.01em; }
.block > p { color: var(--dim); max-width: 44em; }
.card { padding: 20px; border: 1px solid var(--border); border-radius: 10px; background: var(--panel); }
.card h3 { margin: 0 0 10px; font-size: 17px; }
.card p { margin: 0; color: var(--dim); font-size: 15px; }

/* 쓰는 장면 */
.scenes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 28px; }
.scene h3 { margin: 18px 0 8px; font-size: 17px; }
.scene p { margin: 0; color: var(--dim); font-size: 15px; }
.mock { position: relative; height: 150px; border: 1px solid var(--border); border-radius: 8px; background: var(--panel); font-family: var(--mono); font-size: 11px; line-height: 1.7; overflow: hidden; }
.mock .model { margin-right: 0.5ch; }
.mock-split { display: grid; grid-template-columns: 1fr 1fr; }
.mock-split > div { padding: 10px; white-space: pre; overflow: hidden; }
.mock-split > div + div { border-left: 1px solid var(--border); }
.mock-desk .lines { display: grid; gap: 9px; padding: 14px; }
.mock-desk .lines span { display: block; height: 6px; border-radius: 3px; background: var(--border); }
.mock-desk .float { position: absolute; right: 10px; bottom: 10px; width: 56%; padding: 6px 8px; background: var(--bg); border: 1px solid var(--line); border-radius: 6px; white-space: pre; box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45); }
.mock-tl { display: grid; gap: 7px; align-content: start; padding: 14px; }
.mock-tl div { display: flex; align-items: center; }
.mock-tl .name { flex: 0 0 9ch; color: var(--dim); white-space: pre; }
.mock-tl i { display: block; height: 8px; border-radius: 2px; }
.mock-tl .talk { margin-top: 6px; padding-top: 8px; border-top: 1px solid var(--border); color: var(--dim); }

/* 줄 해부 */
.anatomy { display: flex; flex-wrap: wrap; gap: 6px 1.2ch; align-items: flex-start; margin-bottom: 24px; padding: 22px; background: var(--panel); border: 1px solid var(--border); border-radius: 10px; font-family: var(--mono); font-size: 15px; }
.part { display: inline-flex; flex-direction: column; gap: 6px; }
.part.grow { flex: 1; }
.part small { padding-top: 4px; border-top: 1px solid var(--line); color: var(--dim); font: 12px/1.4 "Pretendard", "Malgun Gothic", system-ui, sans-serif; white-space: nowrap; }
.anatomy .model { margin: 0; }
.facts { display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
.marks { list-style: none; margin: 0; padding: 0; color: var(--dim); font-size: 15px; }
.marks li { margin-bottom: 4px; }
.marks b { display: inline-block; width: 2ch; color: var(--fg); font-family: var(--mono); }

/* 다운로드 */
.release-line { margin: -8px 0 24px; color: var(--dim); font-size: 14px; }
.os-cards { display: grid; grid-template-columns: 1fr 1fr 0.7fr; gap: 16px; align-items: start; }
.os-card { padding: 22px; border: 1px solid var(--border); border-radius: 12px; background: var(--panel); }
.os-card.mine { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
.os-card.off { opacity: 0.6; }
.os-card header { display: flex; align-items: center; gap: 10px; }
.os-card h3 { margin: 0; font-size: 20px; }
.badge { padding: 2px 8px; border-radius: 999px; background: rgba(152, 195, 121, 0.15); color: var(--accent); font-size: 12px; }
.os-note { margin: 4px 0 16px; color: var(--dim); font-size: 14px; }
.file-btn { display: flex; flex-direction: column; gap: 2px; }
.file-meta { font-family: var(--mono); font-size: 12px; font-weight: 400; opacity: 0.75; overflow-wrap: anywhere; }
.os-steps { margin: 18px 0 0; padding-left: 1.2em; color: var(--dim); font-size: 14px; }
.os-steps li { margin-bottom: 10px; }
.os-steps b, .os-steps code { color: var(--fg); }
.os-alt { margin: 12px 0 0; color: var(--dim); font-size: 14px; }
.copy-line { display: flex; align-items: center; gap: 8px; margin-top: 6px; padding: 6px 6px 6px 10px; background: var(--bg); border-radius: 6px; }
.copy-line code { flex: 1; overflow-x: auto; white-space: nowrap; color: var(--fg); }
.copy-line button { flex: none; padding: 2px 8px; background: none; border: 1px solid var(--line); border-radius: 4px; color: var(--fg); font-size: 12px; cursor: pointer; }
.cli-only { margin-top: 24px; border-top: 1px solid var(--border); }
.update-note { margin-top: 16px; color: var(--dim); font-size: 14px; }

/* 키, 질문 */
.keys { width: auto; border-collapse: collapse; font-size: 14px; }
.keys td { padding: 8px 12px; border-bottom: 1px solid var(--border); }
.keys td:first-child { width: 96px; }
kbd { padding: 2px 8px; border: 1px solid var(--line); border-radius: 4px; background: var(--panel); }
.faq { max-width: 52em; }
.faq details { border-top: 1px solid var(--border); }
.faq details:last-child { border-bottom: 1px solid var(--border); }
details summary { padding: 12px 0; font-weight: 600; cursor: pointer; }
details p, details ul { max-width: 46em; margin: 0 0 14px; color: var(--dim); font-size: 15px; }

.foot { display: flex; flex-wrap: wrap; gap: 8px 20px; padding: 32px 0 48px; border-top: 1px solid var(--border); color: var(--dim); font-size: 14px; }
.foot span { margin-right: auto; }

@media (max-width: 900px) {
  .hero { grid-template-columns: 1fr; min-height: 0; }
  .hero h1 { font-size: 30px; }
  .scenes, .facts, .os-cards { grid-template-columns: 1fr; }
  .top nav a:not(:nth-last-child(-n + 2)) { display: none; }
}
```

- [ ] **Step 3: 확인** — `npm test`, `npm run build` 통과. `grep -c '서브에이전트를 트리로 봅니다' out/index.html`, `grep -c '내 컴퓨터\|os-card' out/index.html`(os-card ≥ 1), `grep -c '자주 묻는 질문' out/index.html` 모두 1 이상.

- [ ] **Step 4: 커밋**

```bash
git add site/app/page.tsx site/app/globals.css
git commit -m "feat(site): 문구를 다시 쓰고 쓰는 장면·줄 설명·자주 묻는 질문 추가"
```

---

### Task 4 (controller): 눈으로 확인하고 배포

- [ ] `site/out`을 `/Agentree/` 아래에 두고 로컬로 띄워 데스크톱·좁은 폭(390px)에서 본다: 데모 탭 셋, 카드 강조, 복사 버튼, 질문 펼치기.
- [ ] `git push origin main` 후 Site 워크플로가 성공하고 https://leesanghyeok0731.github.io/Agentree/ 에 새 문구가 보이는지 확인한다.
