import { classify, type Step } from "./patch";
import type { Message } from "./types";

type Applied = Extract<Step, { kind: "full" | "patch" }>;

/**
 * 앱이 보낸 메시지를 순번대로 apply에 넘기는 함수를 만든다.
 * 순번이 끊기면(get_state 응답 전에 patch가 오는 등) 전체 상태를 다시 받는다.
 * 그동안 온 patch는 모아 두었다가, 순번이 이어지면 차례로 반영한다.
 */
export function receiver(getState: () => Promise<Message>, apply: (step: Applied) => void): (msg: Message) => void {
  let lastSeq = -1;
  let resyncing = false;
  const pending = new Map<number, Message>();
  const take = (msg: Message): void => {
    const step = classify(msg, lastSeq);
    if (step.kind === "full" || step.kind === "patch") {
      lastSeq = msg.seq;
      apply(step);
    } else if (step.kind === "resync") {
      pending.set(msg.seq, msg);
      if (!resyncing) {
        resyncing = true;
        void getState()
          .then(receive)
          .finally(() => (resyncing = false));
      }
    }
  };
  const receive = (msg: Message): void => {
    take(msg);
    for (const seq of pending.keys()) if (seq <= lastSeq) pending.delete(seq);
    for (let next = pending.get(lastSeq + 1); next; next = pending.get(lastSeq + 1)) {
      pending.delete(next.seq);
      take(next);
    }
  };
  return receive;
}
