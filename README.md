# Agentree

Claude Code 세션과 서브에이전트를 실시간 트리로 보여주는 도구.

## 설치

[Releases](https://github.com/LeeSangHyeok0731/Agentree/releases)에서 OS에 맞는 파일을 받는다. 데스크톱 앱과 터미널 명령 `agentree`가 함께 설치된다. macOS는 아직 지원하지 않는다.

| OS | 파일 | 설치 |
|---|---|---|
| Windows | `Agentree_<버전>_x64-setup.exe` | 실행. 관리자 권한 없이 `%LOCALAPPDATA%\Agentree`에 설치된다 |
| Linux (Debian/Ubuntu) | `Agentree_<버전>_amd64.deb` | `sudo apt install ./Agentree_<버전>_amd64.deb` |
| Linux (그 밖) | `Agentree_<버전>_amd64.AppImage` | `chmod +x` 후 실행 (앱만, CLI는 아래 압축 파일) |
| CLI만 | `agentree-<버전>-x86_64-{windows.zip,linux.tar.gz}` | 풀어서 PATH에 있는 폴더에 둔다 |

설치하면 다음이 준비된다.

- **Windows:** 시작 메뉴에 **Agentree** 바로가기가 생기고, `agentree` 명령이 사용자 PATH에 등록된다. 설치 뒤 **새로 연 터미널**에서 바로 쓸 수 있다. 제거는 "설정 → 앱"에서 하며, PATH에 넣은 항목도 함께 빠진다. 조용히 설치하려면 `/S`를 붙인다.
- **Linux (.deb):** 앱 메뉴에 Agentree가 생기고, `agentree` 명령이 `/usr/bin`에 설치된다.

코드 서명을 하지 않아서, Windows에서 처음 실행할 때 SmartScreen이 "알 수 없는 게시자" 경고를 띄울 수 있다. **추가 정보 → 실행**을 누르면 된다.

### 직접 빌드

```bash
cd desktop-ui
npm install              # 처음 한 번
npm run tauri build      # Windows: target/release/bundle/nsis/, Linux: bundle/deb/, bundle/appimage/
```

Linux에서는 Tauri가 쓰는 시스템 라이브러리가 먼저 필요하다: `libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`

### 릴리스 만들기

`crates/desktop/tauri.conf.json`의 `version`을 올리고 같은 버전의 태그를 push한다. GitHub Actions가 Windows와 Linux 설치 파일, CLI 압축 파일을 만들어 **초안** Release에 올린다. 확인한 뒤 Release 화면에서 공개한다.

```bash
git tag v0.1.0 && git push origin v0.1.0
```

## 터미널 화면 (TUI)

```bash
cargo run --release -p agentree-tui            # 현재 폴더의 세션을 터미널 화면으로
cargo run --release -p agentree-tui -- <폴더>   # 지정한 폴더
cargo run --release -p agentree-tui -- --all    # 전체 세션 보기로 시작 (기본은 실행 중인 것만)
cargo run --release -p agentree-tui -- --dump   # 트리를 텍스트로 한 번 출력
cargo run --release -p agentree-tui -- --events # 변경 이벤트를 JSON 줄로 계속 출력
```

조작: `↑↓` 이동, `←→` 접기/펼치기, `a` 전체/활성 전환, `v` 보기 전환, `q` 종료

보기 (`v`로 차례로 전환, 데스크톱 창은 헤더 버튼으로도):

- **트리:** 들여쓴 세션·서브에이전트 트리
- **타임라인:** 행마다 세션 시간 범위 안에서 실행한 구간을 막대로 그린다. 몇 개가 동시에 돌았는지, 어느 것이 오래 걸렸는지 보인다
- **요약:** 선택한 세션의 에이전트 수, 동시 실행 최대, 중첩 깊이, 모델별 수, 상태별 수를 트리 위에 보여준다

기호: `●` 실행 중, `✓` 완료, `○` 종료, `?` 부모 불명·알 수 없음

세션의 "실행 중"은 그 세션의 Claude Code 프로세스가 실제로 살아 있는지로 판단한다(`~/.claude/sessions`). 창을 닫으면 2초 안에 `○`로 바뀌고, 입력을 기다리며 쉬는 세션도 `●`로 남는다. 이 정보가 없는 예전 Claude Code에서는 마지막 기록이 5분 이내면 실행 중으로 본다.

## 데스크톱 창

TUI와 같은 텍스트 트리(`├─ ● [haiku] Explore — 설명`, 오른쪽에 경과 시간)를 작은 창(400×600)으로 띄운다. Tauri 2를 쓰며, 준비물은 Node 22 이상과 WebView2(Windows 11에는 기본 포함)다.

```bash
cd desktop-ui
npm install                              # 처음 한 번
npm run tauri dev                        # 개발 실행 (화면 수정 시 바로 반영)
npm run tauri -- build --no-bundle       # 설치 파일 없이 실행 파일만 → target/release/agentree-desktop.exe
npm run dev                              # Tauri 없이 브라우저에서 샘플 데이터로 미리보기 (?all: 전체 보기로 시작)
```

볼 폴더는 창 왼쪽 위의 📁 버튼이나 `o` 키로 고른다(Claude Code를 실행했던 폴더). 마지막에 연 폴더는 기억해서 다음 실행 때 다시 연다. 시작 폴더를 정하는 순서는 다음과 같다.

```bash
target/release/agentree-desktop.exe <폴더>   # 1. 인자
AGENTREE_DIR=<폴더> agentree-desktop.exe       # 2. 환경변수
agentree-desktop.exe                           # 3. 마지막에 연 폴더, 없으면 폴더 선택 안내
```

조작: `↑↓` 이동, `←→` 접기/펼치기, `a` 전체/활성 전환, `v` 보기 전환, `o` 폴더 선택, `t` 항상 위, `q` 닫기. 줄을 클릭하면 선택, 더블클릭하면 접기/펼치기. 기본은 실행 중인 노드만 보여준다.

폴더를 열지 못하면 아래 상태 표시줄에 이유가 빨간 글씨로 나온다. 마지막 폴더는 `%APPDATA%\dev.agentree.desktop\last_project.txt`에 저장된다.
