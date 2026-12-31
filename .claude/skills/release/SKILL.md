---
name: release
description: Agentree의 새 버전을 릴리스할 때 사용. 버전 올리기, 버전 PR, 태그 push, 초안 Release 확인. "릴리즈 해줘", "버전 올려줘" 요청에.
---

# 릴리스

자세한 배경은 `CONTRIBUTING.md`의 "릴리스"에 있다. `main`에 병합되는 것이 릴리스 조건이다. 버전은 기능 PR에 섞지 않고 따로 올린다.

## 1. 버전 PR

1. `git switch main && git pull --ff-only`
2. `git log $(git describe --tags --abbrev=0)..main --oneline`으로 담길 내용을 보고 버전을 정한다. `feat`가 있으면 가운데 자리, 없으면 끝자리를 올린다. 사용자가 버전을 말했으면 그대로 쓴다.
3. `git switch -c chore/vX.Y.Z`
4. 버전을 똑같이 바꾼다.
   - `crates/core/Cargo.toml`, `crates/desktop/Cargo.toml`, `crates/tui/Cargo.toml`의 `version`
   - `crates/tui/Cargo.toml`의 `agentree-core` 의존성
   - `crates/desktop/tauri.conf.json`의 `version`
5. `cargo update --workspace --offline`으로 `Cargo.lock`을 맞춘다. 바뀐 것은 위 네 파일과 `Cargo.lock`뿐이어야 하고, `Cargo.lock`에서는 `agentree-*` 세 개만 바뀌어야 한다.
6. `chore: 버전 X.Y.Z`로 커밋하고 `pr` 스킬로 올린다. 본문에는 담기는 PR 번호를 적는다.

## 2. 태그

버전 PR이 병합되고 `main`의 CI가 통과한 뒤에 한다.

1. `git switch main && git pull --ff-only`
2. `crates/desktop/tauri.conf.json`의 버전이 태그와 같은지 본다.
3. `git tag vX.Y.Z && git push origin vX.Y.Z`. 가드가 사용자에게 물어본다.
4. `gh run list --workflow release.yml --limit 1`로 실행을 찾아 `gh run watch <id>`로 본다.

## 3. 사용자가 하는 일

- Actions 화면에서 `release` job을 승인한다. 그러면 서명해서 초안 Release에 올라간다.
- 초안을 확인하고 공개한다. **공개하는 순간 사용자에게 업데이트가 나간다.**

이 둘은 대신 하지 않는다. 할 차례가 되면 링크와 함께 알린다. 이미 push한 태그는 옮기지 않는다. 문제가 있으면 고쳐서 다음 버전으로 낸다.
