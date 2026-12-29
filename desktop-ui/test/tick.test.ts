import { describe, expect, it } from "vitest";
import { pipHtml } from "../src/pip";
import { detailHtml, fillTimes, treeHtml } from "../src/render";
import type { Node } from "../src/types";
import { newView } from "../src/view";

const START = Date.parse("2026-12-01T00:00:00Z");

function n(id: string, extra: Partial<Node> = {}, children: Node[] = []): Node {
  return {
    id, kind: "Subagent", model: "claude-haiku-5-5", model_history: [], title: null,
    agent_type: null, description: null, status: "Running", started_at: "2026-12-01T00:00:00Z",
    last_active_at: null, orphan: false, children, ...extra,
  };
}

describe("1초마다 그리기", () => {
  const sessions = [n("s", { kind: "Session" }, [n("a"), n("b", { status: "Done", last_active_at: "2026-12-01T00:01:40Z" })])];
  const snapshot = { sessions, warnings: 0 };

  // HTML이 그대로면 화면을 다시 만들지 않는다. 누르던 버튼과 선택한 글자도 그대로 남는다
  it("시간만 흐르면 HTML이 바뀌지 않는다", () => {
    const v = newView(snapshot, false);
    for (const html of [(now: number) => treeHtml(v, now), (now: number) => detailHtml(v, now), (now: number) => pipHtml(snapshot, now)]) {
      expect(html(START + 1000)).toBe(html(START + 65_000));
    }
  });

  it("실행 중이면 시작 시각을 두고, 끝났으면 걸린 시간을 바로 쓴다", () => {
    const h = treeHtml(newView(snapshot, false), START + 5000);
    expect(h.split(`data-since="${START}"`)).toHaveLength(3); // 세션과 a
    expect(h).toContain("1m 40s");
  });

  it("시작 시각을 모르면 시간 자리를 만들지 않는다", () => {
    const v = newView({ sessions: [n("s", { kind: "Session", started_at: null })], warnings: 0 }, false);
    expect(treeHtml(v, START)).not.toContain("data-since");
    expect(treeHtml(v, START)).not.toContain('class="time"');
  });

  it("시간 글자를 채우고, 같으면 건드리지 않는다", () => {
    let writes = 0;
    const cell = (since: number) => {
      let text = "";
      return {
        dataset: { since: String(since) },
        get textContent() { return text; },
        set textContent(s: string) { text = s; writes++; },
      };
    };
    const cells = [cell(START), cell(START - 7_200_000), cell(START + 60_000)];
    const root = { querySelectorAll: () => cells } as unknown as ParentNode;
    fillTimes(root, START + 5000);
    // 컴퓨터 시계가 어긋나 시작이 앞서 있어도 음수로 쓰지 않는다
    expect(cells.map((c) => c.textContent)).toEqual(["0m 05s", "2h 00m", "0m 00s"]);
    expect(writes).toBe(3);
    fillTimes(root, START + 6000);
    expect(cells[0]!.textContent).toBe("0m 06s");
    expect(writes).toBe(4);
  });
});
