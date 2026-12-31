/** 앱 안에서 도는지. 브라우저로 바로 열면 샘플 데이터를 보여준다. */
export const tauri = "__TAURI_INTERNALS__" in window;

/** 앱(crates/desktop)의 명령을 부른다. */
export async function invoke<T = void>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const core = await import("@tauri-apps/api/core");
  return core.invoke<T>(cmd, args);
}
