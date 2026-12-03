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

```bash
target/release/agentree-desktop.exe <폴더>   # 지정한 폴더의 세션
AGENTREE_DIR=<폴더> agentree-desktop.exe       # 환경변수로 지정 (없으면 현재 폴더)
```

조작: `↑↓` 이동, `←→` 접기/펼치기, `a` 전체/활성 전환, `t` 항상 위, `q` 닫기. 노드를 클릭하면 선택, 더블클릭하면 접기/펼치기. 기본은 실행 중인 노드만 보여준다.

릴리스 빌드는 콘솔 창이 없어서, 폴더를 찾지 못하는 등 시작 오류가 나면 창 없이 바로 종료된다. 이때는 TUI(`agentree --dump <폴더>`)로 같은 폴더를 열어 오류 메시지를 확인한다.
