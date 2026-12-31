// 새 버전 확인과 설치. 진행 상태는 updateState()로 읽어 막대에 그린다.
import type { Update as NewVersion } from "@tauri-apps/plugin-updater";
import { invoke, tauri } from "./backend";
import { SAMPLE_VERSION } from "./sample";
import type { UpdateState } from "./types";
import { afterCheck, nextCheck } from "./updates";

let updState: UpdateState = { kind: "none" };
/** check()가 돌려준 새 버전. 내려받기를 다시 시도할 때도 쓴다. */
let pendingUpdate: NewVersion | null = null;
/** 스스로 새 버전을 확인할 시각(ms). 켠 직후의 첫 확인이 정한다. */
let checkAt = Infinity;
/** 상태가 바뀌면 부른다. */
let changed = (): void => {};

export function onUpdateChange(f: () => void): void {
  changed = f;
}

export function updateState(): UpdateState {
  return updState;
}

/** 켜 둔 동안 때가 되면 다시 확인한다. */
export function checkWhenDue(now: number): void {
  if (now >= checkAt) void checkUpdate();
}

/** "최신 버전입니다"를 보여주는 시간. */
const LATEST_SHOWN_MS = 5000;

/**
 * 새 버전이 있는지 확인한다. 켤 때와 켜 둔 동안의 확인은 실패해도 조용히 넘어가고,
 * 버튼으로 확인하면(manual) 진행 상태와 최신 여부, 실패를 보여준다.
 */
export async function checkUpdate(manual = false): Promise<void> {
  if (updState.kind === "downloading" || updState.kind === "installing" || updState.kind === "checking") return;
  if (!tauri) {
    if (manual) showBriefly({ kind: "latest", version: SAMPLE_VERSION });
    return;
  }
  if (manual) {
    updState = { kind: "checking" };
    changed();
  }
  checkAt = nextCheck(Date.now(), false);
  try {
    if (await invoke<boolean>("update_disabled")) {
      checkAt = Infinity;
      if (manual) showBriefly({ kind: "disabled" });
      return;
    }
    const { check } = await import("@tauri-apps/plugin-updater");
    const u = await check();
    checkAt = nextCheck(Date.now(), true);
    if (u) {
      const next = afterCheck(updState, u.version);
      if (!next) return;
      pendingUpdate = u;
      updState = next;
      changed();
    } else if (manual) {
      const { getVersion } = await import("@tauri-apps/api/app");
      showBriefly({ kind: "latest", version: await getVersion() });
    }
  } catch (e) {
    if (manual) {
      updState = { kind: "check-error", message: String(e) };
      changed();
    }
  }
}

/** 확인 결과를 잠깐 보여주고 감춘다. */
function showBriefly(shown: UpdateState): void {
  updState = shown;
  changed();
  setTimeout(() => {
    if (updState === shown) {
      updState = { kind: "none" };
      changed();
    }
  }, LATEST_SHOWN_MS);
}

/** 새 버전을 내려받아 설치하고 앱을 다시 켠다. */
export async function installUpdate(): Promise<void> {
  const u = pendingUpdate;
  if (!u || updState.kind === "downloading" || updState.kind === "installing") return;
  let total: number | null = null;
  let got = 0;
  updState = { kind: "downloading", percent: null };
  changed();
  try {
    await u.downloadAndInstall((ev) => {
      if (ev.event === "Started") {
        total = ev.data.contentLength ?? null;
      } else if (ev.event === "Progress") {
        got += ev.data.chunkLength;
        updState = { kind: "downloading", percent: total ? Math.min(100, (got / total) * 100) : null };
      } else {
        updState = { kind: "installing" };
      }
      changed();
    });
    // Windows는 설치 프로그램이 앱을 닫고 새 버전을 띄운다. 그 밖에서는 직접 다시 켠다.
    const { relaunch } = await import("@tauri-apps/plugin-process");
    await relaunch();
  } catch (e) {
    updState = { kind: "error", message: String(e) };
    changed();
  }
}
