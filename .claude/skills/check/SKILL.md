---
name: check
description: Agentree의 테스트, 린트, 타입 검사를 CI와 같은 기준으로 돌릴 때 사용. 커밋하거나 PR을 올리기 전, 다 됐다고 말하기 전, "테스트 돌려줘", "확인해줘" 요청에.
---

# 확인

`git status --short`와 `git diff --stat main...`으로 바뀐 곳을 보고, 해당하는 것만 저장소 루트에서 돌린다.

| 바뀐 곳 | 돌릴 것 |
|---|---|
| `crates`, `Cargo.*` | `cargo fmt --all --check`<br>`cargo clippy --workspace --all-targets --locked -- -D warnings`<br>`cargo test --workspace --locked` |
| `desktop-ui` | `npm test --prefix desktop-ui`<br>`npm run build --prefix desktop-ui` (타입 검사 포함) |
| `locales`, `testdata` | 위의 Rust와 `desktop-ui` 둘 다 |
| `site` | `npm test --prefix site`<br>`npm run build --prefix site` |
| `plugin`, `plugin-light` | 바뀐 폴더마다 `claude plugin validate <폴더>`, `claude plugin test <폴더>`, `desktop-ui/node_modules/.bin/tsc --noEmit -p <폴더>` |
| `scripts/*/index.js` | `node --test scripts/<이름>/index.test.js` |

- `crates/desktop`은 `desktop-ui/dist`가 있어야 컴파일된다. 없으면 `desktop-ui`를 먼저 빌드한다.
- 의존성을 바꿨으면 `cargo deny check`도 돌린다. 설치되어 있지 않으면 CI의 `deps` job에 맡기고 그렇게 말한다.
- `parity` 테스트가 깨지면 Rust와 TypeScript의 규칙이 달라진 것이다. 의도한 변경일 때만 `AGENTREE_UPDATE_PARITY=1 cargo test -p agentree-core parity`로 예제를 다시 만들고 TypeScript 쪽도 맞춘다.

실패하면 원인을 고치고 그 명령을 다시 돌린다. 린트를 끄거나 테스트를 지워서 통과시키지 않는다. 끝나면 돌린 것과 결과, 돌리지 못한 것을 알린다.
