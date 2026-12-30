# Agentree

한국어 | [English](README.en.md)

Claude Code 세션과 서브에이전트를 실시간 트리로 보여주는 도구입니다. 서브에이전트가 생기고 끝나는 모습은 물론, 그 안에서 다시 띄운 서브에이전트까지 한눈에 볼 수 있습니다. 터미널 화면(TUI)과 작은 데스크톱 창, 두 가지 방식으로 쓸 수 있습니다.

소개와 다운로드: https://leesanghyeok0731.github.io/Agentree/

```
● [opus] 로그인 기능 추가                          12m 02s
├─ ● [haiku] Explore — 관련 파일 탐색              11m 02s
└─ ✓ [opus] Plan — 작업 순서 설계                   4m 00s
   ├─ ● [sonnet] general-purpose — 초안 작성
   └─ ✓ [sonnet] Explore — 예시 조사
```

> Anthropic이 만든 공식 도구가 아닙니다. Claude Code가 이 컴퓨터에 남기는 기록(`~/.claude`)을 읽기만 하며, 아무것도 바꾸거나 외부로 보내지 않습니다.

## 설치

[Releases](https://github.com/LeeSangHyeok0731/Agentree/releases)에서 OS에 맞는 파일을 내려받으세요. 데스크톱 앱과 터미널 명령 `agentree`가 함께 설치됩니다(macOS는 명령을 따로 연결합니다). macOS는 0.11.0부터 0.17.1까지 **실험적으로** 지원했고, 0.18.0부터는 당분간 새 파일을 올리지 않습니다. 쓰려면 [0.17.1](https://github.com/LeeSangHyeok0731/Agentree/releases/tag/v0.17.1)을 받으세요. 자동 테스트로만 확인했고 실제 Mac에서 써 보지는 못했으니, 문제가 있으면 [Issues](https://github.com/LeeSangHyeok0731/Agentree/issues)에 알려 주세요.

| OS | 파일 | 설치 방법 |
|---|---|---|
| Windows | `Agentree_<버전>_x64-setup.exe` | 실행하면 됩니다. 관리자 권한 없이 `%LOCALAPPDATA%\Agentree`에 설치됩니다. 처음 설치할 때 [화면 언어](#화면-언어)를 고릅니다 |
| Linux (Debian/Ubuntu) | `Agentree_<버전>_amd64.deb` | `sudo apt install ./Agentree_<버전>_amd64.deb` |
| Linux (그 밖의 배포판) | `Agentree_<버전>_amd64.AppImage` | `chmod +x`로 실행 권한을 준 뒤 실행합니다 (앱만 들어 있으며, CLI는 아래 압축 파일을 쓰세요) |
| macOS 12.3 이상 (실험적) | `Agentree_<버전>_universal.dmg` | 열어서 Agentree를 Applications로 끌어 넣습니다. Apple Silicon과 Intel 모두 됩니다. 처음 열 때는 아래 설명을 보세요 |
| CLI만 | `agentree-<버전>-x86_64-windows.zip` / `-x86_64-linux.tar.gz` / `-universal-macos.tar.gz` | 압축을 풀어 PATH에 있는 폴더에 넣습니다 |

- **Windows:** 시작 메뉴에 **Agentree**가 생기고, `agentree` 명령이 사용자 PATH에 등록됩니다. 설치한 뒤 **새로 연 터미널**에서 쓸 수 있습니다. 이미 열려 있던 터미널(VS Code 안의 터미널 포함)은 바뀐 PATH를 모르므로 프로그램을 다시 켜 주세요. 제거는 "설정 → 앱"에서 할 수 있으며, PATH에 넣은 항목도 함께 지워집니다.
- **Linux (.deb):** 앱 메뉴에 Agentree가 생기고, `agentree` 명령이 `/usr/bin`에 설치됩니다.
- **macOS:** Apple 개발자 인증서로 서명하지 않아서 처음 열 때 막힙니다. 한 번 열어 본 뒤 **시스템 설정 → 개인정보 보호 및 보안**에서 **그래도 열기**를 누르세요(macOS 12는 **시스템 환경설정 → 보안 및 개인 정보 보호**). 터미널에서 `agentree` 명령을 쓰려면 앱을 연 다음 아래 명령으로 링크를 겁니다. 지울 때는 Applications에서 Agentree를 지우고 `sudo rm /usr/local/bin/agentree`를 실행합니다.

  ```bash
  sudo mkdir -p /usr/local/bin && sudo ln -sf /Applications/Agentree.app/Contents/MacOS/agentree /usr/local/bin/agentree
  ```

  앱을 열었는데도 `agentree`가 막히면 `xattr -dr com.apple.quarantine /Applications/Agentree.app`을 실행하세요. CLI 압축 파일을 브라우저로 받았다면, 푼 뒤에 `xattr -d com.apple.quarantine agentree`를 한 번 실행해야 열립니다.

### 업데이트

0.3.0부터 데스크톱 앱이 켜질 때 새 버전을 확인합니다. 0.16.0부터는 켜 둔 동안에도 6시간마다 확인합니다. 새 버전이 있으면 창 위쪽에 **새 버전 x.y.z · 업데이트** 막대가 뜨고, 누르면 내려받아 설치한 뒤 다시 켜집니다. Windows에서는 `agentree` 명령도 함께 바뀝니다. 내려받은 설치 파일은 남지 않습니다.

- 창 위쪽 ⟳ 버튼(TUI는 `c` 키)으로 지금 바로 확인할 수도 있습니다. 새 버전이 있으면 업데이트 버튼(TUI는 `u` 알림)이 뜨고, 없으면 "최신 버전입니다"를 잠깐 보여줍니다.
- TUI를 켜 둔 채 데스크톱 앱이나 다른 TUI에서 업데이트했다면, `c`를 누르면 새 버전으로 바로 다시 시작합니다. 새 버전 알림이 떠 있을 때 `u`를 눌러도 다시 받지 않고 바로 다시 시작합니다(0.13.1부터).
- 앱 자동 업데이트는 Windows 설치 파일, Linux AppImage와 `.deb`, macOS `.dmg`로 설치한 경우에 됩니다. macOS에서는 아직 실제로 확인하지 못했으니, 업데이트가 안 되면 새 `.dmg`를 받아 앱을 바꿔 주세요. macOS는 앱을 Applications로 옮긴 뒤에 업데이트해야 합니다. `.deb`는 설치할 때 관리자 비밀번호를 묻고, `agentree` 명령도 함께 바뀝니다. `.deb` 업데이트도 아직 실제로 확인하지 못했으니, 안 되면 새 `.deb`를 받아 설치하세요.
- 0.3.2부터는 TUI(`agentree`)도 켜져 있는 동안 6시간마다 새 버전을 확인합니다. 새 버전이 있으면 아래 줄에 **새 버전 x.y.z · u 업데이트**가 뜨고, `u`를 누르면 서명을 확인한 새 실행 파일로 바꾼 뒤 같은 인자로 다시 실행합니다. 설치 파일과 CLI 압축 파일로 설치한 경우 모두 되고, `.deb`(`/usr/bin`)는 알림만 띄우니 데스크톱 앱에서 업데이트하거나 새 `.deb`를 받아 설치하세요. Windows 설치 파일로 앱과 함께 설치한 CLI는 앱 설치 파일을 받아 실행해서 앱과 CLI를 같이 바꿉니다(0.4.1부터). CLI 압축 파일만 쓰는 경우에는 CLI만 바꾸고 앱을 설치하지 않습니다.
- macOS에서 앱에 든 CLI를 쓰면 TUI는 알림만 띄웁니다. 데스크톱 앱에서 업데이트하면 CLI도 함께 바뀝니다. 따로 받은 CLI는 `u`로 바꾸며, 쓰기 권한이 없는 폴더에 두었다면 실패하니 새 파일을 직접 받아 바꾸세요.
- 업데이트 확인을 끄려면 환경 변수 `AGENTREE_NO_UPDATE=1`을 설정하세요. TUI와 데스크톱 앱 모두 확인하지 않습니다(데스크톱 앱은 0.7.0부터).
- 0.2.0 이하에는 이 기능이 없으므로 0.3.0은 한 번 직접 설치해야 합니다.

코드 서명을 하지 않았기 때문에, Windows에서 처음 실행할 때 SmartScreen이 "알 수 없는 게시자" 경고를 띄울 수 있습니다. **추가 정보 → 실행**을 누르면 됩니다.

## 사용법

Claude Code는 실행한 폴더별로 기록을 남깁니다. 그래서 Agentree도 **Claude Code를 실행한 바로 그 폴더**를 기준으로 세션을 보여줍니다.

### 터미널 (TUI)

```bash
cd ~/work/my-project     # Claude Code를 실행한 폴더
agentree                 # 이 폴더의 세션 (기본은 실행 중인 것만)
agentree --all           # 지난 세션까지 모두 보기로 시작
agentree <폴더>           # 다른 폴더
agentree --projects      # Claude Code가 켜져 있는 모든 폴더
agentree --notify        # 입력 대기 알림을 켠 채로 시작
agentree --dump          # 트리를 텍스트로 한 번 출력하고 종료
agentree --events        # 변경 이벤트를 JSON 줄로 계속 출력
agentree --lang en       # 이번 실행만 다른 언어로 (저장하지 않음)
agentree --version       # 버전 출력
```

터미널을 둘로 나눠 한쪽에는 `claude`, 다른 쪽에는 `agentree`를 띄워 두면 서브에이전트가 생기고 끝나는 모습을 실시간으로 볼 수 있습니다.

### Claude Code 안에서 (플러그인, 실험적)

Claude Code 옆 패널에 TUI를 그대로 띄웁니다. Claude Code에서 아래 명령을 한 번 실행하면 바로 쓸 수 있습니다. `/agentree`가 없다고 나오면 `/reload-plugins`를 실행하세요.

```
/plugin install agentree --marketplace LeeSangHyeok0731/Agentree
```

- **Agentree가 없으면** Windows에서는 패널에 **설치** 단추가 나옵니다. 누르면 최신 설치 파일을 GitHub에서 받아 파일이 맞는지 확인하고, 데스크톱 앱과 `agentree` 명령을 함께 설치한 뒤 바로 엽니다. Linux에서는 [먼저 설치](#설치)하세요(0.18.0 이상).
- `/agentree`: 패널 열기 / 닫기. `/agentree full`은 창 전체로 엽니다.
- 전체 화면 레이아웃(`/tui fullscreen`)에서 터미널 폭이 110칸 이상이면 옆에, 아니면 프롬프트 위에 열립니다.
- 왼쪽 위의 화살표를 클릭하면 패널이 접히고 프롬프트 위에 `◂ Agentree`(옆) 또는 `▴ Agentree`(위)만 남습니다. 그것을 클릭하면 접기 전 상태로 펼쳐집니다.
- 단축키는 TUI와 같습니다. `q`로 닫고, `Esc`로 프롬프트로 돌아갑니다. 패널을 클릭하면 다시 조작할 수 있습니다. 대화에서 찾기를 끝낼 때는 `Enter`를 누른 뒤 `q`를 누르세요.
- 0.19.0부터 패널에서도 `u`로 업데이트할 수 있습니다. 끝나면 패널이 새 버전으로 바뀝니다. 0.18.0에서는 앱이나 터미널의 `agentree`에서 하세요.
- 플러그인 자체는 `claude plugin update agentree@agentree`로 업데이트한 뒤 Claude Code에서 `/reload-plugins`를 실행합니다.

### 데스크톱 창

Agentree 앱을 실행한 뒤, 창 왼쪽 위의 📁 버튼이나 `o` 키로 Claude Code를 실행한 폴더를 고르세요. 마지막에 연 폴더는 기억해 두었다가 다음에 실행할 때 다시 엽니다. `t` 키(📌)를 누르면 제목 표시줄 없이 실행 상황만 보이는 작은 창(PiP)이 되어 항상 다른 창 위에 떠 있습니다. 끌어서 옮기고, 더블클릭이나 `t`, `Esc`로 돌아갑니다.

### 조작

| 키 | 동작 |
|---|---|
| `↑` `↓` (`k` `j`) | 이동 |
| `←` `→` (`h` `l`) | 접기 / 펼치기 |
| `Space` | 접기 / 펼치기 (나무 보기) |
| `a` | 실행 중인 것만 / 전체 |
| `v` | 보기 전환: 트리 → 나무 → 타임라인 → 요약 |
| `Enter` | 선택한 세션·서브에이전트의 대화 보기 (`q`나 `Esc`로 닫기) |
| `Tab` | 상세 패널로 옮겨 `↑` `↓`로 스크롤, 다시 누르면 목록으로 (TUI) |
| `p` | 이 폴더 / Claude Code가 켜져 있는 모든 폴더 (데스크톱은 🗂 버튼) |
| `o` | 폴더 선택 (데스크톱) |
| `t` | PiP: 작은 창에 상황만 보기 (데스크톱) |
| `n` | 입력 대기 알림 켜기 / 끄기 |
| `g` | 화면 언어 고르기 (데스크톱은 🌐 버튼) |
| `c` | 지금 업데이트 확인 (TUI, 데스크톱은 ⟳ 버튼) |
| `u` | 새 버전으로 업데이트 (TUI, 알림이 떴을 때) |
| `q` | 종료 |
| `?` | 도움말: 단축키 모아 보기 (데스크톱은 왼쪽 아래 **? 도움말**을 눌러도 됩니다) |

Caps Lock이 켜져 있어도 그대로 됩니다. 켜져 있으면 **Caps Lock 켜짐**이라고 알려줍니다. 한글 입력 상태에서는 데스크톱 창은 그대로 되지만, TUI에서는 글자 단축키가 먹지 않습니다. 이때 TUI 오른쪽 위에 **한글 입력 상태 · 한/영 키로 전환**이 뜨니 영문으로 바꿔 쓰세요. 상태를 알려 주지 않는 터미널에서는 한글을 한 번 친 뒤에 뜹니다. Linux와 macOS의 터미널은 Caps Lock 상태를 알려 주지 않아서, TUI는 단축키가 대문자로 들어왔을 때 켜진 것으로 봅니다.

데스크톱 창에서는 줄을 클릭하면 선택되고, 더블클릭하면 접히거나 펼쳐집니다. 보기와 필터는 헤더 버튼으로도 바꿀 수 있습니다.

### 여러 프로젝트 함께 보기

`p`를 누르거나 `agentree --projects`로 시작하면, 지금 Claude Code가 켜져 있는 모든 폴더의 세션을 한 화면에서 봅니다. 세션 제목 앞에 폴더 이름이 붙고, 상세 패널에 전체 경로가 나옵니다. 새 폴더에서 Claude Code를 켜면 몇 초 안에 추가됩니다. 데스크톱 앱은 이 보기를 기억해 두었다가 다음에 실행할 때 그대로 엽니다.

### 보기

- **트리:** 세션과 서브에이전트를 들여쓴 트리로 보여줍니다.
- **나무:** 세션을 맨 위에 두고 서브에이전트가 아래로 갈라져 내려가는 그림으로 보여줍니다. 이 보기에서는 `↑` `↓`가 부모와 첫 자식으로, `←` `→`가 같은 깊이의 옆 노드로 이동하고, 접기와 펼치기는 `Space`로 합니다.
- **타임라인:** 세션마다 첫 서브에이전트가 시작한 때부터 마지막이 끝난 때까지를 가로축으로 놓고, 각 서브에이전트가 실행된 구간을 막대로 그립니다. 몇 개가 동시에 돌았는지, 어느 것이 오래 걸렸는지 알 수 있습니다.
- **요약:** 선택한 세션의 서브에이전트 수, 동시 실행 최대 개수, 중첩 깊이, 모델별 수, 상태별 수, 토큰 합계를 트리 위에 보여줍니다.

### 상세 패널과 대화

TUI의 상세 패널은 트리 오른쪽에 있고, 창이 좁고 길면 트리 아래로 내려갑니다. 선택한 노드의 상세 패널에는 모델, 상태, 시간과 함께 사용한 토큰과 도구를 보여줍니다. 항목마다 한 줄이고, 길면 `…`로 자릅니다(데스크톱은 마우스를 올리면 전체가 나옵니다). 도구, MCP, 스킬, 훅은 많이 쓴 순서로 다섯 줄까지 보여주고, 나머지는 **그 밖 N종**으로 모읍니다.

- **토큰:** 입력(캐시 제외), 출력, 캐시 읽기, 캐시 쓰기. 서브에이전트가 있으면 **자신** 옆에 모두 더한 **합계**도 나옵니다
- **컨텍스트:** 마지막 응답 때 모델이 읽은 토큰 수로, 지금 대화가 컨텍스트를 얼마나 차지하는지 보여줍니다. 압축하면 줄어든 값으로 바뀝니다
- **비용:** 쓴 토큰을 API 요금으로 환산한 금액(서브에이전트 포함). 구독으로 쓰면 실제로 청구되는 돈이 아닙니다. Claude Code가 세션을 끝낼 때 기록한 값을 그대로 보여줍니다. 세션을 이어서 쓰는 동안은 그 뒤에 쓴 만큼이 빠져 있어 **이상**을 붙입니다. 기록이 없으면 나오지 않습니다
- **PR:** 세션에서 만들거나 다룬 PR을 최근 것부터. 세 개를 넘으면 개수만 보이게 접어 두고, `r`(데스크톱은 눌러도 됩니다)로 펼치거나 접습니다. 제목은 [GitHub CLI](https://cli.github.com)(`gh`)로 읽으므로, 읽는 동안에는 `GitHub 통신 중…`이 보이고, 설치하고 로그인해 두지 않았거나 읽지 못했으면 주소로 나옵니다. 데스크톱 앱에서는 주소 옆의 📋를 누르면 링크를 복사합니다. `↗`가 붙은 줄을 마우스로 누르면 브라우저로 엽니다. 터미널에서는 `Ctrl`(macOS는 `Cmd`)을 누른 채 클릭하며, 링크(OSC 8)를 지원하는 터미널이어야 합니다
- **도구:** `Bash`, `Read` 같은 내장 도구별 호출 횟수
- **MCP:** 서버별로 어떤 도구를 몇 번 불렀는지
- **스킬:** `Skill` 도구로 부른 스킬
- **훅:** 이벤트별 실행 횟수와 실패·차단 횟수

`Enter`를 누르면 그 노드의 대화를 차례대로 봅니다. 받은 지시, Claude의 답, 도구 호출과 결과, 실패한 훅, 중단, 컨텍스트를 압축한 자리가 나옵니다. 긴 도구 결과는 앞부분만 보여줍니다. 대화 내용은 내 컴퓨터 안에서만 읽습니다.

- **실시간 갱신:** 대화를 열어 두면 새 내용이 1초 안에 이어서 나옵니다. 맨 아래를 보고 있으면 따라 내려가고, 위쪽을 읽는 중이면 자리를 지킵니다.
- **찾기:** `/`(데스크톱은 `Ctrl+F`도)를 누르고 찾을 글자를 입력합니다. `n`과 `Shift+n`으로 다음과 이전을 오가고, `q`나 `Esc`로 검색을 지웁니다. 화면에 보이는 내용에서 대소문자를 가리지 않고 찾습니다.

### 기호와 상태

`●` 실행 중, `◐` 입력 대기, `✓` 완료, `○` 종료, `?` 알 수 없음·부모 불명

- **세션:** Claude Code 프로세스가 실제로 살아 있으면 `●`로 표시합니다(`~/.claude/sessions`로 확인). Claude Code를 닫으면 2초 안에 `○`로 바뀌고, 다음 지시나 허락을 기다리는 세션은 `◐`로 표시합니다. 백그라운드 서브에이전트가 돌고 있으면 `●`로 남습니다. 이 정보가 없는 예전 버전의 Claude Code에서는 마지막 기록이 5분 이내이면 `●`로 봅니다.
- **서브에이전트:** 결과가 돌아왔거나 끝났다고 기록되면 `✓`, Esc로 중단됐거나 세션이 끝났으면 `○`로 표시합니다.

### 입력 대기 알림

`n`을 누르면(데스크톱은 🔔 버튼) 작업하던 세션이 입력을 기다리기 시작할 때 알려줍니다. TUI는 터미널 벨을 울리고, 데스크톱 앱은 작업 표시줄 아이콘을 깜빡입니다(macOS는 Dock 아이콘이 튑니다). 기본은 꺼져 있습니다. 데스크톱 앱은 켜고 끈 것을 기억하고, TUI는 `--notify`로 켠 채 시작할 수 있습니다.

### 화면 언어

한국어, English, 日本語, 简体中文, Español, Français, Deutsch 가운데 고를 수 있습니다. 데스크톱 앱은 창 위쪽 🌐 버튼이나 `g`, TUI는 `g`를 누르면 목록이 열립니다. 고르면 바로 바뀌고 저장되며, 업데이트해도 그대로입니다. 앱과 TUI가 같은 설정을 쓰므로, 이미 켜져 있는 다른 쪽은 다음에 켤 때 바뀝니다.

- **Windows:** 처음 설치할 때 언어를 묻습니다. 이전 버전에서 올리거나 업데이트할 때는 묻지 않고, 고른 언어를 그대로 둡니다. 제거했다가 다시 설치해도 묻지 않고 전에 고른 언어를 씁니다(제거할 때 앱 데이터도 지웠다면 다시 묻습니다). 조용한 설치(`/S`)도 묻지 않습니다. 다만 0.13.1 이하를 `/S`로 설치했다면 다음 업데이트 때 언어 창이 한 번 뜹니다.
- **언어를 고른 적이 없을 때:** 컴퓨터의 표시 언어로 나오고, 지원하지 않는 언어면 영어로 나옵니다. macOS와 Linux, CLI 압축 파일로 설치했거나, Windows에서 조용히 설치했거나, 언어 선택이 없던 이전 버전에서 올린 경우입니다.
- **한 번만 다른 언어로:** `agentree --lang <코드>`로 실행하면 그때만 그 언어로 나오고 저장하지 않습니다. 코드는 `ko`, `en`, `ja`, `zh-CN`, `es`, `fr`, `de`입니다.
- **저장 위치:** Windows는 `%APPDATA%\Agentree\language`, Linux는 `~/.config/Agentree/language`(`XDG_CONFIG_HOME`을 설정했다면 그 폴더 아래), macOS는 `~/Library/Application Support/Agentree/language`입니다. 지우면 다시 컴퓨터의 표시 언어를 따릅니다.

대화 내용, 세션 제목, 도구와 모델 이름은 번역하지 않고 그대로 보여줍니다. 번역은 원어민의 검수를 받지 않았습니다. 어색하거나 틀린 곳이 있으면 [Issues](https://github.com/LeeSangHyeok0731/Agentree/issues)에 알려 주세요.

## 문제 해결

- **`agentree: command not found`가 나올 때:** 설치하기 전에 열어 둔 터미널입니다. 터미널을 새로 열어 주세요. VS Code처럼 터미널을 품은 프로그램이라면 그 프로그램을 다시 켜야 합니다.
- **"세션이 없습니다"가 나올 때:** 다른 폴더를 보고 있을 가능성이 큽니다. Claude Code를 하위 폴더에서 실행했다면 그 하위 폴더를 골라야 합니다. 또한 기본 화면은 실행 중인 세션만 보여주므로, `a`를 눌러 전체를 볼 수도 있습니다.
- **데스크톱 창에서 폴더를 열지 못할 때:** 창 아래 상태 표시줄에 이유가 빨간 글씨로 나옵니다.

## 개발

Rust(rustup이 `rust-toolchain.toml`의 버전을 알아서 설치합니다)와 Node 22 이상이 필요합니다. Linux에서는 Tauri가 쓰는 시스템 라이브러리도 설치해야 합니다: `libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`

| 폴더 | 내용 |
|---|---|
| `crates/core` | 기록 읽기, 트리 구성, 실시간 감시, 통계 |
| `crates/tui` | 터미널 화면과 `agentree` 명령 |
| `crates/desktop` | Tauri 데스크톱 앱(Rust 쪽)과 설치 파일 설정 |
| `desktop-ui` | 데스크톱 앱 화면(TypeScript) |
| `locales` | 앱과 TUI가 함께 쓰는 번역 |
| `site` | 다운로드 사이트(Next.js). 사이트의 번역은 `site/messages`에 있습니다 |
| `testdata` | Rust와 TypeScript 양쪽에 있는 규칙이 같은지 맞춰 보는 예제. `crates/core/src/parity.rs`가 만듭니다 |
| `scripts/macos` | macOS용 유니버설 CLI를 만드는 스크립트와, 만든 `.dmg`를 CI에서 설치해 확인하는 스크립트 |
| `scripts/installer` | Windows 설치 프로그램이 고른 언어를 제대로 저장하는지 확인하는 테스트 |
| `plugin` | Claude Code 플러그인. `/agentree`로 TUI를 옆 패널에 그대로 띄웁니다 |
| `plugin-light` | 같은 플러그인의 가벼운 버전. 트리만 간단히 보여줍니다 |
| `scripts/dev` | 개발 실행 명령(`./dev`) |
| `scripts/clean-target` | 버전이 바뀌면 `target`에 남은 이전 빌드 결과물을 지우는 스크립트. 앱 버전이 바뀌면 우리 크레이트만, Rust 버전이 바뀌면 설치 파일(`release/bundle`)과 개발 로그를 뺀 전부를 지웁니다. Claude Code를 시작할 때 자동으로 돌고(`.claude/settings.json`), `node scripts/clean-target`으로 직접 돌릴 수도 있습니다 |

개발 실행은 저장소 루트에서 합니다. 필요한 것만 골라 함께 띄울 수 있고, `Ctrl+C`로 모두 끝냅니다.

```bash
./dev --website                            # 다운로드 사이트 (http://localhost:3000/)
./dev --tui                                # TUI (인자는 -- 뒤에: ./dev --tui -- --all)
./dev --app                                # 데스크톱 앱
./dev --website --tui --app                # 모두 함께
./dev --plugin-tui                         # Claude Code 플러그인 (TUI 그대로)
./dev --plugin-light                       # Claude Code 플러그인 (트리만 간단히)
```

`--tui`와 함께 띄우면 TUI가 화면을 다 쓰므로, 나머지의 출력은 `target/dev/*.log`에 남고 TUI를 끝내면 같이 끝납니다.

```bash
cargo test --workspace                     # Rust 테스트
cargo clippy --workspace --all-targets     # 린트 (CI에서는 경고도 오류)
cargo deny check                           # 의존성 보안 권고·라이선스 (cargo install cargo-deny)
cargo run --release -p agentree-tui        # TUI 실행 (인자는 agentree와 같습니다: -- --all 등)

cd desktop-ui
npm install                                # 처음 한 번
npm test                                   # 화면 로직 테스트
npm run dev                                # 브라우저에서 샘플 데이터로 미리보기 (?all: 전체 보기로 시작)
npm run tauri dev                          # 데스크톱 앱 개발 실행
npm run tauri build                        # 설치 파일 (Windows: target/release/bundle/nsis/, Linux: bundle/deb/, bundle/appimage/, macOS: bundle/dmg/)
npm run tauri -- build --no-bundle         # 설치 파일 없이 실행 파일만
```

데스크톱 앱이 시작할 때 여는 폴더는 인자 → 환경변수 `AGENTREE_DIR` → 마지막에 연 폴더 순으로 정합니다. 마지막 폴더는 Windows에서는 `%APPDATA%\dev.agentree.desktop\last_project.txt`, Linux에서는 `~/.config/dev.agentree.desktop/last_project.txt`, macOS에서는 `~/Library/Application Support/dev.agentree.desktop/last_project.txt`에 저장됩니다.

### 릴리스

`crates/desktop/tauri.conf.json`의 `version`을 올리고, 같은 버전의 태그를 push합니다. 그러면 GitHub Actions가 Windows, Linux 설치 파일과 CLI 압축 파일을 만듭니다. macOS용은 당분간 올리지 않으며, `macOS bundle` 워크플로를 Actions 화면에서 돌려 만들어 볼 수 있습니다. Actions 화면에서 `release` job을 승인하면 서명해서 **초안** Release에 올립니다. 내용을 확인한 뒤 Release 화면에서 공개하세요. 태그와 버전이 다르면 빌드가 멈춥니다.

```bash
git tag v0.2.0 && git push origin v0.2.0
```

설치 파일은 서명 키 없이 빌드하고, 별도의 `release` job이 서명해서 `latest.json`과 함께 올립니다. 서명 키는 이 job만 씁니다(GitHub Environment `release`). 앱은 `releases/latest/download/latest.json`을 확인하는데, 이 주소는 공개된 Release만 가리킵니다. 그래서 **초안을 공개하는 순간 업데이트가 나갑니다.**

서명 키:
- 공개키는 `tauri.conf.json`의 `plugins.updater.pubkey`에 있습니다.
- 비밀키와 암호는 GitHub Environment `release`의 Secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`에 있습니다. `v*` 태그에서만, 관리자가 Actions 화면에서 승인해야 쓸 수 있습니다. 관리자 컴퓨터의 `~/.tauri/agentree.key`(와 `.password`)에도 있습니다.
- 비밀키를 잃어버리면 이미 설치된 앱에 더는 업데이트를 보낼 수 없습니다. 안전한 곳에 백업해 두세요.
