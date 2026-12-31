import { describe, expect, it, vi } from "vitest";
import { receiver } from "../src/sync";
import type { Message } from "../src/types";

const full = (seq: number): Message => ({ kind: "full", seq, project: "p", snapshot: { sessions: [], warnings: 0 }, loading: false });
const patch = (seq: number): Message => ({ kind: "patch", seq, project: "p", events: [], added: [String(seq)] });

function setup(state: Message) {
  const seen: string[] = [];
  const getState = vi.fn(() => Promise.resolve(state));
  const receive = receiver(getState, (step) => seen.push(step.kind === "full" ? "full" : step.added.join()));
  return { seen, getState, receive };
}

describe("앱이 보낸 메시지", () => {
  it("순번대로 반영하고 이미 반영한 것은 버린다", () => {
    const { seen, getState, receive } = setup(full(0));
    for (const m of [full(1), patch(2), patch(2), patch(1), patch(3)]) receive(m);
    expect(seen).toEqual(["full", "2", "3"]);
    expect(getState).not.toHaveBeenCalled();
  });

  it("순번이 끊기면 전체를 한 번만 다시 받고, 그동안 온 것을 이어서 반영한다", async () => {
    const { seen, getState, receive } = setup(full(4));
    // 전체 상태(4)에 이미 든 3은 버리고, 뒤바뀌어 온 5와 6은 차례로 반영한다
    for (const m of [full(1), patch(3), patch(6), patch(5)]) receive(m);
    expect(seen).toEqual(["full"]);
    await vi.waitFor(() => expect(seen).toEqual(["full", "full", "5", "6"]));
    expect(getState).toHaveBeenCalledTimes(1);
  });
});
