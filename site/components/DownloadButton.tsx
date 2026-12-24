"use client";

import { useEffect, useState } from "react";
import { formatBytes } from "../lib/format";
import { detectPlatform, type Platform } from "../lib/platform";
import { RELEASES_URL, cardFiles, primaryDownload, type AssetKind, type LatestRelease } from "../lib/release";

const BUTTON_TEXT: Partial<Record<AssetKind, string>> = {
  "windows-setup": "Windows 설치 파일 받기",
  "linux-deb": "Linux .deb 받기",
  "macos-dmg": "macOS용 .dmg 받기 (실험적)",
};

/** 방문자 OS에 맞는 설치 파일 버튼. OS를 알기 전과 설치 파일이 없는 OS는 다운로드 영역으로 보낸다. */
export function DownloadButton({ release }: { release: LatestRelease | null }) {
  const [platform, setPlatform] = useState<Platform | null>(null);

  useEffect(() => {
    setPlatform(detectPlatform(navigator.userAgent, navigator.platform));
  }, []);

  const main = platform ? primaryDownload(release, platform) : null;
  const all = release ? "#download" : RELEASES_URL;
  // 설치 파일을 줄 수 없는 방문자에게는 지원하는 OS를 알려 준다
  const unsupported = platform === "other" || (platform === "macos" && !main);
  const supported = cardFiles(release).mac
    ? "Windows와 Linux(x86_64), macOS(실험적)를 지원합니다."
    : "Windows와 Linux(x86_64)를 지원합니다. macOS는 아직 지원하지 않습니다.";

  return (
    <div className="cta">
      <a className="btn primary" href={main ? main.url : all}>
        {(main && BUTTON_TEXT[main.kind]) ?? "다운로드"}
      </a>
      {main && (
        <a className="btn" href={all}>
          다른 OS용 파일 보기
        </a>
      )}
      <p className="cta-meta">
        {main
          ? `${main.name} · ${formatBytes(main.size)}`
          : unsupported
            ? supported
            : release
              ? `v${release.version}`
              : "GitHub Releases에서 받을 수 있습니다."}
      </p>
    </div>
  );
}
