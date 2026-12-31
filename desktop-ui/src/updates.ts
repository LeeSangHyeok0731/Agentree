import type { UpdateState } from "./types";

/** 켜 둔 동안 새 버전을 확인하는 간격 (TUI의 CHECK_EVERY와 같음). */
export const CHECK_EVERY_MS = 6 * 60 * 60_000;
/** 확인하지 못했을 때 다시 해 보기까지의 시간. 잠자기에서 막 깨면 네트워크가 아직 없다. */
export const CHECK_RETRY_MS = 10 * 60_000;

/** 다음에 스스로 확인할 시각. 잠자기 동안에도 흐르도록 타이머 대신 시각으로 정한다. */
export function nextCheck(now: number, checked: boolean): number {
  return now + (checked ? CHECK_EVERY_MS : CHECK_RETRY_MS);
}

/** 새 버전을 찾은 뒤의 상태. 확인하는 사이에 업데이트를 시작했으면 null이고, 진행 표시를 그대로 둔다. */
export function afterCheck(state: UpdateState, version: string): UpdateState | null {
  return state.kind === "downloading" || state.kind === "installing" ? null : { kind: "available", version };
}

/** u 키로 설치할 수 있는지. 막대에 업데이트 버튼이 보일 때와 같다. */
export function canInstall(state: UpdateState): boolean {
  return state.kind === "available" || state.kind === "error";
}
