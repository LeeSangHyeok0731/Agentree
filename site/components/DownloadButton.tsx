"use client";

import { useEffect, useState } from "react";
import { formatBytes } from "../lib/format";
import { detectPlatform, type Platform } from "../lib/platform";
import { KIND_INFO, RELEASES_URL, primaryDownload, type LatestRelease } from "../lib/release";

/** 방문자 OS에 맞는 설치 파일 버튼. OS를 알기 전과 설치 파일이 없는 OS는 다운로드 표로 보낸다. */
export function DownloadButton({ release }: { release: LatestRelease | null }) {
  const [platform, setPlatform] = useState<Platform | null>(null);

  useEffect(() => {
    setPlatform(detectPlatform(navigator.userAgent, navigator.platform));
  }, []);

  const main = platform ? primaryDownload(release, platform) : null;
  const fallbackHref = release ? "#download" : RELEASES_URL;

  return (
    <div className="cta">
      {main ? (
        <a className="btn primary" href={main.url}>
          {KIND_INFO[main.kind].os.split(" ")[0]}용 다운로드
        </a>
      ) : (
        <a className="btn primary" href={fallbackHref}>
          다운로드
        </a>
      )}
      <a className="btn" href={fallbackHref}>
        {main ? "다른 OS와 모든 파일" : "모든 파일 보기"}
      </a>
      <p className="cta-meta">
        {main
          ? `v${release?.version} · ${formatBytes(main.size)} · ${main.name}`
          : platform === "other"
            ? "Windows와 Linux를 지원합니다. macOS는 아직 지원하지 않습니다."
            : release
              ? `v${release.version}`
              : "GitHub Releases에서 받을 수 있습니다."}
      </p>
    </div>
  );
}
