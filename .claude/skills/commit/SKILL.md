---
name: commit
description: Agentree에서 변경을 커밋할 때 사용. 커밋을 나누는 단위와 메시지 형식.
---

# 커밋

1. `git branch --show-current`가 `main`이면 `git switch -c <종류>/<영어-이름>`으로 브랜치를 먼저 만든다. 예: `feat/plugin-update`, `fix/title-folder-hangul`
2. `git status --short`와 `git diff`로 바뀐 내용을 읽고, 한 가지 일마다 커밋 하나로 나눈다. 기능, 리팩터링, 문서는 따로 커밋한다.
3. `git add <파일>`로 필요한 파일만 담는다. 내가 바꾸지 않은 파일이 섞여 있으면 빼고 알린다.
4. `check` 스킬에서 바뀐 곳에 해당하는 확인을 통과한 뒤 커밋한다.

## 메시지

```
<종류>(<범위>): <한국어로, 무엇을 하는지 "~하기"로 끝나는 한 줄>
```

- 종류: `feat` `fix` `refactor` `test` `docs` `chore`
- 범위: `core` `tui` `desktop` `desktop-ui` `plugin` `site` `dev`. 하나로 정하기 어려우면 뺀다.
- 구현이 아니라 사용자에게 달라지는 것을 적는다. 예: `fix(core): 백그라운드로 넘긴 세션이 원본까지 둘로 보이지 않게 하기`
- `Co-Authored-By` 같은 Claude 표시를 넣지 않는다.
