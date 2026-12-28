import type { Metadata } from "next";
import { LOCALES, SITE_URL } from "./locale";

/** 검색 엔진에 알려 줄 언어별 주소. path는 "" 또는 "ko/"처럼 이 페이지의 위치. */
export function alternates(path: string): NonNullable<Metadata["alternates"]> {
  return {
    canonical: SITE_URL + path,
    languages: { ...Object.fromEntries(LOCALES.map((l) => [l, `${SITE_URL}${l}/`])), "x-default": SITE_URL },
  };
}
