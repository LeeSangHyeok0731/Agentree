# Agentree 플러그인

Claude Code 안에서 `/agentree`로 Agentree TUI를 옆 패널에 띄웁니다. 화면과 조작은 모두 `agentree --embed`가 맡고, 플러그인은 화면과 키만 전달합니다.

- `agentree`가 없으면 Windows에서는 패널의 **설치** 단추로 받아 설치합니다. 안내 문구는 한국어와 영어입니다.
- `/agentree`: 패널 열기/닫기. 전체 화면 레이아웃(`/tui fullscreen`)에서 폭이 110칸 이상이면 옆에, 아니면 프롬프트 위에 열립니다.
- 패널 왼쪽 위의 화살표를 클릭하면 접히고, 프롬프트 위에 남은 `◂ Agentree`나 `▴ Agentree`를 클릭하면 펼쳐집니다. 접혀 있는 동안에도 `agentree`는 켜져 있습니다.
- `/agentree full`: 창 전체로 열기
- 패널이 키보드를 가진 동안 TUI 단축키를 그대로 씁니다. 닫기는 `q`, 프롬프트로 돌아가기는 `Esc`입니다.
- `Esc`가 TUI까지 가지 않으므로, 대화에서 찾기를 끝낼 때는 `Enter`를 누른 뒤 `q`를 누릅니다.
- 글자 단축키는 영문 입력 상태에서만 됩니다. 한글 상태면 패널 오른쪽 위에 알림이 뜹니다. 패널을 클릭하지 않고 한글을 치면 글자가 프롬프트로 갈 수 있습니다.
- 새 버전이 나오면 패널 아래에 알림이 뜨고, `u`를 누르면 업데이트한 뒤 패널이 새 버전으로 바뀝니다(`agentree` 0.19.0부터).
- 플러그인 자체의 새 버전은 켤 때와 6시간마다 GitHub에서 확인합니다. 플러그인이 쓰는 파일이 바뀌었을 때만 패널 아래에 알리고, 클릭하거나 `/agentree update`를 입력하면 업데이트합니다. `AGENTREE_NO_UPDATE`나 Claude Code의 자동 업데이트를 끄는 환경 변수가 있으면 확인하지 않습니다.

## 개발

저장소 폴더에서 `./dev --plugin-tui`(PowerShell은 `.\dev --plugin-tui`)를 실행하면 `agentree`를 빌드하고 이 플러그인으로 Claude Code를 엽니다. 가벼운 버전은 `--plugin-light`입니다.

`claude plugin validate plugin`과 `claude plugin test plugin`으로 확인합니다.
