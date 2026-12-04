# CI와 Release 자동화 (Windows, Linux) Implementation Plan

**Goal:** 푸시마다 Windows와 Linux에서 테스트를 돌린다. `v*` 태그를 올리면 두 OS의 설치 파일과 CLI 압축 파일이 GitHub Release(초안)에 자동으로 올라간다. macOS는 이번에 하지 않는다.

**Architecture:** GitHub Actions 워크플로 두 개를 둔다. 하나는 `ci.yml`(push/PR), 다른 하나는 `release.yml`(태그)이다. Tauri 설정은 OS별 파일로 나눈다(`tauri.windows.conf.json`, `tauri.linux.conf.json`). 기본 설정에는 공통 항목만 남긴다.

## Global Constraints

- Linux 빌드는 ubuntu-22.04에서 한다. AppImage가 더 오래된 배포판에서도 돌게 하기 위해서다.
- Release는 초안(draft)으로 만든다. 공개는 사람이 확인한 뒤 누른다.
- 태그 버전과 `tauri.conf.json`의 버전이 다르면 릴리스 빌드를 실패시킨다.
- 이 PC에는 Linux 환경(WSL, Docker)이 없다. 그래서 Linux 확인은 CI 실행 결과로 한다.

## 산출물

| OS | 앱 | CLI |
|---|---|---|
| Windows | `Agentree_<v>_x64-setup.exe` (CLI 포함, PATH 등록) | `agentree-<v>-x86_64-windows.zip` |
| Linux | `.deb` (CLI를 `/usr/bin/agentree`에 설치), `.AppImage` | `agentree-<v>-x86_64-linux.tar.gz` |

### Task 1: Tauri 설정을 OS별로 나누기

- [ ] 기본 `tauri.conf.json`에는 공통 항목만 남긴다: `active`, 아이콘, 설명, `beforeBundleCommand`.
- [ ] `tauri.windows.conf.json`: `targets: ["nsis"]`, `agentree.exe` 리소스, NSIS 설정.
- [ ] `tauri.linux.conf.json`: `targets: ["deb", "appimage"]`, `deb.files`로 `/usr/bin/agentree` 설치.
- [ ] Windows에서 `npm run tauri build`가 전과 같은 설치 파일을 만드는지 확인한다.
- [ ] 커밋한다.

### Task 2: CI 워크플로

- [ ] `.github/workflows/ci.yml`: 두 OS 매트릭스로 프런트 `npm ci`, `test`, `build`를 하고, `cargo fmt --check`(Linux 한 곳에서만), `clippy -D warnings`, `cargo test --workspace`를 돌린다.
- [ ] 커밋한다.

### Task 3: Release 워크플로

- [ ] `.github/workflows/release.yml`: 태그 `v*`에서 실행한다. 버전을 확인하고, `npm run tauri build` 후 CLI를 압축한다. 마지막으로 `softprops/action-gh-release`로 초안 Release에 올린다.
- [ ] README에 다운로드와 설치 절(Linux 포함)을 추가한다.
- [ ] 커밋한다.

### Task 4: 실행 확인

- [ ] `main`을 push해서 CI가 두 OS에서 통과하는지 본다. 실패하면 고친다.
- [ ] 태그를 붙여 Release 초안을 만드는 건 사용자 확인 뒤에 한다.
