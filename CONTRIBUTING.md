# 개발 안내

한국어 | [English](CONTRIBUTING.en.md)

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
| `scripts/guard` | Claude Code가 실행하려는 명령을 먼저 확인하는 훅. `main`에 직접 커밋하거나 push하기, 강제 push, 저장소를 통째로 지우기 등을 막고, 되돌릴 수 없는 명령과 릴리스로 이어지는 명령은 물어봅니다 |
| `scripts/format-rust` | Claude Code가 고친 Rust 파일을 `rustfmt`로 정리하는 훅 |
| `.claude/skills` | Claude Code에서 쓰는 스킬: `/check`(확인), `/commit`(커밋), `/pr`(PR), `/release`(릴리스), `/run-app`(실행) |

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

고른 화면 언어는 Windows에서는 `%APPDATA%\Agentree\language`, Linux에서는 `~/.config/Agentree/language`, macOS에서는 `~/Library/Application Support/Agentree/language`에 저장됩니다.

환경 변수 `AGENTREE_NO_UPDATE=1`을 설정하면 앱과 TUI가 새 버전을 확인하지 않습니다.

## 릴리스

`crates/desktop/tauri.conf.json`과 `crates/*/Cargo.toml`의 버전(`crates/tui`가 쓰는 `agentree-core` 버전 포함)을 똑같이 올리고 `Cargo.lock`을 갱신해 `main`에 머지한 뒤, 같은 버전의 태그를 push합니다. 버전이 서로 다르면 CI가 실패합니다. 그러면 GitHub Actions가 Windows, Linux 설치 파일과 CLI 압축 파일을 만듭니다. macOS용은 당분간 올리지 않으며, `macOS bundle` 워크플로를 Actions 화면에서 돌려 만들어 볼 수 있습니다. Actions 화면에서 `release` job을 승인하면 서명해서 **초안** Release에 올립니다. 내용을 확인한 뒤 Release 화면에서 공개하세요. 태그와 버전이 다르면 빌드가 멈춥니다.

```bash
git tag v0.2.0 && git push origin v0.2.0
```

설치 파일은 서명 키 없이 빌드하고, 별도의 `release` job이 서명해서 `latest.json`과 함께 올립니다. 서명 키는 이 job만 씁니다(GitHub Environment `release`). 앱은 `releases/latest/download/latest.json`을 확인하는데, 이 주소는 공개된 Release만 가리킵니다. 그래서 **초안을 공개하는 순간 업데이트가 나갑니다.**

서명 키:
- 공개키는 `tauri.conf.json`의 `plugins.updater.pubkey`에 있습니다.
- 비밀키와 암호는 GitHub Environment `release`의 Secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`에 있습니다. `v*` 태그에서만, 관리자가 Actions 화면에서 승인해야 쓸 수 있습니다.
- 비밀키를 잃어버리면 이미 설치된 앱에 더는 업데이트를 보낼 수 없습니다. 안전한 곳에 백업해 두세요.
