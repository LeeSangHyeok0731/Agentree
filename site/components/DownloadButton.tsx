"use client";

import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";
import { formatBytes } from "../lib/format";
import { detectPlatform, type Platform } from "../lib/platform";
import { RELEASES_URL, cardFiles, primaryDownload, type AssetKind, type LatestRelease } from "../lib/release";

const BUTTON_TEXT = {
  "windows-setup": "windows",
  "linux-deb": "linux",
  "macos-dmg": "macos",
} as const satisfies Partial<Record<AssetKind, string>>;

/** 방문자 OS에 맞는 설치 파일 버튼. OS를 알기 전과 설치 파일이 없는 OS는 다운로드 영역으로 보낸다. */
export function DownloadButton({ release }: { release: LatestRelease | null }) {
  const t = useTranslations("cta");
  const [platform, setPlatform] = useState<Platform | null>(null);

  useEffect(() => {
    setPlatform(detectPlatform(navigator.userAgent, navigator.platform));
  }, []);

  const main = platform ? primaryDownload(release, platform) : null;
  const all = release ? "#download" : RELEASES_URL;
  // 설치 파일을 줄 수 없는 방문자에게는 지원하는 OS를 알려 준다
  const unsupported = platform === "other" || (platform === "macos" && !main);
  const supported = t("supported", { mac: cardFiles(release).mac ? "yes" : "no" });

  return (
    <div className="cta">
      <a className="btn primary" href={main ? main.url : all}>
        {t(main && main.kind in BUTTON_TEXT ? BUTTON_TEXT[main.kind as keyof typeof BUTTON_TEXT] : "download")}
      </a>
      {main && (
        <a className="btn" href={all}>
          {t("others")}
        </a>
      )}
      <p className="cta-meta">
        {main
          ? `${main.name} · ${formatBytes(main.size)}`
          : unsupported
            ? supported
            : release
              ? `v${release.version}`
              : t("releases")}
      </p>
    </div>
  );
}
