import { describe, expect, it } from "vitest";
import { centerRect, defaultRect, onScreen, parseRect, pipHtml } from "../src/pip";
import type { Node } from "../src/types";

function n(id: string, extra: Partial<Node> = {}, children: Node[] = []): Node {
  return {
    id, kind: "Subagent", model: "claude-haiku-5-5", model_history: [], title: null,
    agent_type: null, description: null, status: "Running", started_at: null,
    last_active_at: null, orphan: false, children, ...extra,
  };
}
const html = (sessions: Node[], now = 0) => pipHtml({ sessions, warnings: 0 }, now);

describe("PiP 본문", () => {
  it("실행 중인 세션과 서브에이전트만 트리로 보여준다", () => {
    const h = html([
      n("s", { kind: "Session", title: "로그인" }, [
        n("a", { description: "테스트 작성", agent_type: "tester" }),
        n("b", { description: "끝난 일", status: "Done" }),
      ]),
      n("old", { kind: "Session", title: "지난 세션", status: "Ended" }),
    ]);
    expect(h).toContain("로그인");
    expect(h).toContain("└─ ");
    expect(h).toContain("테스트 작성");
    expect(h).not.toContain("끝난 일");
    expect(h).not.toContain("지난 세션");
  });

  it("끝난 부모라도 실행 중인 자식이 있으면 두 줄 다 남는다", () => {
    const h = html([
      n("s", { kind: "Session" }, [n("p", { description: "끝난 부모", status: "Done" }, [n("c", { description: "도는 자식" })])]),
    ]);
    expect(h).toContain("끝난 부모");
    expect(h).toContain("도는 자식");
  });

  it("설명도 역할도 없는 서브에이전트는 '서브에이전트'로 쓴다", () => {
    expect(html([n("s", { kind: "Session" }, [n("a")])])).toContain("서브에이전트");
  });

  it("설명이 없으면 역할을, 세션 제목이 없으면 '세션'을 쓴다", () => {
    const h = html([n("s", { kind: "Session" }, [n("a", { agent_type: "Explore" })])]);
    expect(h).toContain("세션");
    expect(h).toContain("Explore");
  });

  it("프로젝트 이름을 앞에 붙이고 글자를 이스케이프한다", () => {
    const h = html([n("s", { kind: "Session", title: "<b>", project: "C:\\work\\<api>" })]);
    expect(h).toContain('<span class="proj">&#60;api&#62;</span> · &#60;b&#62;');
  });

  it("입력을 기다리는 줄만 표시하고 경과 시간을 셀 시작 시각을 둔다", () => {
    const at = "2026-12-24T00:00:00Z";
    const h = html(
      [n("w", { kind: "Session", title: "기다림", waiting: true, started_at: at }), n("s", { kind: "Session", title: "작업 중" })],
      Date.parse(at) + 65_000,
    );
    expect(h.match(/pip-row waiting/g)).toHaveLength(1);
    const waiting = h.split('<div class="pip-row').filter((row) => row.startsWith(" waiting"));
    expect(waiting[0]).toContain("기다림");
    expect(waiting[0]).not.toContain("작업 중");
    expect(h).toContain(`data-since="${Date.parse(at)}"`);
  });

  it("실행 중인 것이 없으면 한 줄만 보여준다", () => {
    expect(html([])).toBe('<div class="pip-empty">실행 중인 세션 없음</div>');
    expect(html([n("s", { kind: "Session", status: "Ended" })])).toContain("실행 중인 세션 없음");
  });
});

describe("PiP 자리", () => {
  it("처음에는 작업 영역 오른쪽 아래에 배율을 곱한 크기로 둔다", () => {
    expect(defaultRect({ x: 0, y: 0, width: 1920, height: 1040 }, 1)).toEqual({ x: 1584, y: 844, width: 320, height: 180 });
    expect(defaultRect({ x: -2880, y: 100, width: 2880, height: 1700 }, 1.5)).toEqual({ x: -504, y: 1506, width: 480, height: 270 });
  });

  it("돌아갈 모니터가 없으면 작업 영역 가운데에, 넘치면 줄여서 둔다", () => {
    const area = { x: 100, y: 0, width: 1000, height: 800 };
    expect(centerRect({ x: 5000, y: 0, width: 400, height: 600 }, area)).toEqual({ x: 400, y: 100, width: 400, height: 600 });
    expect(centerRect({ x: 5000, y: 0, width: 2000, height: 900 }, area)).toEqual(area);
  });

  it("깨진 저장값은 버린다", () => {
    const r = { x: -10, y: 20, width: 300, height: 100 };
    expect(parseRect(JSON.stringify(r))).toEqual(r);
    for (const bad of [null, "", "{", "null", "[]", '{"x":1}', '{"x":1,"y":2,"width":0,"height":5}', '{"x":"1","y":2,"width":3,"height":4}']) {
      expect(parseRect(bad)).toBeNull();
    }
  });

  it("어느 모니터에도 잡을 만큼 걸치지 않으면 화면 밖이다", () => {
    const screens = [{ x: 0, y: 0, width: 1920, height: 1080 }, { x: 1920, y: 0, width: 1920, height: 1080 }];
    expect(onScreen({ x: 2000, y: 10, width: 320, height: 180 }, screens)).toBe(true);
    expect(onScreen({ x: -280, y: 10, width: 320, height: 180 }, screens)).toBe(true);
    expect(onScreen({ x: -300, y: 10, width: 320, height: 180 }, screens)).toBe(false);
    expect(onScreen({ x: 5000, y: 10, width: 320, height: 180 }, screens)).toBe(false);
    expect(onScreen({ x: 10, y: 1040, width: 320, height: 180 }, screens)).toBe(true);
    expect(onScreen({ x: 10, y: 1080, width: 320, height: 180 }, screens)).toBe(false);
  });
});
