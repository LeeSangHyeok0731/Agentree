import { invoke, tauri } from "./backend";
import { sampleTitles } from "./sample";

/** PR 주소 → GitHub에서 읽은 제목. 읽지 못했으면 null이고, 아직 답을 받지 못했으면 없다. */
export const prTitles = new Map<string, string | null>();
/** 제목을 물어본 PR과 그 시각(ms). */
const titlesAsked = new Map<string, number>();
const TITLE_RETRY_MS = 60_000;

/** 보이는 PR 가운데 제목을 모르는 것을 GitHub에 묻는다. 못 읽으면 주소를 보여주고 나중에 다시 묻는다. 새로 답을 받았으면 true. */
export async function askTitles(shown: string[], now: number): Promise<boolean> {
  const urls = shown.filter((u) => prTitles.get(u) == null && now - (titlesAsked.get(u) ?? -Infinity) >= TITLE_RETRY_MS);
  if (urls.length === 0) return false;
  for (const u of urls) titlesAsked.set(u, now);
  const titles = tauri ? await invoke<Record<string, string>>("pr_titles", { urls }).catch(() => ({}) as Record<string, string>) : sampleTitles;
  for (const url of urls) prTitles.set(url, titles[url] ?? null);
  return true;
}
