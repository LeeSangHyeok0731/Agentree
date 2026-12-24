"use client";

import { useEffect, useState } from "react";
import { formatBytes } from "../lib/format";
import { detectPlatform, type Platform } from "../lib/platform";
import { KIND_INFO, RELEASES_URL, cardFiles, type Download, type LatestRelease } from "../lib/release";

// 앱 안의 CLI를 PATH에 연결한다
const MAC_LINK =
  "sudo mkdir -p /usr/local/bin && sudo ln -sf /Applications/Agentree.app/Contents/MacOS/agentree /usr/local/bin/agentree";

function FileButton({ file, label }: { file: Download | null; label: string }) {
  return (
    <a className="btn primary file-btn" href={file?.url ?? RELEASES_URL}>
      <span>{label}</span>
      {file && (
        <span className="file-meta">
          {file.name} · {formatBytes(file.size)}
        </span>
      )}
    </a>
  );
}

function CopyLine({ text }: { text: string }) {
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
        {copied ? "복사됨" : "복사"}
      </button>
    </div>
  );
}

/** Windows / Linux / macOS 카드. 방문자 OS 카드는 감지한 뒤 강조한다(서버 렌더에는 강조 없음). */
export function DownloadCards({ release }: { release: LatestRelease | null }) {
  const [platform, setPlatform] = useState<Platform | null>(null);

  useEffect(() => {
    setPlatform(detectPlatform(navigator.userAgent, navigator.platform));
  }, []);

  const f = cardFiles(release);
  const mine = (p: Platform) => (platform === p ? " mine" : "");
  const badge = (p: Platform) => platform === p && <span className="badge">내 컴퓨터</span>;

  return (
    <>
      <div className="os-cards">
        <article className={`os-card${mine("windows")}`}>
          <header>
            <h3>Windows</h3>
            {badge("windows")}
          </header>
          <p className="os-note">64비트 Windows</p>
          <FileButton file={f.windows} label="설치 파일 받기" />
          <ol className="os-steps">
            <li>
              받은 파일을 실행합니다. 관리자 권한은 필요 없습니다. &quot;Windows의 PC 보호&quot; 창이 뜨면{" "}
              <b>추가 정보 → 실행</b>을 누르세요. 코드 서명 인증서가 없어서 뜨는 경고입니다.
            </li>
            <li>
              <b>터미널을 새로 열고</b> Claude Code를 쓰는 폴더에서 <code>agentree</code>를 실행합니다. 설치 전에 열어 둔
              터미널은 바뀐 PATH를 모릅니다.
            </li>
            <li>
              데스크톱 앱은 시작 메뉴의 <b>Agentree</b>로 켭니다.
            </li>
          </ol>
        </article>

        <article className={`os-card${mine("linux")}`}>
          <header>
            <h3>Linux</h3>
            {badge("linux")}
          </header>
          <p className="os-note">Debian·Ubuntu 계열, x86_64</p>
          <FileButton file={f.deb} label=".deb 받기" />
          <ol className="os-steps">
            <li>
              {f.deb ? (
                <>
                  파일을 받은 폴더에서 아래 명령으로 설치합니다.
                  <CopyLine text={KIND_INFO["linux-deb"].install(f.deb.name)} />
                </>
              ) : (
                <>
                  받은 .deb 파일이 있는 폴더에서 <code>sudo apt install ./파일이름.deb</code>로 설치합니다.
                </>
              )}
            </li>
            <li>
              Claude Code를 쓰는 폴더에서 <code>agentree</code>를 실행합니다.
            </li>
            <li>
              데스크톱 앱은 앱 메뉴의 <b>Agentree</b>로 켭니다.
            </li>
          </ol>
          {f.appImage && (
            <p className="os-alt">
              다른 배포판은 <a href={f.appImage.url}>AppImage</a>({formatBytes(f.appImage.size)})를 받아{" "}
              <code>chmod +x</code> 후 실행하세요. 앱만 들어 있고 <code>agentree</code> 명령은 없습니다.
            </p>
          )}
        </article>

        {f.mac ? (
          <article className={`os-card${mine("macos")}`}>
            <header>
              <h3>macOS</h3>
              {badge("macos")}
            </header>
            <p className="os-note">macOS 12.3 이상, Apple Silicon·Intel. 실험적 지원이라 문제가 있을 수 있습니다.</p>
            <FileButton file={f.mac} label=".dmg 받기" />
            <ol className="os-steps">
              <li>
                받은 파일을 열어 Agentree를 <b>Applications</b>로 끌어 넣습니다.
              </li>
              <li>
                Agentree를 한 번 엽니다. Apple 개발자 인증서로 서명하지 않아 처음에는 열리지 않습니다.{" "}
                <b>시스템 설정 → 개인정보 보호 및 보안 → 그래도 열기</b>를 누르세요.
              </li>
              <li>
                <code>agentree</code> 명령을 쓰려면 앱이 열린 뒤에 터미널에서 아래 명령으로 연결합니다.
                <CopyLine text={MAC_LINK} />
              </li>
            </ol>
          </article>
        ) : (
          <article className="os-card off">
            <header>
              <h3>macOS</h3>
            </header>
            <p className="os-note">아직 지원하지 않습니다.</p>
            <p className="os-alt">지금은 Windows와 Linux용 파일만 만들고 있습니다.</p>
          </article>
        )}
      </div>

      {f.cli.length > 0 ? (
        <details className="cli-only">
          <summary>터미널(TUI)만 쓰기</summary>
          <p>
            앱 없이 <code>agentree</code> 명령만 필요하면 압축 파일을 받아 풀고, 안의 실행 파일을 PATH에 있는 폴더에
            넣으세요. 이렇게 설치해도 TUI는 스스로 업데이트합니다.
            {f.mac && " macOS에서 처음 실행이 막히면 앱과 같이 시스템 설정에서 허용하세요."}
          </p>
          <ul>
            {f.cli.map((d) => (
              <li key={d.kind}>
                <a href={d.url}>{d.name}</a> · {formatBytes(d.size)}
              </li>
            ))}
          </ul>
        </details>
      ) : (
        <p className="os-alt">
          터미널(TUI)만 쓰려면 <a href={RELEASES_URL}>GitHub Releases</a>에서 압축 파일을 받으세요.
        </p>
      )}
    </>
  );
}
