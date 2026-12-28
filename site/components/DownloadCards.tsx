"use client";

import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";
import { formatBytes } from "../lib/format";
import { detectPlatform, type Platform } from "../lib/platform";
import { RELEASES_URL, cardFiles, debInstall, type Download, type LatestRelease } from "../lib/release";
import { rich } from "./rich";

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

/** Windows / Linux / macOS 카드. 방문자 OS 카드는 감지한 뒤 강조한다(서버 렌더에는 강조 없음). */
export function DownloadCards({ release }: { release: LatestRelease | null }) {
  const t = useTranslations("download");
  const [platform, setPlatform] = useState<Platform | null>(null);

  useEffect(() => {
    setPlatform(detectPlatform(navigator.userAgent, navigator.platform));
  }, []);

  const f = cardFiles(release);
  const mine = (p: Platform) => (platform === p ? " mine" : "");
  const badge = (p: Platform) => platform === p && <span className="badge">{t("mine")}</span>;

  return (
    <>
      <div className="os-cards">
        <article className={`os-card${mine("windows")}`}>
          <header>
            <h3>Windows</h3>
            {badge("windows")}
          </header>
          <p className="os-note">{t("windowsNote")}</p>
          <FileButton file={f.windows} label={t("windowsButton")} />
          <ol className="os-steps">
            <li>{t.rich("windowsRun", rich)}</li>
            <li>{t.rich("windowsTerminal", rich)}</li>
            <li>{t.rich("windowsApp", rich)}</li>
          </ol>
        </article>

        <article className={`os-card${mine("linux")}`}>
          <header>
            <h3>Linux</h3>
            {badge("linux")}
          </header>
          <p className="os-note">{t("linuxNote")}</p>
          <FileButton file={f.deb} label={t("linuxButton")} />
          <ol className="os-steps">
            <li>
              {f.deb ? (
                <>
                  {t("linuxInstall")}
                  <CopyLine text={debInstall(f.deb.name)} />
                </>
              ) : (
                t.rich("linuxInstallAny", rich)
              )}
            </li>
            <li>{t.rich("linuxTerminal", rich)}</li>
            <li>{t.rich("linuxApp", rich)}</li>
          </ol>
          {f.appImage && (
            <p className="os-alt">
              {t.rich("linuxOther", {
                ...rich,
                size: formatBytes(f.appImage.size),
                file: (c) => <a href={f.appImage?.url}>{c}</a>,
              })}
            </p>
          )}
        </article>

        {f.mac ? (
          <article className={`os-card${mine("macos")}`}>
            <header>
              <h3>macOS</h3>
              {badge("macos")}
            </header>
            <p className="os-note">{t("macNote")}</p>
            <FileButton file={f.mac} label={t("macButton")} />
            <ol className="os-steps">
              <li>{t.rich("macDrag", rich)}</li>
              <li>{t.rich("macOpen", rich)}</li>
              <li>
                {t.rich("macTerminal", rich)}
                <CopyLine text={MAC_LINK} />
              </li>
            </ol>
          </article>
        ) : (
          <article className="os-card off">
            <header>
              <h3>macOS</h3>
            </header>
            <p className="os-note">{t("macNone")}</p>
            <p className="os-alt">{t("macNoneText")}</p>
          </article>
        )}
      </div>

      {f.cli.length > 0 ? (
        <details className="cli-only">
          <summary>{t("cli")}</summary>
          <p>{t.rich("cliText", { ...rich, mac: f.mac ? "yes" : "no" })}</p>
          <ul>
            {f.cli.map((d) => (
              <li key={d.kind}>
                <a href={d.url}>{d.name}</a> · {formatBytes(d.size)}
              </li>
            ))}
          </ul>
        </details>
      ) : (
        <p className="os-alt">{t.rich("cliNone", rich)}</p>
      )}
    </>
  );
}
