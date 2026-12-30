# Agentree 플러그인: 가벼운 버전 (시제품)

Claude Code 안에서 `/agentree`로 세션과 서브에이전트 트리를 옆 패널에 간단히 보여줍니다. 데이터는 `agentree --rows`가 만들고, 화면은 플러그인이 Claude Code의 버튼과 글자로 그립니다. TUI를 그대로 띄우는 버전은 [`plugin`](../plugin)입니다.

- `/agentree`: 패널 열기/닫기
- `Tab`으로 버튼을 옮기고 `Enter`로 누릅니다. 방향키는 스크롤입니다. 전체 화면 레이아웃에서는 클릭해도 됩니다.
- **전체 보기 / 활성만 보기** 버튼으로 필터를 바꾸고, 하위 에이전트가 있는 줄을 누르면 접거나 폅니다.
- 상세 정보, 대화 보기, 검색, 알림은 없습니다.

## 개발

저장소 폴더에서 `./dev --plugin-light`(PowerShell은 `.\dev --plugin-light`)를 실행합니다. `claude plugin validate plugin-light`와 `claude plugin test plugin-light`로 확인합니다.
