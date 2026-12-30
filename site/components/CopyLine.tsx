"use client";

import { useTranslations } from "next-intl";
import { useState } from "react";

/** 복사 버튼이 달린 명령 한 줄. */
export function CopyLine({ text }: { text: string }) {
  const t = useTranslations("download");
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // 클립보드를 못 쓰는 브라우저에서는 직접 선택해 복사한다.
    }
  };
  return (
    <div className="copy-line">
      <code>{text}</code>
      <button type="button" onClick={copy}>
        {t(copied ? "copied" : "copy")}
      </button>
    </div>
  );
}
