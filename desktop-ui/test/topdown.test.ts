import { describe, expect, it } from "vitest";
import { headerHtml, statusHtml, treeHtml } from "../src/render";
import { BOX_W, inside, layout, type Layout } from "../src/topdown";
import type { Node } from "../src/types";
import { applyUpdate, handleKey, newView, selectedNode, visibleForest, type Key, type View } from "../src/view";

function n(id: string, children: Node[] = [], extra: Partial<Node> = {}): Node {
  return {
    id, kind: "Subagent", model: "claude-haiku-5-5", model_history: [], title: null,
    agent_type: null, description: null, status: "Done", started_at: null,
    last_active_at: null, orphan: false, children, ...extra,
  };
}
const s = (id: string, children: Node[] = [], extra: Partial<Node> = {}) => n(id, children, { kind: "Session", ...extra });

function topdown(sessions: Node[], activeOnly = false): View {
  const v = newView({ sessions, warnings: 0 }, activeOnly);
  handleKey(v, "cycleView");
  expect(v.mode).toBe("topdown");
  return v;
}
const place = (sessions: Node[]) => layout(visibleForest(topdown(sessions)));
const at = (l: Layout, id: string) => l.boxes.find((b) => b.v.node.id === id)!;
const press = (v: View, ...keys: Key[]) => keys.forEach((k) => handleKey(v, k));
const sel = (v: View) => selectedNode(v)?.id;

describe("나무 배치", () => {
  it("부모를 자식들의 가운데 위에 둔다", () => {
    const l = place([s("s", [n("a"), n("b"), n("c")])]);
    expect(at(l, "a").x).toBe(0);
    expect(at(l, "s").x).toBe(at(l, "b").x);
    expect(at(l, "s").y).toBe(0);
    expect(at(l, "a").y).toBeGreaterThan(0);
    expect(l.width).toBe(at(l, "c").x + BOX_W);
    expect(l.lines).toHaveLength(1);
    const two = place([s("s", [n("a"), n("b")])]);
    expect(at(two, "s").x).toBe((at(two, "a").x + at(two, "b").x) / 2);
  });

  it("같은 깊이의 상자가 겹치지 않고 왼쪽 끝에서 시작한다", () => {
    const l = place([
      s("s", [n("a", [n("a1"), n("a2"), n("a3")]), n("b"), n("c", [n("c1", [n("c2"), n("c3"), n("c4")])])]),
      s("t"),
      s("u", [n("u1"), n("u2")]),
    ]);
    for (const y of new Set(l.boxes.map((b) => b.y))) {
      const row = l.boxes.filter((b) => b.y === y);
      for (let i = 1; i < row.length; i++) expect(row[i]!.x).toBeGreaterThanOrEqual(row[i - 1]!.x + BOX_W + 12);
    }
    expect(Math.min(...l.boxes.map((b) => b.x))).toBe(0);
    expect(Math.max(...l.boxes.map((b) => b.x)) + BOX_W).toBe(l.width);
  });

  it("세션끼리는 가로로 겹치지 않는다", () => {
    const l = place([s("s", [n("a"), n("b")]), s("t")]);
    expect(at(l, "t").x).toBeGreaterThan(at(l, "b").x + BOX_W);
  });

  it("빈 목록", () => {
    expect(layout([])).toEqual({ boxes: [], lines: [], width: 0, height: 0 });
  });

  it("상자가 조금이라도 잘리면 보이지 않는 것으로 본다", () => {
    const pane = { left: 0, top: 0, right: 100, bottom: 100 };
    expect(inside({ left: 0, top: 0, right: 100, bottom: 40 }, pane)).toBe(true);
    expect(inside({ left: 1, top: 0, right: 101, bottom: 40 }, pane)).toBe(false);
    expect(inside({ left: 0, top: -1, right: 50, bottom: 40 }, pane)).toBe(false);
  });
});

describe("나무 보기의 키", () => {
  const family = () => [s("s1", [n("a1", [n("a2")]), n("a3")]), s("s2"), s("s3", [n("b1")])];

  it("↑ 부모, ↓ 첫 자식, ←→ 같은 깊이의 옆", () => {
    const v = topdown(family());
    press(v, "up");
    expect(sel(v)).toBe("s1");
    press(v, "down");
    expect(sel(v)).toBe("a1");
    press(v, "right");
    expect(sel(v)).toBe("a3");
    press(v, "right");
    expect(sel(v)).toBe("b1");
    press(v, "right");
    expect(sel(v)).toBe("b1");
    press(v, "up", "left");
    expect(sel(v)).toBe("s2");
    press(v, "down");
    expect(sel(v)).toBe("s2");
  });

  it("Space는 이 보기에서만 접고 펼친다", () => {
    const v = newView({ sessions: family(), warnings: 0 }, false);
    press(v, "fold");
    expect(v.collapsed.size).toBe(0);
    press(v, "cycleView", "fold");
    expect(visibleForest(v)[0]!.hidden).toBe(3);
    press(v, "down");
    expect(sel(v)).toBe("s1");
    press(v, "fold");
    expect(visibleForest(v)[0]!.children).toHaveLength(2);
  });

  it("필터로 숨은 자식뿐이면 접지 않는다", () => {
    const v = topdown([s("s", [n("d")], { status: "Running" })], true);
    press(v, "fold");
    expect(v.collapsed.size).toBe(0);
  });
});

describe("나무 그리기", () => {
  const text = (html: string) => html.replace(/<[^>]+>/g, "");

  it("상자에 기호·모델·이름을 넣고 선택·접힘을 표시한다", () => {
    const v = topdown([
      s("s", [n("a", [n("x")], { description: "코드 <탐색>", agent_type: "Explore" }), n("b", [], { agent_type: "Plan" })], {
        title: "설계",
        status: "Running",
        model: "claude-opus-5-5",
      }),
    ]);
    press(v, "down", "fold");
    const html = treeHtml(v, 0);
    expect(html.match(/data-id=/g)).toHaveLength(3);
    expect(html).toMatch(/class="box sel" data-id="a"/);
    expect(html).toContain("<path");
    expect(text(html)).toContain("● opus");
    expect(text(html)).toContain("설계");
    expect(text(html)).toContain("✓ haiku ▸1");
    expect(html).toContain("코드 &#60;탐색&#62;");
    expect(text(html)).toContain("Plan");
    expect(text(html)).not.toContain("Explore");
  });

  it("새 노드를 강조하고, 헤더와 아래 줄이 이 보기에 맞게 바뀐다", () => {
    const v = topdown([s("s")]);
    applyUpdate(v, { project: "p", snapshot: { sessions: [s("s", [n("a")])], warnings: 0 }, added: ["a"] }, 1000);
    expect(treeHtml(v, 1000).match(/class="flash"/g)).toHaveLength(1);
    expect(treeHtml(v, 9000)).not.toContain('class="flash"');
    expect(headerHtml("C:/p", v, false)).toContain(">나무<");
    expect(statusHtml(v)).toContain("Space 접기");
  });
});
