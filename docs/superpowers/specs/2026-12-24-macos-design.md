# macOS 지원 설계 (실험적)

macOS용 데스크톱 앱과 CLI를 만들어 Release에 함께 올린다. 개발하는 곳에 Mac이 없으므로 확인은 GitHub Actions의 macOS 러너로 하고, 사용자가 실제로 확인하기 전까지 "실험적 지원"으로 표시한다.

## 배포 파일

- Apple Silicon과 Intel을 모두 담은 유니버설 `Agentree_<버전>_universal.dmg` 하나. 최소 macOS 12.3(화면이 쓰는 기능이 Safari 15.4부터 있다).
- Apple Developer 서명과 공증은 하지 않고 ad-hoc 서명만 한다. 처음 열 때 사용자가 "시스템 설정 → 개인정보 보호 및 보안 → 그래도 열기"를 눌러야 한다.
- CLI는 `Agentree.app/Contents/MacOS/agentree`에 넣는다. 터미널에서는 `/usr/local/bin`에 링크를 걸어 쓴다.
- CLI만 쓰는 사람을 위해 `agentree-<버전>-universal-macos.tar.gz`도 낸다.
- 업데이트용: `Agentree_<버전>_universal.app.tar.gz`(앱), `agentree-<버전>-universal-macos`(CLI). 둘 다 지금의 서명 키로 `release` job에서 서명한다.

## 코드

- PR 링크는 `open`으로 연다. 지금은 Windows가 아니면 모두 `xdg-open`이다.
- 재사용된 pid는 Linux처럼 프로세스 시작 시각(`proc_pidinfo`)과 세션 파일을 쓴 시각을 비교해 거른다.
- 기록 폴더 루트와 프로젝트 폴더는 unix에서 심볼릭 링크를 풀어 쓴다. FSEvents는 푼 경로로 알리고, Claude Code가 적는 cwd도 푼 경로다. 폴더가 없으면 받은 경로를 그대로 쓴다.
- macOS에서는 경로를 비교하기 전에 NFC로 맞춘다. 한글 폴더 이름이 자모로 나뉘어(NFD) 올 수 있다.

## 업데이트

- `latest.json`에 `darwin-aarch64`, `darwin-x86_64`(같은 `.app.tar.gz`), `cli-darwin-universal`을 더한다.
- 앱 업데이트는 `.app`을 통째로 바꾸므로 안의 CLI도 바뀐다.
- `.app` 안의 CLI는 스스로 바꾸지 않는다. 바꾸면 앱 서명이 깨진다. TUI는 "데스크톱 앱에서 업데이트하세요"라고만 알린다. 링크로 실행해도 진짜 위치로 판단한다.
- 따로 받은 CLI는 지금처럼 `u`로 바꾼다. macOS에서는 `/usr/local/bin`에 직접 넣는 일이 흔하므로 `/usr` 아래를 패키지로 보는 규칙은 Linux에만 둔다.

## 검증

- `ci.yml`의 테스트 매트릭스에 `macos-latest`를 더한다.
- `macos-bundle.yml`: 포장 관련 파일을 브랜치에 push할 때와 수동으로 돌고, `release.yml`도 이것을 부른다. 만든 `.dmg`를 열어 확인한다.
  - 코드 서명이 온전한지, 앱과 CLI 모두 두 아키텍처가 들어 있는지
  - 시험용 기록을 CLI `--dump`가 읽는지
  - 앱이 켜져서 10초 뒤에도 살아 있는지. 스크린샷을 남긴다.
- CI로 확인할 수 없는 것: PiP와 알림의 실제 동작, Gatekeeper 경고 화면, 실제 Claude Code의 세션 감지, 자동 업데이트. 앱 업데이트는 macOS용이 두 번째로 나올 때 처음 확인할 수 있다.

## 안내

- README와 사이트에 실험적 지원임을 밝히고 설치 방법을 적는다.
- 사이트는 최신 Release에 `.dmg`가 있을 때만 macOS 다운로드를 보여준다. 없으면 지금 문구를 그대로 쓴다.

## 하지 않는 것

버전 올리기, 태그, Release 공개, Homebrew, Apple 공증.
