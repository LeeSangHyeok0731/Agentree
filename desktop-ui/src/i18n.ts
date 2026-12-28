// 화면에 쓰는 언어. 번역은 저장소의 locales/<코드>.json을 core, TUI와 함께 쓴다.
import de from "../../locales/de.json";
import en from "../../locales/en.json";
import es from "../../locales/es.json";
import fr from "../../locales/fr.json";
import ja from "../../locales/ja.json";
import ko from "../../locales/ko.json";
import zhCN from "../../locales/zh-CN.json";

export type Lang = "ko" | "en" | "ja" | "zh-CN" | "es" | "fr" | "de";
/** 번역 키. 없는 키는 tsc가 잡는다. */
export type Key = keyof typeof ko;

/** 지원하는 언어와, 각 언어로 적은 이름 (core Lang::ALL과 같은 순서). */
export const LANGS: readonly { code: Lang; name: string }[] = [
  { code: "ko", name: "한국어" },
  { code: "en", name: "English" },
  { code: "ja", name: "日本語" },
  { code: "zh-CN", name: "简体中文" },
  { code: "es", name: "Español" },
  { code: "fr", name: "Français" },
  { code: "de", name: "Deutsch" },
];

const TABLES: Record<Lang, Record<Key, string>> = { ko, en, ja, "zh-CN": zhCN, es, fr, de };

let current: Lang = "ko";

export function setLang(lang: Lang): void {
  current = lang;
}

export function lang(): Lang {
  return current;
}

export function isLang(code: string): code is Lang {
  return LANGS.some((l) => l.code === code);
}

/**
 * 현재 언어의 문구에서 `{name}` 자리를 값으로 바꾼다. 값에 든 `{…}`는 다시 바꾸지 않는다.
 * 이스케이프하지 않으므로 HTML에 넣을 때는 esc를 거친다.
 */
export function t(key: Key, args: Record<string, string | number> = {}): string {
  return TABLES[current][key].replace(/\{(\w+)\}/g, (whole, name: string) =>
    Object.hasOwn(args, name) ? String(args[name]) : whole,
  );
}
