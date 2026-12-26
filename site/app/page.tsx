import Image from "next/image";
import type { ReactNode } from "react";
import { DownloadButton } from "../components/DownloadButton";
import { DownloadCards } from "../components/DownloadCards";
import { Playground } from "../components/Playground";
import { TreeDemo } from "../components/TreeDemo";
import { formatDate } from "../lib/format";
import { REPO_URL, RELEASES_URL, cardFiles, fetchLatestRelease } from "../lib/release";
import logo from "./logo.png";

// mac: 최신 Release에 macOS 파일이 있는지
const faq = (mac: boolean): { q: ReactNode; a: ReactNode }[] => [
  {
    q: "macOS에서도 쓸 수 있나요?",
    a: mac ? (
      <p>
        macOS 12.3 이상에서 실험적으로 지원합니다. Apple 개발자 인증서로 서명하지 않아 처음 한 번은{" "}
        <b>시스템 설정 → 개인정보 보호 및 보안 → 그래도 열기</b>로 허용해야 합니다. 설치 방법은{" "}
        <a href="#download">다운로드</a>에 있습니다.
      </p>
    ) : (
      <p>아직은 안 됩니다. 지금은 Windows와 Linux(x86_64)용 파일만 만들고 있습니다.</p>
    ),
  },
  {
    q: "설치할 때 'Windows의 PC 보호' 창이 떠요.",
    a: (
      <p>
        코드 서명 인증서를 쓰지 않아서 Windows SmartScreen이 띄우는 경고입니다. <b>추가 정보 → 실행</b>을 누르면 설치가
        진행됩니다. 설치한 뒤 받는 업데이트 파일은 Agentree가 따로 서명을 확인합니다.
      </p>
    ),
  },
  {
    q: (
      <>
        <code>agentree: command not found</code>가 나와요.
      </>
    ),
    a: (
      <p>
        설치하기 전에 열어 둔 터미널이라 바뀐 PATH를 모르는 경우입니다. 터미널을 새로 여세요. VS Code처럼 터미널을 품은
        프로그램이라면 그 프로그램을 다시 켜야 합니다.
        {mac && (
          <>
            {" "}
            macOS에서는 <a href="#download">다운로드</a>의 명령으로 <code>agentree</code>를 연결해야 합니다.
          </>
        )}
      </p>
    ),
  },
  {
    q: "'세션이 없습니다'만 보여요.",
    a: (
      <p>
        Agentree는 Claude Code를 실행한 바로 그 폴더를 기준으로 세션을 찾습니다. 하위 폴더에서 Claude Code를 실행했다면 그
        하위 폴더를 고르세요. 기본 화면은 실행 중인 세션만 보여주므로 <kbd>a</kbd>를 눌러 지난 세션까지 볼 수도 있습니다.
      </p>
    ),
  },
  {
    q: "실행 중인지는 어떻게 판단하나요?",
    a: (
      <p>
        세션은 Claude Code가 <code>~/.claude/sessions</code>에 남기는 정보로 그 프로세스가 아직 살아 있는지 확인합니다.
        그래서 입력을 기다리며 쉬는 세션도 ●로 남고, Claude Code를 닫으면 2초 안에 ○로 바뀝니다. 서브에이전트는 결과가
        돌아오면 ✓, Esc로 멈췄거나 세션이 끝나면 ○입니다.
      </p>
    ),
  },
  {
    q: "대화 내용이 밖으로 나가나요?",
    a: (
      <p>
        아니요. Agentree는 Claude Code가 이 컴퓨터에 남기는 <code>~/.claude</code> 아래 기록을 읽기만 하고, 바꾸거나 어디로
        보내지 않습니다. 인터넷에는 GitHub에서 새 버전을 확인하고 내려받을 때, 그리고 상세 패널에 보이는 PR의 제목을 읽을 때만
        접속합니다. PR 제목은 이 컴퓨터에 로그인된 GitHub CLI(<code>gh</code>)로 읽으며, 이때 보내는 것은 PR 주소뿐입니다.
      </p>
    ),
  },
  {
    q: "업데이트는 어떻게 되나요? 끌 수 있나요?",
    a: (
      <>
        <p>
          데스크톱 앱은 켤 때, TUI는 켜져 있는 동안 6시간마다 새 버전을 확인합니다. 새 버전이 있으면 앱은 창 위쪽에 막대를,
          TUI는 아래 줄에 알림을 띄웁니다. 막대를 누르거나 TUI에서 <kbd>u</kbd>를 누르면 서명을 확인한 파일로 바꾼 뒤 다시
          켜집니다. 바로 확인하려면 앱의 ⟳ 버튼이나 TUI의 <kbd>c</kbd>를 누르세요.
        </p>
        {mac && (
          <p>
            macOS에서 앱에 든 <code>agentree</code>를 링크로 실행하면 TUI는 알림만 띄웁니다. 앱을 업데이트하면 함께
            바뀝니다. macOS의 앱 업데이트는 아직 실제로 확인하지 못했으니, 안 되면 새 .dmg를 받아 앱을 바꿔 주세요.
          </p>
        )}
        <p>
          .deb로 설치했다면 자동으로 바뀌지 않으니 새 .deb를 받아 다시 설치하세요. 확인을 끄려면 환경 변수{" "}
          <code>AGENTREE_NO_UPDATE=1</code>을 설정합니다. 0.2.0 이하를 쓰고 있다면 한 번은 새 버전을 직접 설치해야 합니다.
        </p>
      </>
    ),
  },
  {
    q: "지우려면 어떻게 하나요?",
    a: (
      <p>
        Windows는 <b>설정 → 앱</b>에서 Agentree를 제거합니다. PATH에 넣은 항목도 함께 지워집니다. .deb로 설치했다면{" "}
        <code>sudo apt remove agentree</code>, AppImage와 CLI 압축 파일은 파일을 지우면 됩니다.
        {mac && (
          <>
            {" "}
            macOS는 Applications에서 Agentree.app을 지우고, 명령을 연결했다면{" "}
            <code>sudo rm /usr/local/bin/agentree</code>를 실행합니다.
          </>
        )}
      </p>
    ),
  },
];

export default async function Home() {
  const release = await fetchLatestRelease();
  const notesUrl = release?.notesUrl ?? RELEASES_URL;
  const mac = cardFiles(release).mac !== null;

  return (
    <main>
      <header className="top">
        <a className="brand" href="#">
          <Image src={logo} alt="" width={28} height={28} />
          Agentree
        </a>
        <nav>
          <a href="#use">쓰는 법</a>
          <a href="#try">해 보기</a>
          <a href="#faq">질문</a>
          <a href="#download">다운로드</a>
          <a href={REPO_URL}>GitHub</a>
        </nav>
      </header>

      <section className="hero">
        <div className="hero-text">
          <h1>
            Claude Code가 띄운
            <br />
            서브에이전트를 트리로 봅니다
          </h1>
          <p className="lead">
            Claude Code는 큰 일을 나눠 서브에이전트에게 맡기고, 서브에이전트가 또 서브에이전트를 띄우기도 합니다. 터미널만
            봐서는 지금 몇 개가 돌고 있는지, 어느 것이 4분째 안 끝나는지 알기 어렵습니다. Agentree는 Claude Code가 남기는
            기록을 읽어 그 구조를 실시간 트리로 그립니다.
          </p>
          <p className="sub">
            터미널용 <code>agentree</code> 명령과 작은 데스크톱 앱이 함께 설치됩니다.{" "}
            {mac ? "Windows와 Linux, macOS(실험적)를 지원합니다. macOS는 명령을 따로 연결합니다." : "Windows와 Linux를 지원합니다."}
          </p>
          <DownloadButton release={release} />
        </div>
        <TreeDemo />
      </section>

      <section id="use" className="block">
        <h2>이렇게 씁니다</h2>
        <div className="scenes">
          <article className="scene">
            <div className="mock mock-split" aria-hidden="true">
              <div>
                <span className="dim">~/work/my-app</span>
                {"\n> 로그인 기능 추가해 줘\n\n"}
                <span className="dim">  …작업 중</span>
              </div>
              <div>
                <span className="ok">●</span> <span className="model opus">[opus]</span>로그인 기능{"\n"}
                <span className="dim">├─ </span>
                <span className="ok">●</span> <span className="model haiku">[haiku]</span>Explore{"\n"}
                <span className="dim">└─ </span>
                <span className="ok">●</span> <span className="model opus">[opus]</span>Plan
              </div>
            </div>
            <h3>claude 옆에 띄워 두기</h3>
            <p>
              터미널을 둘로 나눠 한쪽에서 <code>claude</code>로 일을 시키고, 다른 쪽에 <code>agentree</code>를 띄워 둡니다.
              Claude가 서브에이전트를 띄우면 그만큼 줄이 생기고, 하나씩 끝날 때마다 ●가 ✓로 바뀝니다.
            </p>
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
                <span className="ok">●</span> 로그인 기능{"\n"}
                <span className="dim">├─ </span>
                <span className="ok">●</span> Explore{"\n"}
                <span className="dim">└─ </span>
                <span className="ok">●</span> Plan
              </div>
            </div>
            <h3>다른 일 하면서 작은 창으로 보기</h3>
            <p>
              긴 작업을 맡겨 두고 에디터나 브라우저로 넘어갈 때는 데스크톱 앱이 편합니다. <kbd>t</kbd>를 누르면 제목 표시줄 없는
              작은 창으로 바뀌어 항상 위에 떠 있습니다. 실행 중인 세션과 서브에이전트만 보이고 끝난 것은 사라지니, 화면
              구석에 두고 줄이 남아 있는지만 보면 됩니다.
            </p>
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
                <span className="name">  초안</span>
                <i style={{ marginLeft: "22%", width: "50%", background: "var(--sonnet)" }} />
              </div>
              <div>
                <span className="name">  예시</span>
                <i style={{ marginLeft: "32%", width: "24%", background: "var(--sonnet)" }} />
              </div>
              <span className="talk">Enter → 받은 지시 · 답 · 도구 호출</span>
            </div>
            <h3>끝나고 돌아보기</h3>
            <p>
              작업이 끝나면 <kbd>v</kbd>로 타임라인을 엽니다. Claude Code를 이미 닫았다면 <kbd>a</kbd>로 지난 세션까지 보이게 한 뒤 엽니다. 몇 개가 동시에 돌았는지, 어느 에이전트가 오래 걸렸는지 막대
              길이로 보입니다. 궁금한 줄에서 <kbd>Enter</kbd>를 누르면 그 에이전트가 받은 지시와 답, 도구 호출을 순서대로
              읽을 수 있습니다.
            </p>
          </article>
        </div>
      </section>

      <section className="block">
        <h2>줄마다 보이는 것</h2>
        <div className="anatomy" aria-label="한 줄의 구성: 상태, 모델, 에이전트 종류와 맡은 일, 경과 시간">
          <span className="dim">└─</span>
          <span className="part">
            <span className="ok">●</span>
            <small>상태</small>
          </span>
          <span className="part">
            <span className="model sonnet">[sonnet]</span>
            <small>모델</small>
          </span>
          <span className="part grow">
            <span>general-purpose — 초안 작성</span>
            <small>에이전트 종류 — 맡은 일</small>
          </span>
          <span className="part">
            <span>2m 15s</span>
            <small>경과 시간</small>
          </span>
        </div>
        <div className="facts">
          <div className="card">
            <h3>상태 기호</h3>
            <ul className="marks">
              <li>
                <b>●</b>실행 중
              </li>
              <li>
                <b>✓</b>완료. 결과가 돌아왔습니다.
              </li>
              <li>
                <b>○</b>종료. 서브에이전트는 Esc로 멈췄거나 세션이 끝난 것, 세션은 Claude Code를 닫은 것입니다.
              </li>
              <li>
                <b>?</b>알 수 없음, 또는 부모를 찾지 못함
              </li>
            </ul>
          </div>
          <div className="card">
            <h3>상세 패널</h3>
            <p>
              고른 줄의 모델, 상태, 시간과 함께 무엇을 썼는지 보여줍니다. <code>Bash</code>·<code>Read</code> 같은 도구별 호출
              횟수, MCP 서버별로 부른 도구, 부른 스킬, 훅 실행과 실패·차단 횟수까지 나옵니다.
              세션에서 만든 PR은 제목으로 보여주고, 누르면(터미널은 <kbd>Ctrl</kbd>+클릭) 브라우저로 엽니다.
            </p>
          </div>
          <div className="card">
            <h3>대화</h3>
            <p>
              <kbd>Enter</kbd>를 누르면 그 세션이나 서브에이전트의 대화를 처음부터 봅니다. 받은 지시, Claude의 답, 도구 호출과
              결과, 실패한 훅, 중단이 차례로 나옵니다. 긴 도구 결과는 앞부분만 보여줍니다.
            </p>
          </div>
        </div>
      </section>

      <section id="download" className="block">
        <h2>다운로드</h2>
        <p className="release-line">
          {release ? (
            <>
              최신 버전 v{release.version}
              {release.publishedAt && <> · {formatDate(release.publishedAt)}</>} · <a href={notesUrl}>바뀐 점 보기</a>
            </>
          ) : (
            <>
              최신 버전 정보를 불러오지 못했습니다. 버튼은 <a href={RELEASES_URL}>GitHub Releases</a>로 연결됩니다.
            </>
          )}
        </p>
        <DownloadCards release={release} />
        <p className="update-note">
          설치한 뒤에는 앱과 TUI가 새 버전을 알려 줍니다. 업데이트 파일은 서명을 확인한 다음에만 설치합니다. .deb로 설치했다면 새 .deb를 직접 받아 설치하세요.
        </p>
      </section>

      <section id="try" className="block">
        <h2>직접 해 보기</h2>
        <p>
          아래 화면은 실제 TUI와 같은 키로 움직입니다. 화면을 클릭한 뒤 화살표로 줄을 고르고, Enter로 그 에이전트의 대화를
          열어 보세요. 오른쪽 표의 키를 눌러도 됩니다. 줄을 클릭하면 고르고, 더블클릭하면 접히거나 펼쳐집니다(데스크톱 앱도
          같습니다).
        </p>
        <Playground />
      </section>

      <section id="faq" className="block">
        <h2>자주 묻는 질문</h2>
        <div className="faq">
          {faq(mac).map(({ q, a }, i) => (
            <details key={i}>
              <summary>{q}</summary>
              {a}
            </details>
          ))}
        </div>
      </section>

      <footer className="foot">
        <span>Agentree는 Anthropic이 만든 공식 도구가 아닙니다.</span>
        <a href={REPO_URL}>GitHub</a>
        <a href={notesUrl}>릴리스 노트</a>
      </footer>
    </main>
  );
}
