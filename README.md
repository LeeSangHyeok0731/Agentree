<div align="center">

<img src="site/app/logo.png" width="88" alt="">

# Agentree

Claude Code 세션과 서브에이전트를 실시간 트리로 보여주는 도구

[![Release](https://img.shields.io/github/v/release/LeeSangHyeok0731/Agentree)](https://github.com/LeeSangHyeok0731/Agentree/releases/latest)
[![CI](https://github.com/LeeSangHyeok0731/Agentree/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/LeeSangHyeok0731/Agentree/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

한국어 | [English](README.en.md)

[소개 사이트](https://leesanghyeok0731.github.io/Agentree/) · [다운로드](https://github.com/LeeSangHyeok0731/Agentree/releases/latest) · [문제 알리기](https://github.com/LeeSangHyeok0731/Agentree/issues)

<img src="docs/images/tree-ko.png" width="49%" alt="세션과 서브에이전트를 트리로 보여주는 데스크톱 창"> <img src="docs/images/timeline-ko.png" width="49%" alt="서브에이전트가 실행된 구간을 막대로 보여주는 타임라인">

</div>

Claude Code가 서브에이전트를 여럿 띄우면 지금 무엇이 돌고 있는지 알기 어렵습니다. Agentree는 서브에이전트가 생기고 끝나는 모습을, 그 안에서 다시 띄운 서브에이전트까지 한눈에 보여줍니다. **터미널(TUI)**, **데스크톱 창**, **Claude Code 옆 패널**(실험적)에서 쓸 수 있습니다.

- **실시간 트리:** 어떤 모델이 무슨 일을 얼마나 오래 하고 있는지 보여줍니다. 타임라인으로 보면 무엇이 동시에 돌았는지도 알 수 있습니다.
- **토큰과 비용:** 세션과 서브에이전트마다 쓴 토큰과 컨텍스트 크기를, 세션마다 API 요금으로 환산한 비용을 보여줍니다.
- **대화 보기:** 서브에이전트가 받은 지시와 답, 도구 호출과 결과를 읽고 검색합니다.
- **입력 대기 알림:** 세션이 내 답을 기다리기 시작하면 알려줍니다(기본은 꺼짐).
- **여러 프로젝트:** Claude Code가 켜져 있는 모든 폴더를 한 화면에서 봅니다.
- **7개 언어:** 한국어, English, 日本語, 简体中文, Español, Français, Deutsch

> Anthropic이 만든 공식 도구가 아닙니다. Claude Code가 이 컴퓨터에 남기는 기록(`~/.claude`)을 읽기만 하고 바꾸지 않으며, 세션 내용을 외부로 보내지 않습니다. 인터넷은 새 버전을 확인하고 받을 때와 GitHub CLI로 PR 제목을 읽을 때만 씁니다.

## 설치

[Releases](https://github.com/LeeSangHyeok0731/Agentree/releases/latest)에서 OS에 맞는 파일을 내려받으세요. 설치 파일에는 데스크톱 앱과 터미널 명령 `agentree`가 함께 들어 있습니다(AppImage는 앱만).

| OS | 파일 | 설치 방법 |
|---|---|---|
| Windows | `Agentree_<버전>_x64-setup.exe` | 실행하면 됩니다. 관리자 권한 없이 `%LOCALAPPDATA%\Agentree`에 설치됩니다. 처음 설치할 때 [화면 언어](#화면-언어)를 고릅니다 |
| Linux (Debian/Ubuntu) | `Agentree_<버전>_amd64.deb` | `sudo apt install ./Agentree_<버전>_amd64.deb` |
| Linux (그 밖의 배포판) | `Agentree_<버전>_amd64.AppImage` | `chmod +x`로 실행 권한을 준 뒤 실행합니다 (앱만 들어 있으며, CLI는 아래 압축 파일을 쓰세요) |
| CLI만 | `agentree-<버전>-x86_64-windows.zip` / `-x86_64-linux.tar.gz` | 압축을 풀어 PATH에 있는 폴더에 넣습니다 |

- 설치한 뒤에는 **터미널을 새로 열어야** `agentree` 명령을 쓸 수 있습니다. VS Code 안의 터미널이라면 VS Code를 다시 켜세요.
- 코드 서명을 하지 않아서, Windows에서 처음 실행할 때 SmartScreen이 "알 수 없는 게시자" 경고를 띄울 수 있습니다. **추가 정보 → 실행**을 누르면 됩니다.
- Windows에서 제거할 때는 "설정 → 앱"에서 지웁니다. PATH에 넣은 항목도 함께 지워집니다.

<details>
<summary><b>macOS (실험적, 0.17.1까지)</b></summary>

0.18.0부터는 당분간 macOS용 파일을 올리지 않습니다. 쓰려면 [0.17.1](https://github.com/LeeSangHyeok0731/Agentree/releases/tag/v0.17.1)에서 `Agentree_0.17.1_universal.dmg`를 받아, 열어서 Agentree를 Applications로 끌어 넣으세요. macOS 12.3 이상이면 Apple Silicon과 Intel 모두 됩니다. 자동 테스트로만 확인했고 실제 Mac에서 써 보지는 못했습니다.

Apple 개발자 인증서로 서명하지 않아서 처음 열 때 막힙니다. 한 번 열어 본 뒤 **시스템 설정 → 개인정보 보호 및 보안**에서 **그래도 열기**를 누르세요(macOS 12는 **시스템 환경설정 → 보안 및 개인 정보 보호**). 터미널에서 `agentree` 명령을 쓰려면 앱을 연 다음 아래 명령으로 링크를 겁니다. 지울 때는 Applications에서 Agentree를 지우고 `sudo rm /usr/local/bin/agentree`를 실행합니다.

```bash
sudo mkdir -p /usr/local/bin && sudo ln -sf /Applications/Agentree.app/Contents/MacOS/agentree /usr/local/bin/agentree
```

앱을 열었는데도 `agentree`가 막히면 `xattr -dr com.apple.quarantine /Applications/Agentree.app`을 실행하세요. CLI 압축 파일을 브라우저로 받았다면, 푼 뒤에 `xattr -d com.apple.quarantine agentree`를 한 번 실행해야 열립니다.

</details>

### 업데이트

앱과 TUI는 켤 때, 그리고 켜져 있는 동안 6시간마다 새 버전을 확인합니다. 바로 확인하려면 앱에서는 ⟳ 버튼, TUI에서는 `c`를 누르세요.

- **데스크톱 앱:** 창 위쪽에 뜨는 **업데이트**를 누르면 내려받아 설치한 뒤 다시 켜집니다. `agentree` 명령도 함께 바뀝니다(AppImage 제외).
- **TUI:** 아래 줄에 알림이 뜨면 `u`를 누르세요. 서명을 확인한 새 버전으로 바꾸고 같은 인자로 다시 실행합니다. Windows 설치 파일로 설치했다면 데스크톱 앱도 함께 바뀝니다.
- **`.deb`로 설치했다면** TUI는 알림만 띄웁니다. 데스크톱 앱에서 업데이트하거나(관리자 비밀번호를 묻습니다) 새 `.deb`를 받아 설치하세요. 앱에서 하는 `.deb` 업데이트는 아직 실제로 확인하지 못했습니다.
- **확인을 끄려면** 환경 변수 `AGENTREE_NO_UPDATE=1`을 설정하세요.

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
| `r` | PR 목록 펼치기 / 접기 |
| `n` | 입력 대기 알림 켜기 / 끄기 |
| `g` | 화면 언어 고르기 (데스크톱은 🌐 버튼) |
| `c` | 지금 업데이트 확인 (TUI, 데스크톱은 ⟳ 버튼) |
| `u` | 새 버전으로 업데이트 (TUI, 알림이 떴을 때) |
| `q` | 종료 |
| `?` | 도움말: 단축키 모아 보기 (데스크톱은 왼쪽 아래 **? 도움말**을 눌러도 됩니다) |

데스크톱 창에서는 줄을 클릭하면 선택되고, 더블클릭하면 접히거나 펼쳐집니다. 보기와 필터는 헤더 버튼으로도 바꿀 수 있습니다.

### 여러 프로젝트 함께 보기

`p`를 누르거나 `agentree --projects`로 시작하면, 지금 Claude Code가 켜져 있는 모든 폴더의 세션을 한 화면에서 봅니다. 세션 제목 앞에 폴더 이름이 붙고, 상세 패널에 전체 경로가 나옵니다. 새 폴더에서 Claude Code를 켜면 몇 초 안에 추가됩니다. 데스크톱 앱은 이 보기를 기억해 두었다가 다음에 실행할 때 그대로 엽니다.

### 보기

- **트리:** 세션과 서브에이전트를 들여쓴 트리로 보여줍니다.
- **나무:** 세션을 맨 위에 두고 서브에이전트가 아래로 갈라져 내려가는 그림으로 보여줍니다. 이 보기에서는 `↑` `↓`가 부모와 첫 자식으로, `←` `→`가 같은 깊이의 옆 노드로 이동하고, 접기와 펼치기는 `Space`로 합니다.
- **타임라인:** 세션마다 첫 서브에이전트가 시작한 때부터 마지막이 끝난 때까지를 가로축으로 놓고, 각 서브에이전트가 실행된 구간을 막대로 그립니다. 몇 개가 동시에 돌았는지, 어느 것이 오래 걸렸는지 알 수 있습니다.
- **요약:** 선택한 세션의 서브에이전트 수, 동시 실행 최대 개수, 중첩 깊이, 모델별 수, 상태별 수, 토큰 합계를 트리 위에 보여줍니다.

### 상세 패널과 대화

노드를 선택하면 상세 패널에 모델, 상태, 시간과 함께 아래 내용이 나옵니다.

| 항목 | 내용 |
|---|---|
| 토큰 | 입력(캐시 제외), 출력, 캐시 읽기, 캐시 쓰기. 서브에이전트가 있으면 모두 더한 **합계**도 나옵니다 |
| 컨텍스트 | 지금 대화가 컨텍스트를 얼마나 차지하는지(마지막 응답 때 모델이 읽은 토큰 수) |
| 비용 | 세션에서 쓴 토큰을 API 요금으로 환산한 금액(서브에이전트 포함). **구독으로 쓰면 실제로 청구되는 돈이 아닙니다.** Claude Code가 세션을 끝낼 때 기록한 값이라, 이어서 쓰는 동안은 **이상**이 붙고 기록이 없으면 나오지 않습니다 |
| PR | 세션에서 만들거나 다룬 PR. `r`로 펼치거나 접습니다. 제목을 보려면 [GitHub CLI](https://cli.github.com)(`gh`)를 설치하고 로그인해 두어야 합니다 |
| 도구 · MCP · 스킬 · 훅 | 무엇을 몇 번 불렀는지, 훅은 실패·차단 횟수도 |

`↗`가 붙은 줄을 누르면 브라우저로 엽니다. 터미널에서는 `Ctrl`(macOS는 `Cmd`)을 누른 채 클릭하며, 링크(OSC 8)를 지원하는 터미널이어야 합니다.

`Enter`를 누르면 그 노드의 대화를 차례대로 봅니다. 받은 지시, Claude의 답, 도구 호출과 결과, 실패한 훅, 중단, 컨텍스트를 압축한 자리가 나오고, 새 내용은 1초 안에 이어집니다. 긴 도구 결과는 앞부분만 보여줍니다. `/`(데스크톱은 `Ctrl+F`도)로 찾고, `n`과 `Shift+n`으로 다음과 이전을 오갑니다.

### 기호와 상태

| 기호 | 세션 | 서브에이전트 |
|---|---|---|
| `●` | 실행 중 | 실행 중 |
| `◐` | 다음 지시나 허락을 기다리는 중 | |
| `✓` | | 완료 |
| `○` | Claude Code를 닫음 | Esc로 중단됐거나 세션이 끝남 |
| `?` | 알 수 없음 | 오래 기록이 없어 알 수 없음, 또는 부모를 찾지 못함 |

세션은 Claude Code 프로세스가 실제로 살아 있는지로 판단합니다. 지시를 기다리는 중이어도 백그라운드 서브에이전트가 돌고 있으면 `●`로 남습니다. 이 정보가 없는 예전 버전의 Claude Code에서는 마지막 기록이 5분 이내이면 `●`로 봅니다.

### 입력 대기 알림

`n`을 누르면(데스크톱은 🔔 버튼) 작업하던 세션이 입력을 기다리기 시작할 때 알려줍니다. TUI는 터미널 벨을 울리고, 데스크톱 앱은 작업 표시줄 아이콘을 깜빡입니다(macOS는 Dock 아이콘이 튑니다). 기본은 꺼져 있습니다. 데스크톱 앱은 켜고 끈 것을 기억하고, TUI는 `--notify`로 켠 채 시작할 수 있습니다.

### 화면 언어

데스크톱 앱은 🌐 버튼이나 `g`, TUI는 `g`로 고릅니다. 앱과 TUI가 같은 설정을 쓰며, 이미 켜져 있는 다른 쪽은 다음에 켤 때 바뀝니다. 고른 적이 없으면 컴퓨터의 표시 언어로 나오고, 지원하지 않는 언어면 영어로 나옵니다.

- **한 번만 다른 언어로:** `agentree --lang <코드>`. 코드는 `ko`, `en`, `ja`, `zh-CN`, `es`, `fr`, `de`입니다.
- **저장 위치:** Windows `%APPDATA%\Agentree\language`, Linux `~/.config/Agentree/language`, macOS `~/Library/Application Support/Agentree/language`. 지우면 다시 컴퓨터의 표시 언어를 따릅니다.

대화 내용, 세션 제목, 도구와 모델 이름은 번역하지 않습니다. 번역은 원어민의 검수를 받지 않았으니, 어색한 곳이 있으면 [Issues](https://github.com/LeeSangHyeok0731/Agentree/issues)에 알려 주세요.

## 문제 해결

- **`agentree: command not found`가 나올 때:** 설치하기 전에 열어 둔 터미널입니다. 터미널을 새로 열어 주세요. VS Code처럼 터미널을 품은 프로그램이라면 그 프로그램을 다시 켜야 합니다.
- **"세션이 없습니다"가 나올 때:** 다른 폴더를 보고 있을 가능성이 큽니다. Claude Code를 하위 폴더에서 실행했다면 그 하위 폴더를 골라야 합니다. 또한 기본 화면은 실행 중인 세션만 보여주므로, `a`를 눌러 전체를 볼 수도 있습니다.
- **데스크톱 창에서 폴더를 열지 못할 때:** 창 아래 상태 표시줄에 이유가 빨간 글씨로 나옵니다.
- **TUI에서 글자 단축키가 먹지 않을 때:** 한글 입력 상태입니다. `한/영` 키로 영문으로 바꾸세요. 데스크톱 창은 한글 상태에서도 됩니다. Caps Lock은 켜져 있어도 괜찮습니다.

## 개발

빌드, 테스트, 폴더 구조, 릴리스 방법은 [CONTRIBUTING.md](CONTRIBUTING.md)에 있습니다. 버그와 제안은 [Issues](https://github.com/LeeSangHyeok0731/Agentree/issues)에 남겨 주세요.

## 라이선스

[MIT](LICENSE)
