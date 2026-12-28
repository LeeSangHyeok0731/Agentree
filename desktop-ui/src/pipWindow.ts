import { LogicalSize, PhysicalPosition, PhysicalSize } from "@tauri-apps/api/dpi";
import { availableMonitors, currentMonitor, getCurrentWindow, type Monitor } from "@tauri-apps/api/window";
import { t } from "./i18n";
import { centerRect, defaultRect, onScreen, parseRect, type Rect } from "./pip";

const RECT_KEY = "pipRect";
const PIP_MIN = new LogicalSize(200, 60);
/** tauri.conf.json의 minWidth, minHeight와 같다. */
const NORMAL_MIN = new LogicalSize(320, 360);
/** 옮기거나 크기를 바꾸는 동안 매번 저장하지 않게 기다리는 시간. */
const SAVE_MS = 300;

/** PiP로 바꾸기 전의 창. PiP가 아니면 null. */
let normal: { rect: Rect; maximized: boolean } | null = null;
let unlisten: (() => void)[] = [];
let saveTimer: ReturnType<typeof setTimeout> | undefined;

async function readRect(): Promise<Rect> {
  const w = getCurrentWindow();
  const [p, s] = await Promise.all([w.outerPosition(), w.innerSize()]);
  return { x: p.x, y: p.y, width: s.width, height: s.height };
}

/** 배율이 다른 모니터로 옮기면 크기가 바뀌므로 자리를 먼저 정한다. */
async function placeWindow(r: Rect): Promise<void> {
  const w = getCurrentWindow();
  await w.setPosition(new PhysicalPosition(r.x, r.y));
  await w.setSize(new PhysicalSize(r.width, r.height));
}

function workArea(m: Monitor): Rect {
  const { position, size } = m.workArea;
  return { x: position.x, y: position.y, width: size.width, height: size.height };
}

/** 기억해 둔 자리. 없거나 화면 밖이면 지금 모니터의 오른쪽 아래. */
async function pipRect(): Promise<Rect | null> {
  const monitors = await availableMonitors();
  const saved = parseRect(localStorage.getItem(RECT_KEY));
  if (saved && onScreen(saved, monitors.map(workArea))) return saved;
  const m = (await currentMonitor()) ?? monitors[0];
  return m ? defaultRect(workArea(m), m.scaleFactor) : null;
}

/** 돌아갈 자리. PiP인 동안 그 모니터가 없어졌으면 지금 모니터의 가운데. */
async function normalRect(rect: Rect): Promise<Rect> {
  const monitors = await availableMonitors();
  if (onScreen(rect, monitors.map(workArea))) return rect;
  const m = (await currentMonitor()) ?? monitors[0];
  return m ? centerRect(rect, workArea(m)) : rect;
}

async function saveRect(): Promise<void> {
  const w = getCurrentWindow();
  // 최소화하거나 최대화한 상태의 자리는 PiP 자리가 아니다
  if ((await w.isMinimized()) || (await w.isMaximized())) return;
  const r = await readRect();
  // 읽는 사이에 보통 창으로 돌아갔으면 PiP 자리가 아니다
  if (normal) localStorage.setItem(RECT_KEY, JSON.stringify(r));
}

function saveSoon(): void {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => void saveRect().catch(() => {}), SAVE_MS);
}

/** 보통 창으로 되돌린다. 하나가 실패해도 나머지는 되돌리고, 첫 오류를 던진다. */
async function restore(): Promise<void> {
  const was = normal;
  normal = null;
  clearTimeout(saveTimer);
  for (const stop of unlisten) stop();
  unlisten = [];
  if (!was) return;
  const w = getCurrentWindow();
  const errors: unknown[] = [];
  for (const step of [
    () => w.setAlwaysOnTop(false),
    () => w.setDecorations(true),
    // 끌다가 화면 끝에 붙어 최대화됐으면 먼저 풀어야 자리를 잡을 수 있다
    async () => {
      if (await w.isMaximized()) await w.unmaximize();
    },
    async () => placeWindow(await normalRect(was.rect)),
    () => w.setMinSize(NORMAL_MIN),
    () => (was.maximized ? w.maximize() : Promise.resolve()),
  ]) {
    try {
      await step();
    } catch (e) {
      errors.push(e);
    }
  }
  if (errors.length > 0) throw errors[0];
}

/** 제목 표시줄 없는 작은 창으로 바꿔 항상 위에 둔다. 실패하면 되돌리고 오류를 던진다. */
export async function enterPip(): Promise<void> {
  const w = getCurrentWindow();
  // macOS의 전체 화면에서는 제목 표시줄을 없앨 수 없고, 화면 전체가 PiP 자리로 저장된다
  if (await w.isFullscreen()) throw new Error(t("error.fullscreen"));
  const maximized = await w.isMaximized();
  // 최대화를 풀어야 돌아갈 크기를 알 수 있다
  if (maximized) await w.unmaximize();
  try {
    normal = { rect: await readRect(), maximized };
    const target = await pipRect();
    await w.setMinSize(PIP_MIN);
    await w.setDecorations(false);
    await w.setAlwaysOnTop(true);
    if (target) await placeWindow(target);
    unlisten = [await w.onMoved(saveSoon)];
    unlisten.push(await w.onResized(saveSoon));
  } catch (e) {
    if (normal) await restore().catch(() => {});
    else if (maximized) await w.maximize().catch(() => {});
    throw e;
  }
}

export async function leavePip(): Promise<void> {
  await saveRect().catch(() => {});
  await restore();
}

export async function dragWindow(): Promise<void> {
  await getCurrentWindow().startDragging();
}
