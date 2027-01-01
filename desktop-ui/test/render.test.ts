import { describe, expect, it } from "vitest";
import { detailHtml, headerHtml, helpHtml, pickHtml, settingsHtml, statusHtml, treeHtml } from "../src/render";
import type { Node } from "../src/types";
import { handleKey, newView, toggleCollapse, togglePrs } from "../src/view";

const empty = () => newView({ sessions: [], warnings: 2 }, true);

describe("폴더 선택 표시", () => {
  it("폴더가 없으면 헤더에 '폴더 선택', 있으면 마지막 두 단계를 보여준다", () => {
    expect(headerHtml("")).toContain("📁 폴더 선택");
    const h = headerHtml(["C:", "Users", "me", "work", "proj"].join(String.fromCharCode(92)));
    expect(h).toContain("📁 work/proj");
    expect(h).toContain('id="btn-folder"');
  });

  it("안내 화면에 폴더 선택 버튼이 있다", () => {
    expect(pickHtml(false)).toContain('id="btn-pick"');
  });

  it("안내 화면에서 폴더를 고르지 않고 모든 프로젝트를 볼 수 있다", () => {
    expect(pickHtml(false)).toContain('<button id="btn-pick-all">켜져 있는 모든 프로젝트</button>');
  });

  it("오류가 있으면 경고 수 대신 오류를 보여준다", () => {
    expect(statusHtml(empty())).toContain("경고 2");
    const s = statusHtml(empty(), "폴더를 열지 못했습니다: <x>");
    expect(s).toContain('class="error"');
    expect(s).toContain("&#60;x&#62;");
    expect(s).not.toContain("경고 2");
    expect(s).toContain("? 도움말");
  });

  it("아래 줄에는 도움말 키만 두고 나머지는 도움말에 모은다", () => {
    expect(statusHtml(empty())).toContain('<button id="btn-help">? 도움말</button>');
    expect(statusHtml(empty())).not.toContain("이동");
    expect(helpHtml()).toContain("<dt>q / Esc</dt><dd>찾는 중이면 찾기를 지우고, 아니면 대화를 닫습니다.</dd>");
    expect(helpHtml()).toContain("<dt>Space</dt><dd>선택한 상자의 서브에이전트를 접거나 펼칩니다.</dd>");
  });

  it("업데이트 키도 TUI와 같게 안내한다", () => {
    expect(helpHtml()).toContain("<dt>c</dt><dd>업데이트된 버전이 있는지 확인합니다.</dd>");
    expect(helpHtml()).toContain("<dt>u</dt><dd>새 버전 알림이 떴을 때 업데이트합니다.</dd>");
  });

  it("고정 대신 PiP 버튼과 키를 안내한다", () => {
    expect(settingsHtml("C:/p", empty(), false, "")).toContain('id="btn-pip"');
    expect(helpHtml()).toContain("작은 창(PiP)으로 바꿉니다.");
  });
});

function n(id: string, extra: Partial<Node> = {}, children: Node[] = []): Node {
  return {
    id, kind: "Subagent", model: "claude-haiku-5-5", model_history: [], title: null,
    agent_type: null, description: null, status: "Done", started_at: null,
    last_active_at: null, orphan: false, children, ...extra,
  };
}

describe("켠 직후", () => {
  it("기록을 읽는 동안에는 폴더를 고르라고 하지 않는다", () => {
    expect(pickHtml(true)).toContain("읽는 중");
    expect(pickHtml(true)).not.toContain("btn-pick");
  });
});

describe("모든 프로젝트 보기", () => {
  const session = n("s1", { kind: "Session", title: "회의", project: "C:\\work\\<api>" });
  const view = () => newView({ sessions: [session], warnings: 0 }, false);

  it("세션 앞에 폴더 이름을, 상세에 전체 경로를 보여준다", () => {
    expect(treeHtml(view(), 0)).toContain('<span class="proj">&#60;api&#62;</span> · 회의');
    expect(detailHtml(view(), 0)).toContain("C:\\work\\&#60;api&#62;");
    const v = view();
    v.mode = "topdown";
    expect(treeHtml(v, 0)).toContain("&#60;api&#62; · 회의");
  });

  it("폴더 하나를 볼 때 세션이 없으면 TUI와 같은 안내를 보여준다", () => {
    expect(treeHtml(empty(), 0)).toContain("세션이 시작되면 표시됩니다");
  });

  it("헤더와 빈 화면에 모든 프로젝트임을 알린다", () => {
    expect(headerHtml("*")).toContain("모든 프로젝트");
    expect(settingsHtml("*", empty(), false, "")).toContain('id="scope-all" class="on"');
    expect(settingsHtml("C:/p", empty(), false, "")).toContain('id="scope-all" class=""');
    expect(treeHtml(empty(), 0, true)).toContain("켜져 있는 Claude Code가 없습니다");
  });
});

describe("상세 패널", () => {
  it("모델 이력은 같은 계열도 구분되게 버전까지 보여준다", () => {
    const s = n("s", { kind: "Session", model_history: ["claude-opus-5-5", "claude-opus-5-6"] });
    expect(detailHtml(newView({ sessions: [s], warnings: 0 }, false), 0)).toContain("opus-5-5 → opus-5-6");
  });

  const tokens = { input: 10, output: 1500, cache_read: 0, cache_creation: 0 };

  it("토큰은 자신과 합계를 나란히, 자식이 없으면 자신만 보여준다", () => {
    const child = n("a", { tokens: { ...tokens, output: 500 } });
    const s = n("s", { kind: "Session", tokens }, [child]);
    const v = newView({ sessions: [s], warnings: 0 }, false);
    const nums = '<span class="num">1.5k</span><span class="num">2.0k</span>';
    expect(detailHtml(v, 0)).toContain(nums);
    v.selected = "a";
    expect(detailHtml(v, 0)).toContain('<span class="num">500</span></div>');
    expect(detailHtml(v, 0)).not.toContain("합계");
  });

  it("컨텍스트는 자신 칸에만 보여주고, 모르면 줄을 뺀다", () => {
    const s = n("s", { kind: "Session", tokens, context: 312_400 }, [n("a", { tokens })]);
    const v = newView({ sessions: [s], warnings: 0 }, false);
    expect(detailHtml(v, 0)).toContain('컨텍스트</span><span class="num">312.4k</span><span class="num"></span>');
    v.selected = "a";
    expect(detailHtml(v, 0)).not.toContain("컨텍스트");
  });

  const shownPrs = (html: string) => [...html.matchAll(/data-pr="([^"]*)"/g)].map((m) => m[1]);

  const copyButtons = (html: string) => [...html.matchAll(/data-copy="([^"]*)"[^>]*>([^<]*)</g)].map((m) => [m[1], m[2]]);

  it("비용과 PR을 최근 것부터 보여준다", () => {
    const prs = [1, 2, 3].map((i) => `https://x/pull/${i}`);
    const s = n("s", { kind: "Session", cost: { usd: 11.857, partial: true }, prs });
    const html = detailHtml(newView({ sessions: [s], warnings: 0 }, false), 0);
    expect(html).toContain("API 기준 $11.86 이상");
    expect(shownPrs(html)).toEqual([prs[2], prs[1], prs[0]]);
    expect(html).not.toContain("btn-prs");
    expect(detailHtml(newView({ sessions: [n("t", { kind: "Session" })], warnings: 0 }, false), 0)).not.toContain("비용");
  });

  it("PR이 세 개를 넘으면 접어 두고, 펼치면 모두 보여준다", () => {
    const prs = [1, 2, 3, 4].map((i) => `https://x/pull/${i}`);
    const v = newView({ sessions: [n("s", { kind: "Session", prs })], warnings: 0 }, false);
    expect(detailHtml(v, 0)).toContain("4개 ▸");
    expect(shownPrs(detailHtml(v, 0))).toEqual([]);
    togglePrs(v);
    expect(detailHtml(v, 0)).toContain("4개 ▾");
    expect(shownPrs(detailHtml(v, 0))).toEqual([...prs].reverse());
    togglePrs(v);
    expect(shownPrs(detailHtml(v, 0))).toEqual([]);
  });

  it("PR은 제목으로 보여주고, 제목을 읽지 못했으면 주소와 복사 버튼을 보여준다", () => {
    const prs = ["https://github.com/o/r/pull/1", "https://github.com/o/r/pull/2"];
    const v = newView({ sessions: [n("s", { kind: "Session", prs })], warnings: 0 }, false);
    const html = detailHtml(v, 0, new Map([[prs[0]!, null], [prs[1]!, "<b> 고치기"]]));
    expect(html).toContain("<bdi>#2 &#60;b&#62; 고치기</bdi>");
    expect(html).toContain("<bdi>github.com/o/r/pull/1</bdi>");
    expect(html.match(/↗/g)).toHaveLength(2);
    expect(shownPrs(html)).toEqual([prs[1], prs[0]]);
    expect(copyButtons(html)).toEqual([[prs[0], "📋"]]);
    const copied = detailHtml(v, 0, new Map([[prs[0]!, null]]), prs[0]);
    expect(copyButtons(copied)).toEqual([[prs[0], "✅"]]);
  });

  it("PR 제목을 묻는 동안에는 통신 중이라고 보여준다", () => {
    const prs = ["https://github.com/o/r/pull/1"];
    const html = detailHtml(newView({ sessions: [n("s", { kind: "Session", prs })], warnings: 0 }, false), 0);
    expect(html).toContain("<bdi>#1 GitHub 통신 중…</bdi>");
    expect(shownPrs(html)).toEqual(prs);
    expect(copyButtons(html)).toEqual([]);
  });

  it("긴 이름은 잘려도 전체를 툴팁으로 볼 수 있고 실패한 훅을 표시한다", () => {
    const activity = { tools: { "<t>": 3 }, mcp: {}, skills: {}, hooks: { Stop: { ok: 1, failed: 2, blocked: 0 } } };
    const html = detailHtml(newView({ sessions: [n("s", { kind: "Session", activity })], warnings: 0 }, false), 0);
    expect(html).toContain('title="&#60;t&#62;">&#60;t&#62;</span><span class="num">3</span>');
    expect(html).toContain('<span class="bad">실패 2</span><span class="num">3</span>');
  });
});

describe("텍스트 트리", () => {
  const snap = () => ({
    sessions: [
      n("s1", { kind: "Session", model: "claude-opus-5-5", status: "Running", title: "<설계> 회의" }, [
        n("a1", { status: "Running" }, [n("a2")]),
        n("a3"),
      ]),
    ],
    warnings: 0,
  });
  const text = (html: string) => html.replace(/<[^>]+>/g, "");

  it("행마다 접두어, 상태 기호, 모델, 세션 제목을 TUI처럼 보여준다", () => {
    const html = treeHtml(newView(snap(), false), 0);
    const lines = [...html.matchAll(/<div class="row[^"]*"[^>]*>(.*?)<\/div>/g)].map((m) => text(m[1]!));
    expect(lines[0]).toMatch(/^● \[opus\] &#60;설계&#62; 회의/);
    expect(lines[1]).toMatch(/^├─ ● \[haiku\]/);
    expect(lines[2]).toMatch(/^│  └─ ✓ \[haiku\]/);
    expect(lines[3]).toMatch(/^└─ ✓ \[haiku\]/);
    expect(html).toContain('data-id="s1"');
  });

  it("선택한 행에 sel 클래스, 접힌 행에 숨은 수를 붙인다", () => {
    const v = newView(snap(), false);
    toggleCollapse(v, "a1");
    const html = treeHtml(v, 0);
    expect(html).toMatch(/<div class="row[^"]*sel[^"]*" data-id="a1"/);
    expect(text(html)).toContain("● [haiku] ▸1");
    expect(html).not.toContain('data-id="a2"');
  });

  it("서브에이전트는 역할과 설명을 --dump처럼 붙인다", () => {
    const v = newView({ sessions: [n("x", { agent_type: "Explore", description: "코드 찾기" }), n("y", { agent_type: "Plan" })], warnings: 0 }, false);
    const t = text(treeHtml(v, 0));
    expect(t).toContain("[haiku] Explore — 코드 찾기");
    expect(t).toContain("[haiku] Plan");
    expect(t).not.toContain("Plan —");
  });

  it("보일 노드가 없으면 안내를 보여준다", () => {
    expect(treeHtml(newView({ sessions: [], warnings: 0 }, true), 0)).toContain("세션이 없습니다");
  });
});

describe("타임라인과 요약 보기", () => {
  const text = (html: string) => html.replace(/<[^>]+>/g, "");
  const iso = (sec: number) => new Date(Date.parse("2026-12-07T10:00:00Z") + sec * 1000).toISOString();
  const snap = () => ({
    sessions: [
      n("s1", { kind: "Session", model: "claude-opus-5-5", status: "Running", title: "세션", started_at: iso(0), last_active_at: iso(100) }, [
        n("a1", { status: "Done", description: "코드 찾기", agent_type: "Explore", started_at: iso(0), last_active_at: iso(50) }),
        n("a2", { status: "Done", model: "claude-sonnet-5-5", started_at: iso(50), last_active_at: iso(100) }),
      ]),
    ],
    warnings: 0,
  });

  it("v로 트리 → 나무 → 타임라인 → 요약 → 트리, 설정 창에 지금 보기", () => {
    const v = newView(snap(), false);
    expect(settingsHtml("C:/p", v, false, "")).toContain('aria-pressed="true">트리<');
    handleKey(v, "cycleView");
    expect(settingsHtml("C:/p", v, false, "")).toContain('aria-pressed="true">나무<');
    handleKey(v, "cycleView");
    expect(v.mode).toBe("timeline");
    expect(settingsHtml("C:/p", v, false, "")).toContain('aria-pressed="true">타임라인<');
    handleKey(v, "cycleView");
    handleKey(v, "cycleView");
    expect(v.mode).toBe("tree");
  });

  it("타임라인은 세션 행에 범위를, 서브에이전트 행에 막대를 그린다", () => {
    const v = newView(snap(), false);
    v.mode = "timeline";
    const html = treeHtml(v, Date.parse(iso(200)));
    expect(html).toContain('class="track axis"');
    expect(html).toContain("1m 40s");
    expect(html).toMatch(/class="bar st-done" style="left:0\.00%;width:50\.00%"/);
    expect(html).toMatch(/class="bar st-done" style="left:50\.00%;width:50\.00%"/);
    expect(text(html)).toContain("[haiku] 코드 찾기");
    expect(text(html)).not.toContain("Explore");
  });

  it("요약은 선택한 세션의 통계를 트리 위에 보여준다", () => {
    const v = newView(snap(), false);
    v.mode = "summary";
    handleKey(v, "down");
    const html = treeHtml(v, Date.parse(iso(200)));
    expect(html.startsWith('<div class="summary">')).toBe(true);
    const t = text(html).replace(/\s+/g, " ");
    expect(t).toContain("에이전트 2 · 동시 최대 1 · 깊이 1");
    expect(t).toContain("haiku 1");
    expect(t).toContain("✓ 2");
    expect(html).toContain('data-id="a2"');
  });
});
