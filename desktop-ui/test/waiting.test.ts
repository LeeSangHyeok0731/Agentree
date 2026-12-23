import { describe, expect, it } from "vitest";
import { statusLabel, statusSymbol } from "../src/format";
import { headerHtml, treeHtml } from "../src/render";
import type { Node, Snapshot } from "../src/types";
import { newView, startedWaiting } from "../src/view";

function snap(waiting: boolean, status: Node["status"] = "Running", id = "s"): Snapshot {
  const node: Node = {
    id, kind: "Session", model: null, model_history: [], title: null, agent_type: null, description: null,
    status, waiting, started_at: null, last_active_at: null, orphan: false, children: [],
  };
  return { sessions: [node], warnings: 0 };
}

describe("입력 대기", () => {
  it("기호와 이름이 실행 중과 다르고, 활성만 보기에 남는다", () => {
    const node = snap(true).sessions[0]!;
    expect(statusSymbol(node)).toBe("◐");
    expect(statusLabel(node)).toBe("입력 대기");
    expect(treeHtml(newView(snap(true), true), 0)).toContain('<span class="st-waiting">◐</span>');
  });

  it("작업하던 세션이 기다리기 시작할 때만 알린다", () => {
    expect(startedWaiting(snap(false), snap(true))).toBe(true);
    expect(startedWaiting(snap(true), snap(true))).toBe(false);
    expect(startedWaiting(snap(true), snap(false))).toBe(false);
    // 다시 연 세션과 처음 보는 세션은 알리지 않는다
    expect(startedWaiting(snap(false, "Ended"), snap(true))).toBe(false);
    expect(startedWaiting(snap(false, "Running", "other"), snap(true))).toBe(false);
  });

  it("알림 버튼은 켜졌을 때 강조한다", () => {
    const v = newView(snap(false), true);
    expect(headerHtml("p", v, false, true)).toContain('id="btn-notify" class="on"');
    expect(headerHtml("p", v, false, false)).toContain('id="btn-notify" class=""');
  });
});
