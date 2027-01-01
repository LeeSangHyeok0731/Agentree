// 앱에서 고른 것. 다음에 켤 때 그대로 이어 간다.
import { MODES, type Mode } from "./view";

/** 입력 대기 알림 */
export const NOTIFY_KEY = "notify";
/** 지난 세션까지 모두 보기 */
export const ALL_KEY = "show-all-sessions";

const MODE_KEY = "view";

export function isOn(key: string, storage: Pick<Storage, "getItem"> = localStorage): boolean {
  return storage.getItem(key) === "1";
}

export function remember(key: string, on: boolean, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(key, on ? "1" : "0");
}

/** 마지막으로 고른 보기 방식. 고른 적이 없으면 트리. */
export function savedMode(storage: Pick<Storage, "getItem"> = localStorage): Mode {
  const saved = storage.getItem(MODE_KEY);
  return MODES.find((m) => m === saved) ?? "tree";
}

export function rememberMode(mode: Mode, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(MODE_KEY, mode);
}
