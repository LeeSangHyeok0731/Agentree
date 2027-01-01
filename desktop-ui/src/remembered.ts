/** 앱에서 켜고 끈 것. 다음에 켤 때 그대로 이어 간다. */

/** 입력 대기 알림 */
export const NOTIFY_KEY = "notify";
/** 지난 세션까지 모두 보기 */
export const ALL_KEY = "show-all-sessions";

export function isOn(key: string, storage: Pick<Storage, "getItem"> = localStorage): boolean {
  return storage.getItem(key) === "1";
}

export function remember(key: string, on: boolean, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(key, on ? "1" : "0");
}
