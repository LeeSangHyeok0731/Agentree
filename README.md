# Agentree

Claude Code 세션과 서브에이전트를 실시간 트리로 보여주는 도구.

## 사용법

```bash
cargo run --release -p agentree-tui            # 현재 폴더의 세션을 터미널 화면으로
cargo run --release -p agentree-tui -- <폴더>   # 지정한 폴더
cargo run --release -p agentree-tui -- --all    # 전체 세션 보기로 시작 (기본은 실행 중인 것만)
cargo run --release -p agentree-tui -- --dump   # 트리를 텍스트로 한 번 출력
cargo run --release -p agentree-tui -- --events # 변경 이벤트를 JSON 줄로 계속 출력
```

조작: `↑↓` 이동, `←→` 접기/펼치기, `a` 전체/활성 전환, `q` 종료

기호: `●` 실행 중, `✓` 완료, `○` 종료, `?` 부모 불명·알 수 없음
