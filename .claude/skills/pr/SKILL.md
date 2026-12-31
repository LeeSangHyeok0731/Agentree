---
name: pr
description: Agentree에서 브랜치를 push하고 GitHub PR을 만들거나 PR 본문을 고칠 때 사용. "PR 올려줘", "PR 만들어줘" 요청에.
---

# PR

1. 남은 변경을 `commit` 스킬대로 커밋하고, `check` 스킬로 브랜치 전체(`git diff main...`)를 확인한다.
2. 사용자에게 보이는 동작이 바뀌었으면 `README.md`와 `README.en.md`를, 개발 방법이 바뀌었으면 `CONTRIBUTING.md`와 `CONTRIBUTING.en.md`를 함께 고쳤는지 본다. 화면의 글은 `locales`(사이트는 `site/messages`)의 모든 언어에 있어야 한다.
3. `git push -u origin HEAD`
4. `gh pr create --base main --title <제목> --body-file <파일>`. 본문은 저장소 밖 임시 파일에 쓴다.
5. `gh pr checks --watch`로 CI를 본다. 실패하면 `gh run view <id> --log-failed`로 원인을 찾아 고친다.

병합은 사용자가 시켰을 때만 한다.

## 제목과 본문

제목은 커밋 메시지와 같은 형식으로 쓴다. 본문은 한국어로 짧게 쓴다.

```markdown
무엇이 달라지는지 한두 문장. 버그면 어떤 문제였는지부터.

- **원인:** (버그일 때)
- **수정:** 바뀐 동작

## 확인

- [x] 실제로 돌려서 통과한 것
- [ ] 아직 확인하지 못한 것 (실제 화면 등)
```

- 돌리지 않은 것에 체크하지 않는다.
- 다른 PR 위에 쌓았으면 먼저 병합할 PR 번호를 적는다.
- Claude 표시를 넣지 않는다.
