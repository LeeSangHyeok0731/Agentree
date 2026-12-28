import type ko from "../messages/ko.json";

/** 데모 속 세션 제목과 맡은 일. 문구는 messages의 sample에 있다. */
export type Task = keyof typeof ko.sample;

export interface Label {
  /** 서브에이전트 종류. 세션이면 null. 앱처럼 번역하지 않는다. */
  kind: string | null;
  task: Task;
}

/** 세션은 제목, 서브에이전트는 "종류 — 맡은 일" */
export function labelOf({ kind, task }: Label, text: (task: Task) => string): string {
  return kind ? `${kind} — ${text(task)}` : text(task);
}
