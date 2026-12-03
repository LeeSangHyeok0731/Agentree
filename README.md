# Agentree

Claude Code 세션과 서브에이전트를 실시간 트리로 보여주는 도구.

## 터미널 화면 (TUI)

```bash
cargo run --release -p agentree-tui            # 현재 폴더의 세션을 터미널 화면으로
cargo run --release -p agentree-tui -- <폴더>   # 지정한 폴더
cargo run --release -p agentree-tui -- --all    # 전체 세션 보기로 시작 (기본은 실행 중인 것만)
cargo run --release -p agentree-tui -- --dump   # 트리를 텍스트로 한 번 출력
cargo run --release -p agentree-tui -- --events # 변경 이벤트를 JSON 줄로 계속 출력
```

조작: `↑↓` 이동, `←→` 접기/펼치기, `a` 전체/활성 전환, `q` 종료

기호: `●` 실행 중, `✓` 완료, `○` 종료, `?` 부모 불명·알 수 없음

## 데스크톱 창

위에서 아래로 갈라지는 그래픽 트리를 작은 창(400×600)으로 띄운다. Tauri 2를 쓰며, 준비물은 Node 22 이상과 WebView2(Windows 11에는 기본 포함)다.

```bash
cd desktop-ui
npm install                              # 처음 한 번
npm run tauri dev                        # 개발 실행 (화면 수정 시 바로 반영)
npm run tauri -- build --no-bundle       # 릴리스 빌드 → target/release/agentree-desktop.exe
npm run dev                              # Tauri 없이 브라우저에서 샘플 데이터로 미리보기 (?all: 전체 보기로 시작)
```

볼 폴더는 창 왼쪽 위의 📁 버튼이나 `o` 키로 고른다(Claude Code를 실행했던 폴더). 마지막에 연 폴더는 기억해서 다음 실행 때 다시 연다. 시작 폴더를 정하는 순서는 다음과 같다.

```bash
target/release/agentree-desktop.exe <폴더>   # 1. 인자
AGENTREE_DIR=<폴더> agentree-desktop.exe       # 2. 환경변수
agentree-desktop.exe                           # 3. 마지막에 연 폴더, 없으면 폴더 선택 안내
```

조작: `↑↓` 이동, `←→` 접기/펼치기, `a` 전체/활성 전환, `o` 폴더 선택, `t` 항상 위, `q` 닫기. 노드를 클릭하면 선택, 더블클릭하면 접기/펼치기. 기본은 실행 중인 노드만 보여준다.

폴더를 열지 못하면 아래 상태 표시줄에 이유가 빨간 글씨로 나온다. 마지막 폴더는 `%APPDATA%\dev.agentree.desktop\last_project.txt`에 저장된다.
