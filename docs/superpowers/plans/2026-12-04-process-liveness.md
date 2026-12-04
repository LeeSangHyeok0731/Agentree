# 프로세스 기반 실행 중 판단 Implementation Plan

**Goal:** 세션의 "실행 중"을 마지막 기록 시각(5분)이 아니라 실제 Claude Code 프로세스가 살아 있는지로 판단한다.

**근거:** Claude Code는 실행 중에 `~/.claude/sessions/<pid>.json`을 둔다. 이 파일에는 `pid`, `sessionId`, `procStart`가 들어 있다. `procStart`는 Windows에서 프로세스 생성 시각(FILETIME)을 문자열로 담는다. 정상 종료하면 파일이 지워지고, 비정상 종료하면 남는다.

## 규칙

- **살아 있는 세션 목록:** `sessions/*.json`마다 pid의 프로세스가 살아 있고 생성 시각도 `procStart`와 같은 경우의 `sessionId` 모음이다. 시각을 비교하는 건 같은 pid를 다른 프로그램이 이어받은 경우를 걸러내기 위해서다. 생성 시각을 알 수 없으면 살아 있는지만 본다.
- **`sessions` 폴더가 없을 때**(예전 Claude Code): 목록을 "모름"(`None`)으로 두고, 지금처럼 5분 기준을 쓴다.
- **목록이 있을 때:**
  - 세션은 목록에 있으면 Running, 없으면 Ended다.
  - 서브에이전트는 기존 규칙으로 판단하되, 부모 세션의 프로세스가 없는데 Running이나 Unknown이면 Ended로 바꾼다. Done은 그대로 둔다.
- 감시 스레드는 2초마다 목록을 다시 읽는다. 그래서 프로세스가 끝나면 2초 안에 반영된다.

### Task 1: `core::live` 모듈

- [ ] `read_live(dir, alive) -> Option<HashSet<String>>`를 만든다. 파싱 실패한 파일은 무시한다. `alive(pid, proc_start) -> bool`은 주입받아서 테스트할 수 있게 한다.
- [ ] `process_alive(pid, proc_start)`를 만든다.
  - Windows: `OpenProcess`, `GetExitCodeProcess`, `GetProcessTimes`(windows-sys)를 쓴다.
  - unix: `kill(pid, 0)`(libc)를 쓴다.
- [ ] `live_sessions()`는 `~/.claude/sessions`에 대해 위 둘을 묶는다.
- [ ] 테스트: 폴더 없음은 None, 살아 있는 것만 포함, 깨진 파일은 무시, 이 테스트 프로세스 자신은 살아 있음, 생성 시각이 다르면 죽은 것으로 봄.

### Task 2: 트리와 감시에 연결

- [ ] `tree::build(store, now, live: Option<&HashSet<String>>)`. 위 규칙을 적용하고, 각 경우를 테스트한다.
- [ ] `watch`는 초기 스냅샷과 매 재계산 때 `live_sessions()`를 넘긴다.
- [ ] README와 설계 문서의 상태 판단 설명을 갱신한다.
- [ ] 전체 테스트와 clippy를 통과시키고, 실제 기록으로 `--dump`를 확인한다.
