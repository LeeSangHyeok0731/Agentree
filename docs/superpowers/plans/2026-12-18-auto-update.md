# 자동 업데이트 계획

설치 파일을 매번 내려받지 않도록, 데스크톱 앱이 스스로 새 버전을 받아 설치한다.

## 결정

- `tauri-plugin-updater`로 GitHub Release의 `latest.json`을 확인한다.
  엔드포인트: `https://github.com/LeeSangHyeok0731/Agentree/releases/latest/download/latest.json`
  - `releases/latest`는 공개된 Release만 가리키므로, 초안 상태에서는 아무에게도 업데이트가 가지 않는다.
    초안을 공개하는 순간이 곧 배포다.
- 대상: Windows(NSIS 설치 파일), Linux AppImage. `.deb`는 지금처럼 직접 설치한다.
  - Windows 업데이트는 NSIS 설치 파일을 그대로 돌리므로 설치 훅(CLI 복사, PATH)도 함께 실행된다.
- 서명: `tauri signer generate`로 키 한 쌍을 만든다.
  - 공개키는 `tauri.conf.json`의 `plugins.updater.pubkey`에 넣는다.
  - 비밀키와 암호는 GitHub Secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`에 넣고,
    로컬에는 `~/.tauri/agentree.key`(+ `.password`)로 보관한다. 저장소에는 절대 넣지 않는다.
- 화면: 시작할 때 한 번 확인한다. 새 버전이 있으면 헤더 아래에 "새 버전 x.y.z · 업데이트" 막대를 띄운다.
  누르면 내려받는 비율을 보여주고, 다 받으면 설치한 뒤 앱을 다시 켠다. 확인 실패(오프라인 등)는 조용히 넘어간다.

## 작업

1. Rust: `tauri-plugin-updater`, `tauri-plugin-process` 추가, 플러그인 등록, capability 권한.
2. 설정: `bundle.createUpdaterArtifacts`, `plugins.updater`(pubkey, endpoints, Windows `installMode: passive`).
3. UI: `updateBarHtml` 렌더 함수(테스트 포함)와 확인·설치 흐름.
4. 키 생성과 GitHub Secrets 등록.
5. Release 워크플로: 서명 환경 변수, `.sig` 파일 업로드, `latest.json`을 만드는 job.
6. README: 자동 업데이트와 릴리스 방법(키 보관 주의).
