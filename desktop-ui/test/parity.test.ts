// core(Rust)와 같은 규칙을 쓰는지 확인한다. 예제는 crates/core/src/parity.rs가 만든다.
import { describe, expect, it } from "vitest";
import data from "../../testdata/parity.json";
import * as format from "../src/format";
import { applyEvents } from "../src/patch";
import { interval, sessionStats, timeRange } from "../src/stats";
import type { Node, Snapshot, TreeEvent } from "../src/types";

const before = data.before as Snapshot;
const now = data.now;

function flatten(nodes: Node[]): Node[] {
  return nodes.flatMap((n) => [n, ...flatten(n.children)]);
}

describe("core와 같은 규칙", () => {
  for (const name of ["shortModel", "versionedModel", "formatTokens", "formatDuration", "formatCost"] as const) {
    it(name, () => {
      const f = format[name] as (x: unknown) => string;
      expect(data[name].map(([input]) => [input, f(input)])).toEqual(data[name]);
    });
  }

  it("노드의 상태, 시간, 토큰, 활동 묶음", () => {
    const got = flatten(before.sessions).map((n) => ({
      id: n.id,
      symbol: format.statusSymbol(n),
      label: format.statusLabel(n),
      elapsed: format.elapsedMs(n, now),
      interval: interval(n, now),
      project: format.projectName(n),
      tokens: format.tokenLine(n.tokens),
      sections: format.activitySections(n.activity),
    }));
    expect(got).toEqual(data.nodes);
  });

  it("세션 통계와 타임라인 범위", () => {
    const got = before.sessions.map((s) => ({ id: s.id, range: timeRange(s, now), stats: sessionStats(s, now) }));
    expect(got).toEqual(data.sessions);
  });

  it("이벤트를 반영하면 core와 같은 트리가 된다", () => {
    expect(applyEvents(before, data.events as TreeEvent[])).toEqual(data.after);
  });
});
