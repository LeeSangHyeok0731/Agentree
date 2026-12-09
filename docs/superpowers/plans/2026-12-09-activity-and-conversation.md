# 활동 요약과 대화 보기 Implementation Plan

**Goal:** 노드(세션과 서브에이전트)마다 어떤 도구, MCP, 스킬, 훅을 썼는지 상세 패널에 보여준다(1단계). 이어서 선택한 노드의 대화 내용을 `Enter`로 연다(2단계). 순서대로 만들고 단계마다 커밋한다.

## 기록 형식 (실제 기록 확인)

- **도구 호출:** assistant 메시지의 `tool_use` 블록 `name`
  - MCP 도구는 `mcp__<서버>__<도구>` 형식이다.
  - 스킬은 `name == "Skill"`이고, `input.skill`에 스킬 이름이 들어 있다.
- **훅:** `type: "attachment"` 줄의 `attachment.type`을 보고 `attachment.hookEvent`로 묶는다.
  - `hook_success`는 성공이다.
  - `hook_non_blocking_error`와 `hook_cancelled`는 실패로 센다.
  - `hook_blocking_error`는 차단으로 센다.
  - `hook_additional_context`는 실행 기록이 아니라서 세지 않는다.

## 1단계: 활동 요약

- core
  - `LineFacts`에 `tool_uses`(이름 목록), `skills`, `hook: Option<(event, outcome)>`를 추가한다.
  - `Transcript.activity`에 누적한다.
  - `Node.activity: Activity`를 추가한다. `Activity`는 `tools`(내장 도구별 수), `mcp`(서버 → 도구 → 수), `skills`(이름 → 수), `hooks`(이벤트 → {ok, failed, blocked})로 이뤄진다. JSON으로 직렬화되어 데스크톱에도 간다.
  - 표시용 문자열 함수 `display::activity_lines(&Activity) -> Vec<(라벨, 값)>`을 만든다. 값이 비어 있는 줄은 넣지 않는다.
- TUI와 데스크톱 상세 패널에 `도구`, `MCP`, `스킬`, `훅` 줄을 붙인다. 데스크톱은 `format.ts`에 같은 규칙의 함수를 만든다.
- 값 형식은 수가 많은 순, 같으면 이름순이다. 예: `Bash 12 · Read 5`, `claude-artifacts: publish_version 1 · read_artifact 2`, `PostToolUse 20 (실패 1 · 차단 1)`.

## 2단계: 대화 보기

- core에 `conversation::read(path) -> Vec<Entry>`를 만든다. 열 때만 파일 전체를 읽는다.
  - `Entry`의 종류: 사용자 지시 / Claude 답 / 도구 호출(이름과 입력 요약) / 도구 결과(앞부분, 오류 여부) / 훅 / 중단.
  - 각 항목에 시각을 담는다.
  - 긴 텍스트는 일정 길이에서 자르고 잘렸다고 표시한다.
- 노드 id로 기록 파일 경로를 찾는 함수를 `Store` 또는 watch 쪽에 둔다.
- TUI: `Enter`로 선택 노드의 대화를 전체 화면으로 연다. `↑↓`, `PgUp`/`PgDn`으로 스크롤하고 `Esc`/`q`로 닫는다.
- 데스크톱: Tauri 명령 `get_conversation(id)`를 만든다. `Enter`나 상세 패널의 "대화 보기" 버튼으로 창 안 패널을 연다.
