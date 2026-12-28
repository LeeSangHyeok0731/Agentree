"use client";

import { useEffect } from "react";
import { keepPlace, pickLocale, savedLocale } from "../../lib/locale";

/** 고른 언어나 브라우저 언어의 주소로 보내는 첫 페이지. 스크립트가 꺼져 있으면 영어로 간다. */
export default function Root() {
  useEffect(() => {
    // 뒤로 가기가 이 페이지에 걸리지 않게 기록을 남기지 않고 옮긴다
    location.replace(keepPlace(`${savedLocale() ?? pickLocale(navigator.languages)}/`, location.href));
  }, []);

  return (
    <noscript>
      <meta httpEquiv="refresh" content="0; url=en/" />
      <a href="en/">Agentree (English)</a>
    </noscript>
  );
}
