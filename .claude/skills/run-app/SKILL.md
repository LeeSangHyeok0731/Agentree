---
name: run-app
description: Agentree의 TUI, 데스크톱 앱, 사이트, Claude Code 플러그인을 띄워 바뀐 동작을 실제로 확인할 때 사용. "실행해줘", "화면 확인해줘" 요청이나 테스트만으로 부족할 때.
---

# 실행

| 볼 것 | 방법 |
|---|---|
| 트리와 상태 | `cargo run -p agentree-tui -- --dump`. 화면을 띄우지 않고 글로 출력하므로 먼저 써 본다 |
| 데스크톱 화면 | `npm run dev --prefix desktop-ui`를 백그라운드로 띄우고 브라우저로 연다. 샘플 데이터로 보이며, 주소 뒤에 `?all`을 붙이면 전체 보기 |
| 데스크톱 앱 | `./dev --app`을 백그라운드로 |
| 사이트 | `./dev --website`를 백그라운드로 (http://localhost:3000/) |
| TUI 화면 | `./dev --tui` |
| 플러그인 | `./dev --plugin-tui`, `./dev --plugin-light` |

- `agentree`에는 `--help`가 없다. 모르는 옵션을 주면 TUI가 떠서 명령이 끝나지 않으니, Claude는 `--dump`나 `--version`만 쓴다.
- TUI 화면과 플러그인은 터미널을 다 쓰므로 Claude가 띄우지 않는다. 사용자에게 다른 터미널에서 칠 명령과 볼 것을 알려 준다.
- `desktop-ui`나 `site`에 `node_modules`가 없으면 그 폴더에서 `npm ci`를 먼저 한다.
- 내가 띄운 것만 끝낸다. 사용자가 켜 둔 `agentree`나 `claude`는 건드리지 않는다.
- 끝나면 직접 본 것과 보지 못한 것을 나눠 알린다.
