/** 지원하는 언어. 순서는 앱의 언어 목록과 같다. */
export const LOCALES = ["ko", "en", "ja", "zh-CN", "es", "fr", "de"] as const;
export type Locale = (typeof LOCALES)[number];

/** 언어 목록에 보이는 이름. 각 언어로 적는다. */
export const LOCALE_NAMES: Record<Locale, string> = {
  ko: "한국어",
  en: "English",
  ja: "日本語",
  "zh-CN": "简体中文",
  es: "Español",
  fr: "Français",
  de: "Deutsch",
};

/** 배포 주소. canonical과 hreflang에 쓴다. */
export const SITE_URL = "https://leesanghyeok0731.github.io/Agentree/";

const STORAGE_KEY = "agentree-language";

/** 브라우저 언어 목록에서 지원하는 첫 언어. 없으면 영어. 중국어는 번체 환경도 간체로 보여준다. */
export function pickLocale(languages: readonly string[]): Locale {
  for (const tag of languages) {
    const language = tag.toLowerCase().split("-")[0];
    const found = LOCALES.find((l) => l.toLowerCase().split("-")[0] === language);
    if (found) return found;
  }
  return "en";
}

/** 지금 주소의 물음표 뒤와 해시를 그대로 두고 path로 옮긴 주소 */
export function keepPlace(path: string, href: string): string {
  const { search, hash } = new URL(href);
  return new URL(path + search + hash, href).href;
}

/** 언어 메뉴에서 고른 언어. 고른 적이 없거나 저장소를 쓸 수 없으면 null. */
export function savedLocale(): Locale | null {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    return LOCALES.find((l) => l === saved) ?? null;
  } catch {
    return null;
  }
}

export function saveLocale(locale: Locale): void {
  try {
    localStorage.setItem(STORAGE_KEY, locale);
  } catch {
    // 저장하지 못하면 다음 방문 때 브라우저 언어를 따른다.
  }
}
