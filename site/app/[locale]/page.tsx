import Image from "next/image";
import { getTranslations, setRequestLocale } from "next-intl/server";
import type { ReactNode } from "react";
import { DownloadButton } from "../../components/DownloadButton";
import { DownloadCards } from "../../components/DownloadCards";
import { LanguageSelect } from "../../components/LanguageSelect";
import { Playground } from "../../components/Playground";
import { TreeDemo } from "../../components/TreeDemo";
import { rich } from "../../components/rich";
import { formatDate } from "../../lib/format";
import type { Locale } from "../../lib/locale";
import { REPO_URL, RELEASES_URL, cardFiles, latestRelease } from "../../lib/release";
import logo from "../logo.png";

/** Claude Code에 입력하는 플러그인 설치 명령 */
const PLUGIN_INSTALL = "/plugin install agentree --marketplace LeeSangHyeok0731/Agentree";

/** 자주 묻는 질문. mac: 최신 Release에 macOS 파일이 있는지 */
async function faq(mac: boolean): Promise<{ q: ReactNode; a: ReactNode[] }[]> {
  const t = await getTranslations("faq");
  const tags = { ...rich, mac: mac ? "yes" : "no" };
  return [
    { q: t("mac.q"), a: [mac ? t.rich("mac.a", tags) : t("mac.none")] },
    { q: t("smartscreen.q"), a: [t.rich("smartscreen.a", tags)] },
    { q: t.rich("path.q", tags), a: [t.rich("path.a", tags)] },
    { q: t("empty.q"), a: [t.rich("empty.a", tags)] },
    { q: t("running.q"), a: [t.rich("running.a", tags)] },
    { q: t("plugin.q"), a: [t.rich("plugin.a", tags), t.rich("plugin.keys", tags), t.rich("plugin.above", tags)] },
    { q: t("privacy.q"), a: [t.rich("privacy.a", tags)] },
    { q: t("language.q"), a: [t.rich("language.a", tags), t("language.first"), t.rich("language.once", tags)] },
    {
      q: t("update.q"),
      a: [t.rich("update.a", tags), ...(mac ? [t.rich("update.macos", tags)] : []), t.rich("update.manual", tags)],
    },
    { q: t("remove.q"), a: [t.rich("remove.a", tags)] },
  ];
}

export default async function Home({ params }: { params: Promise<{ locale: string }> }) {
  const locale = (await params).locale as Locale;
  setRequestLocale(locale);
  const t = await getTranslations();
  const release = await latestRelease();
  const notesUrl = release?.notesUrl ?? RELEASES_URL;
  const mac = cardFiles(release).mac !== null;
  const tags = { ...rich, mac: mac ? "yes" : "no" };
  const questions = await faq(mac);

  return (
    <main>
      <header className="top">
        <a className="brand" href="#">
          <Image src={logo} alt="" width={28} height={28} />
          Agentree
        </a>
        <nav>
          <a href="#use">{t("nav.use")}</a>
          <a href="#try">{t("nav.try")}</a>
          <a href="#faq">{t("nav.faq")}</a>
          <a href="#download">{t("nav.download")}</a>
          <a href={REPO_URL}>GitHub</a>
        </nav>
        <LanguageSelect />
      </header>

      <section className="hero">
        <div className="hero-text">
          <h1>{t("hero.title")}</h1>
          <p className="lead">{t("hero.lead")}</p>
          <p className="sub">{t.rich("hero.sub", tags)}</p>
          <DownloadButton release={release} />
        </div>
        <TreeDemo />
      </section>

      <section id="use" className="block">
        <h2>{t("scenes.title")}</h2>
        <div className="scenes">
          <article className="scene">
            <div className="mock mock-split" aria-hidden="true">
              <div>
                <span className="dim">~/work/my-app</span>
                {`\n> ${t("scenes.prompt")}\n\n`}
                <span className="dim">{`  ${t("scenes.working")}`}</span>
              </div>
              <div>
                <span className="ok">●</span> <span className="model opus">[opus]</span>
                {t("scenes.login")}
                {"\n"}
                <span className="dim">├─ </span>
                <span className="ok">●</span> <span className="model haiku">[haiku]</span>Explore{"\n"}
                <span className="dim">└─ </span>
                <span className="ok">●</span> <span className="model opus">[opus]</span>Plan
              </div>
            </div>
            <h3>{t("scenes.side")}</h3>
            <p>{t.rich("scenes.sideText", tags)}</p>
          </article>

          <article className="scene">
            <div className="mock mock-split mock-plugin" aria-hidden="true">
              <div>
                <span className="dim">Claude Code</span>
                {"\n> /agentree\n\n"}
                <span className="dim">{`  ${t("scenes.working")}`}</span>
              </div>
              <div>
                <span className="dim">Agentree</span>
                {"\n"}
                <span className="ok">●</span> {t("scenes.login")}
                {"\n"}
                <span className="dim">├─ </span>
                <span className="ok">●</span> Explore{"\n"}
                <span className="dim">└─ </span>
                <span className="ok">●</span> Plan
              </div>
            </div>
            <h3>{t("scenes.plugin")}</h3>
            <p>{t.rich("scenes.pluginText", tags)}</p>
            <pre className="install">{PLUGIN_INSTALL}</pre>
          </article>

          <article className="scene">
            <div className="mock mock-desk" aria-hidden="true">
              <div className="lines">
                <span style={{ width: "62%" }} />
                <span style={{ width: "80%" }} />
                <span style={{ width: "45%" }} />
                <span style={{ width: "70%" }} />
                <span style={{ width: "55%" }} />
              </div>
              <div className="float">
                <span className="ok">●</span> {t("scenes.login")}
                {"\n"}
                <span className="dim">├─ </span>
                <span className="ok">●</span> Explore{"\n"}
                <span className="dim">└─ </span>
                <span className="ok">●</span> Plan
              </div>
            </div>
            <h3>{t("scenes.small")}</h3>
            <p>{t.rich("scenes.smallText", tags)}</p>
          </article>

          <article className="scene">
            <div className="mock mock-tl" aria-hidden="true">
              <div>
                <span className="name">Explore</span>
                <i style={{ marginLeft: "0%", width: "36%", background: "var(--haiku)" }} />
              </div>
              <div>
                <span className="name">Plan</span>
                <i style={{ marginLeft: "10%", width: "88%", background: "var(--opus)" }} />
              </div>
              <div>
                <span className="name">{`  ${t("scenes.draft")}`}</span>
                <i style={{ marginLeft: "22%", width: "50%", background: "var(--sonnet)" }} />
              </div>
              <div>
                <span className="name">{`  ${t("scenes.example")}`}</span>
                <i style={{ marginLeft: "32%", width: "24%", background: "var(--sonnet)" }} />
              </div>
              <span className="talk">{t("scenes.talk")}</span>
            </div>
            <h3>{t("scenes.after")}</h3>
            <p>{t.rich("scenes.afterText", tags)}</p>
          </article>
        </div>
      </section>

      <section className="block">
        <h2>{t("row.title")}</h2>
        <div className="anatomy" aria-label={t("row.label")}>
          <span className="dim">└─</span>
          <span className="part">
            <span className="ok">●</span>
            <small>{t("row.status")}</small>
          </span>
          <span className="part">
            <span className="model sonnet">[sonnet]</span>
            <small>{t("row.model")}</small>
          </span>
          <span className="part grow">
            <span>general-purpose — {t("sample.draft")}</span>
            <small>{t("row.task")}</small>
          </span>
          <span className="part">
            <span>2m 15s</span>
            <small>{t("row.elapsed")}</small>
          </span>
        </div>
        <div className="facts">
          <div className="card">
            <h3>{t("row.marks")}</h3>
            <ul className="marks">
              <li>
                <b>●</b>
                {t("term.running")}
              </li>
              <li>
                <b>✓</b>
                {t("row.done")}
              </li>
              <li>
                <b>○</b>
                {t("row.ended")}
              </li>
              <li>
                <b>?</b>
                {t("row.unknown")}
              </li>
            </ul>
          </div>
          <div className="card">
            <h3>{t("row.detail")}</h3>
            <p>{t.rich("row.detailText", tags)}</p>
          </div>
          <div className="card">
            <h3>{t("row.talk")}</h3>
            <p>{t.rich("row.talkText", tags)}</p>
          </div>
        </div>
      </section>

      <section id="download" className="block">
        <h2>{t("download.title")}</h2>
        <p className="release-line">
          {release ? (
            <>
              {t("download.latest", { version: release.version })}
              {release.publishedAt && <> · {formatDate(release.publishedAt, locale)}</>} · <a href={notesUrl}>{t("download.notes")}</a>
            </>
          ) : (
            t.rich("download.failed", tags)
          )}
        </p>
        <DownloadCards release={release} />
        <p className="update-note">{t("download.updates")}</p>
      </section>

      <section id="try" className="block">
        <h2>{t("play.title")}</h2>
        <p>{t("play.intro")}</p>
        <Playground />
      </section>

      <section id="faq" className="block">
        <h2>{t("faq.title")}</h2>
        <div className="faq">
          {questions.map(({ q, a }, i) => (
            <details key={i}>
              <summary>{q}</summary>
              {a.map((text, j) => (
                <p key={j}>{text}</p>
              ))}
            </details>
          ))}
        </div>
      </section>

      <footer className="foot">
        <span>{t("footer.official")}</span>
        <a href={REPO_URL}>GitHub</a>
        <a href={notesUrl}>{t("footer.notes")}</a>
      </footer>
    </main>
  );
}
