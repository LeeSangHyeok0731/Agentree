import Image from "next/image";
import { DownloadButton } from "../components/DownloadButton";
import { DownloadCards } from "../components/DownloadCards";
import { TreeDemo } from "../components/TreeDemo";
import { formatDate } from "../lib/format";
import { REPO_URL, RELEASES_URL, fetchLatestRelease } from "../lib/release";
import logo from "./logo.png";

const FEATURES = [
  {
    title: "실시간 트리",
    body: "세션, 서브에이전트, 그 안에서 다시 띄운 서브에이전트까지 생기고 끝나는 순간 바로 보입니다.",
  },
  {
    title: "정확한 실행 상태",
    body: "마지막 기록 시각이 아니라 Claude Code 프로세스가 실제로 살아 있는지로 실행 중을 판단합니다.",
  },
  {
    title: "세 가지 보기",
    body: "v 키로 트리, 타임라인(실행 구간 막대), 요약(세션 통계)을 오갑니다.",
  },
  {
    title: "대화와 활동",
    body: "노드마다 모델, 역할, 경과 시간, 쓴 도구·MCP·스킬·훅을 보고, Enter로 대화 내용을 엽니다.",
  },
];

const KEYS: [string, string][] = [
  ["↑ ↓", "이동"],
  ["← →", "접기 / 펼치기"],
  ["a", "실행 중인 것만 / 전체"],
  ["v", "트리 → 타임라인 → 요약"],
  ["Enter", "대화 보기"],
  ["c / u", "업데이트 확인 / 설치 (TUI)"],
  ["q", "종료"],
];

export default async function Home() {
  const release = await fetchLatestRelease();
  const notesUrl = release?.notesUrl ?? RELEASES_URL;

  return (
    <main>
      <header className="top">
        <a className="brand" href="#">
          <Image src={logo} alt="" width={28} height={28} />
          Agentree
        </a>
        <nav>
          <a href="#features">기능</a>
          <a href="#download">다운로드</a>
          <a href="#start">사용법</a>
          <a href={REPO_URL}>GitHub</a>
        </nav>
      </header>

      <section className="hero">
        <div className="hero-text">
          <h1>
            Claude Code의 서브에이전트를
            <br />
            실시간 트리로 봅니다
          </h1>
          <p className="lead">
            지금 몇 개가 돌고 있는지, 어떤 모델이 어떤 일을 맡았는지 한눈에 보입니다. 터미널 화면과 작은 데스크톱
            창, 두 가지로 쓸 수 있습니다.
          </p>
          <DownloadButton release={release} />
          {release?.publishedAt && (
            <p className="released">
              v{release.version} · {formatDate(release.publishedAt)} ·{" "}
              <a href={notesUrl}>릴리스 노트</a>
            </p>
          )}
        </div>
        <TreeDemo />
      </section>

      <section id="features" className="block">
        <h2>무엇을 보여주나요</h2>
        <div className="grid">
          {FEATURES.map((f) => (
            <div key={f.title} className="card">
              <h3>{f.title}</h3>
              <p>{f.body}</p>
            </div>
          ))}
        </div>
      </section>

      <section className="block">
        <h2>두 가지 화면</h2>
        <div className="grid two">
          <div className="card">
            <h3>터미널 (TUI)</h3>
            <p>Claude Code를 실행한 폴더에서 바로 띄웁니다. 터미널을 둘로 나눠 한쪽에 claude, 다른 쪽에 agentree를 두면 좋습니다.</p>
            <pre>
              <code>{`agentree           # 이 폴더의 실행 중인 세션
agentree --all     # 지난 세션까지 모두
agentree <폴더>    # 다른 폴더`}</code>
            </pre>
          </div>
          <div className="card">
            <h3>데스크톱 창</h3>
            <p>
              작은 창에 같은 트리를 띄웁니다. 📁 버튼이나 o 키로 폴더를 고르고, t 키로 항상 위에 둘 수 있습니다. 마지막 폴더는
              기억해 둡니다.
            </p>
          </div>
        </div>
      </section>

      <section id="download" className="block">
        <h2>다운로드</h2>
        <p>
          설치 파일 하나로 데스크톱 앱과 <code>agentree</code> 명령이 함께 설치됩니다. 앱과 TUI는 새 버전을 확인해 서명을
          검증한 뒤 업데이트합니다.
        </p>
        <DownloadCards release={release} />
      </section>

      <section id="start" className="block">
        <h2>빠른 시작</h2>
        <ol className="steps">
          <li>OS에 맞는 파일을 받아 설치합니다. Windows는 설치한 뒤 새로 연 터미널에서 agentree를 쓸 수 있습니다.</li>
          <li>Claude Code를 실행한 폴더로 이동합니다.</li>
          <li>
            <code>agentree</code>를 실행하거나 데스크톱 앱에서 그 폴더를 고릅니다.
          </li>
        </ol>
        <table className="keys">
          <tbody>
            {KEYS.map(([k, v]) => (
              <tr key={k}>
                <td>
                  <kbd>{k}</kbd>
                </td>
                <td>{v}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className="block">
        <h2>안전하게 만들었습니다</h2>
        <ul className="plain">
          <li>Claude Code가 이 컴퓨터에 남기는 기록(~/.claude)을 읽기만 합니다. 기록을 바꾸거나 외부로 보내지 않고, 인터넷에는 새 버전을 확인할 때만 GitHub에 접속합니다.</li>
          <li>업데이트 파일은 서명을 확인한 뒤에만 설치합니다.</li>
          <li>Anthropic이 만든 공식 도구가 아닙니다.</li>
        </ul>
      </section>

      <footer className="foot">
        <a href={REPO_URL}>GitHub 저장소</a>
        <a href={notesUrl}>릴리스 노트</a>
      </footer>
    </main>
  );
}
