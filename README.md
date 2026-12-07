# Agentree

Claude Code 세션과 서브에이전트를 실시간 트리로 보여주는 도구. 서브에이전트가 생기고 끝나는 것, 그 안에서 또 띄운 서브에이전트까지 한눈에 볼 수 있다. 터미널 화면(TUI)과 작은 데스크톱 창 두 가지로 쓸 수 있다.

```
● [opus] 로그인 기능 추가                          12m 02s
├─ ● [haiku] Explore — 관련 파일 탐색              11m 02s
└─ ✓ [opus] Plan — 작업 순서 설계                   4m 00s
   ├─ ● [sonnet] general-purpose — 초안 작성
   └─ ✓ [sonnet] Explore — 예시 조사
```

> Anthropic이 만든 공식 도구가 아니다. Claude Code가 이 컴퓨터에 남기는 기록(`~/.claude`)을 읽기만 하며, 아무것도 바꾸거나 밖으로 보내지 않는다.

## 설치

[Releases](https://github.com/LeeSangHyeok0731/Agentree/releases)에서 OS에 맞는 파일을 받는다. 데스크톱 앱과 터미널 명령 `agentree`가 함께 설치된다. macOS는 아직 지원하지 않는다.

| OS | 파일 | 설치 |
|---|---|---|
| Windows | `Agentree_<버전>_x64-setup.exe` | 실행한다. 관리자 권한 없이 `%LOCALAPPDATA%\Agentree`에 설치된다 |
| Linux (Debian/Ubuntu) | `Agentree_<버전>_amd64.deb` | `sudo apt install ./Agentree_<버전>_amd64.deb` |
| Linux (그 밖) | `Agentree_<버전>_amd64.AppImage` | `chmod +x` 후 실행한다 (앱만 들어 있다. CLI는 아래 압축 파일) |
| CLI만 | `agentree-<버전>-x86_64-windows.zip` / `-linux.tar.gz` | 풀어서 PATH에 있는 폴더에 둔다 |

- **Windows:** 시작 메뉴에 **Agentree**가 생기고, `agentree` 명령이 사용자 PATH에 등록된다. **설치 뒤 새로 연 터미널**에서 쓸 수 있다. 이미 열려 있던 터미널(VS Code 안의 터미널 포함)은 바뀐 PATH를 모르므로 프로그램을 다시 켜야 한다. 제거는 "설정 → 앱"에서 하며, PATH 항목도 함께 빠진다.
- **Linux (.deb):** 앱 메뉴에 Agentree가 생기고, `agentree` 명령이 `/usr/bin`에 설치된다.

코드 서명을 하지 않아서, Windows에서 처음 실행할 때 SmartScreen이 "알 수 없는 게시자" 경고를 띄울 수 있다. **추가 정보 → 실행**을 누르면 된다.

## 사용법

Claude Code는 실행한 폴더별로 기록을 남긴다. 그래서 Agentree도 **Claude Code를 실행한 그 폴더**를 기준으로 세션을 보여준다.

### 터미널 (TUI)

```bash
cd ~/work/my-project     # Claude Code를 실행한 폴더
agentree                 # 이 폴더의 세션 (기본은 실행 중인 것만)
agentree --all           # 지난 세션까지 전체 보기로 시작
agentree <폴더>           # 다른 폴더
agentree --dump          # 트리를 텍스트로 한 번 출력하고 끝내기
agentree --events        # 변경 이벤트를 JSON 줄로 계속 출력
```

터미널을 둘로 나눠 한쪽에서 `claude`, 다른 쪽에서 `agentree`를 띄워 두면 서브에이전트가 생기고 끝나는 것이 실시간으로 보인다.

### 데스크톱 창

Agentree 앱을 실행하고, 창 왼쪽 위의 📁 버튼이나 `o` 키로 Claude Code를 실행한 폴더를 고른다. 마지막에 연 폴더는 기억해서 다음 실행 때 다시 연다. `t` 키(📌)로 다른 창보다 항상 위에 둘 수 있다.

### 조작

| 키 | 동작 |
|---|---|
| `↑` `↓` (`k` `j`) | 이동 |
| `←` `→` (`h` `l`) | 접기 / 펼치기 |
| `a` | 실행 중인 것만 / 전체 |
| `v` | 보기 전환: 트리 → 타임라인 → 요약 |
| `o` | 폴더 선택 (데스크톱) |
| `t` | 항상 위 (데스크톱) |
| `q` | 종료 |

데스크톱 창에서는 줄을 클릭하면 선택, 더블클릭하면 접기/펼치기다. 헤더 버튼으로도 보기와 필터를 바꿀 수 있다.

### 보기

- **트리:** 들여쓴 세션·서브에이전트 트리
- **타임라인:** 세션마다 첫 서브에이전트 시작부터 마지막 끝까지를 가로축으로 놓고, 각 서브에이전트가 실행한 구간을 막대로 그린다. 몇 개가 동시에 돌았는지, 어느 것이 오래 걸렸는지 보인다.
- **요약:** 선택한 세션의 서브에이전트 수, 동시 실행 최대, 중첩 깊이, 모델별 수, 상태별 수를 트리 위에 보여준다.

### 기호와 상태

`●` 실행 중, `✓` 완료, `○` 종료, `?` 알 수 없음·부모 불명

- **세션:** Claude Code 프로세스가 실제로 살아 있으면 `●`다(`~/.claude/sessions`로 확인). 창을 닫으면 2초 안에 `○`로 바뀌고, 입력을 기다리며 쉬는 세션도 `●`로 남는다. 이 정보가 없는 예전 Claude Code에서는 마지막 기록이 5분 이내면 `●`로 본다.
- **서브에이전트:** 결과가 돌아오거나 끝났다고 기록되면 `✓`, Esc로 중단됐거나 세션이 끝났으면 `○`다.

## 문제 해결

- **`agentree: command not found`:** 설치 전에 열린 터미널이다. 터미널(또는 VS Code 같은 그 터미널을 띄운 프로그램)을 새로 연다.
- **"세션이 없습니다":** 다른 폴더를 보고 있을 가능성이 높다. Claude Code를 하위 폴더에서 실행했다면 그 하위 폴더를 골라야 한다. 기본 화면은 실행 중인 세션만 보여주므로 `a`로 전체를 볼 수도 있다.
- **데스크톱 창에서 폴더를 열지 못할 때:** 아래 상태 표시줄에 이유가 빨간 글씨로 나온다.

## 개발

Rust(stable)와 Node 22 이상이 필요하다. Linux에서는 Tauri가 쓰는 시스템 라이브러리도 필요하다: `libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`

| 폴더 | 내용 |
|---|---|
| `crates/core` | 기록 읽기, 트리 구성, 실시간 감시, 통계 |
| `crates/tui` | 터미널 화면과 `agentree` 명령 |
| `crates/desktop` | Tauri 데스크톱 앱(Rust 쪽)과 설치 파일 설정 |
| `desktop-ui` | 데스크톱 앱 화면(TypeScript) |

```bash
cargo test --workspace                     # Rust 테스트
cargo run --release -p agentree-tui        # TUI 실행 (인자는 agentree와 같다: -- --all 등)

cd desktop-ui
npm install                                # 처음 한 번
npm test                                   # 화면 로직 테스트
npm run dev                                # 브라우저에서 샘플 데이터로 미리보기 (?all: 전체 보기로 시작)
npm run tauri dev                          # 데스크톱 앱 개발 실행
npm run tauri build                        # 설치 파일 (Windows: target/release/bundle/nsis/, Linux: bundle/deb/, bundle/appimage/)
npm run tauri -- build --no-bundle         # 설치 파일 없이 실행 파일만
```

데스크톱 앱이 시작할 때 여는 폴더는 인자 → 환경변수 `AGENTREE_DIR` → 마지막에 연 폴더 순으로 정한다. 마지막 폴더는 Windows는 `%APPDATA%\dev.agentree.desktop\last_project.txt`, Linux는 `~/.config/dev.agentree.desktop/last_project.txt`에 저장된다.

### 릴리스

`crates/desktop/tauri.conf.json`의 `version`을 올리고 같은 버전의 태그를 push한다. GitHub Actions가 Windows와 Linux 설치 파일, CLI 압축 파일을 만들어 **초안** Release에 올린다. 확인한 뒤 Release 화면에서 공개한다. 태그와 버전이 다르면 빌드가 멈춘다.

```bash
git tag v0.2.0 && git push origin v0.2.0
```
