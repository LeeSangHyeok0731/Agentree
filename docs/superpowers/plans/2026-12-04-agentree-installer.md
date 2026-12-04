# Agentree 설치 파일 Implementation Plan

**Goal:** exe를 직접 실행하는 대신, NSIS 설치 파일 하나로 데스크톱 앱과 CLI(`agentree`)를 함께 설치한다.

**Architecture:** Tauri 번들러의 NSIS 대상을 켠다. CLI는 `beforeBundleCommand`로 릴리스 빌드한 뒤 리소스로 넣어 `$INSTDIR\bin\agentree.exe`에 둔다. 설치 훅(NSIS 매크로)에서 PowerShell로 사용자 PATH에 `$INSTDIR\bin`을 넣고, 제거할 때 뺀다.

## Global Constraints

- 설치는 사용자 범위(`currentUser`)로 한다. 관리자 권한이 필요 없다.
- CLI를 `bin` 하위 폴더에 둔다. 앱 실행 파일(`Agentree.exe`)과 이름이 대소문자만 달라 같은 폴더에서 충돌하기 때문이다. PATH에도 CLI만 올라간다.
- 코드 서명은 하지 않는다(SmartScreen 경고는 README에 적는다).
- PATH 수정은 `[Environment]::SetEnvironmentVariable(..., 'User')`로 한다. 설정 변경 알림까지 보내서 새 터미널에 바로 반영된다.
- 같은 경로가 이미 있으면 중복으로 넣지 않는다. 제거할 때는 그 경로만 정확히 뺀다.

## File Structure

- `crates/desktop/tauri.conf.json`: 번들 활성화, NSIS 설정, 리소스, `beforeBundleCommand`
- `crates/desktop/installer-hooks.nsh`: 설치 후 PATH 추가, 제거 전 PATH 삭제
- `README.md`: 설치 절 추가

### Task 1: 번들 설정과 설치 훅

- [ ] `tauri.conf.json`: `bundle.active: true`, `targets: ["nsis"]`, `windows.nsis.installMode: "currentUser"`, `installerHooks`, `resources`로 `../../target/release/agentree.exe` → `bin/agentree.exe`를 넣고, `beforeBundleCommand`로 `cargo build --release -p agentree-tui`를 실행한다.
- [ ] `installer-hooks.nsh`: `NSIS_HOOK_POSTINSTALL`에서 PATH에 추가하고, `NSIS_HOOK_PREUNINSTALL`에서 PATH에서 뺀다.
- [ ] `npm run tauri build`로 설치 파일이 만들어지는지 확인한다.
- [ ] 커밋: `feat(desktop): NSIS 설치 파일과 CLI PATH 등록`

### Task 2: 설치, 실행, 제거 확인과 README

- [ ] 설치 파일을 `/S`로 조용히 설치하고 다음을 확인한다.
  - 설치 폴더에 앱과 `bin\agentree.exe`가 있다.
  - 사용자 PATH에 `bin`이 한 번만 들어가 있다.
  - 새 셸에서 `agentree --dump`가 동작한다.
  - 앱 창이 뜬다.
- [ ] 다시 설치해도 PATH에 중복으로 들어가지 않는지 확인한다.
- [ ] 제거 프로그램을 `/S`로 실행한 뒤, 파일과 PATH 항목이 모두 빠졌는지 확인한다.
- [ ] README에 설치 절을 추가한다. 설치 파일 빌드 명령, 결과 위치, 설치 후 사용법, SmartScreen 안내를 넣는다.
- [ ] 커밋: `docs: 설치 파일 빌드와 설치 방법`
