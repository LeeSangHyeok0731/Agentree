"use client";

import { useLocale, useTranslations } from "next-intl";
import { LOCALES, LOCALE_NAMES, keepPlace, saveLocale, type Locale } from "../lib/locale";

/** 머리줄의 언어 메뉴. 고른 언어는 다음에 첫 주소로 들어올 때 브라우저 언어보다 먼저 쓴다. */
export function LanguageSelect() {
  const t = useTranslations("language");
  const change = (locale: Locale) => {
    saveLocale(locale);
    location.assign(keepPlace(`../${locale}/`, location.href));
  };
  return (
    <select
      className="lang"
      aria-label={t("label")}
      autoComplete="off"
      value={useLocale()}
      onChange={(e) => change(e.target.value as Locale)}
    >
      {LOCALES.map((l) => (
        <option key={l} value={l} lang={l}>
          {LOCALE_NAMES[l]}
        </option>
      ))}
    </select>
  );
}
